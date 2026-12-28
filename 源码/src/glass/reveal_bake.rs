//! 圆形扩散换肤期间把可见顶层搜索 EDIT 烘焙进主窗新帧（单一表面原子提交）。
//!
//! 根因：主窗圆弧由主窗表面 BitBlt 提交，搜索框文字由独立顶层 EDIT 的 SetWindowRgn +
//! UpdateWindow 提交，两者是 DWM 的两个独立表面。即使同一帧取同一 `reveal_now`，
//! 若 vblank 恰好落在两次提交之间，合成器仍会先拿「新主窗 + 旧 EDIT 区域」出一帧。
//! 做法分两拍：① 抓旧帧后、翻转主题原子前用 `hide_visible_edits` 把可见 EDIT 区域置空
//! （`bRedraw=false`，不触发按新主题重绘）；② 主题翻转后直接向 EDIT 发送 `WM_PRINTCLIENT`
//! 离屏渲染新主题位图。实测空区域 EDIT 调 PrintWindow 会直接拷贝旧窗口表面（旧主题深色残留），
//! 而 WM_PRINTCLIENT 会走 EDIT 绘制逻辑按当前 WM_CTLCOLOREDIT 实时渲染底色/文字/占位符。
//! 动画每一帧由主窗统一绘制烘焙像素并单次提交；中断重定向时保持真实 EDIT 空区域并直接重烘焙，
//! 收尾再恢复并重绘。

use core::ptr::null_mut;
use crate::win32::{
    BitBlt, ClientToScreen, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetWindowRect, HDC, HWND,
    IsWindowVisible, POINT, RECT, SendMessageW, SetWindowRgn,
};
use super::reveal_bits::{RevealSurface, SRCCOPY};

/// WM_PRINTCLIENT：直接让 EDIT 按当前父窗 WM_CTLCOLOREDIT 主题画到给定 DC，不读窗口表面缓存。
const WM_PRINTCLIENT: u32 = 0x0318;
/// PRF_CLIENT | PRF_ERASEBKGND：整块铺底 + 文字/占位符/选区，不烘焙闪烁光标。
const PRF_CLIENT_ERASE: isize = 0x000C;

/// 把两个可见顶层搜索 EDIT 的窗口区域置空（`bRedraw=false`：不触发 EDIT 按新主题重绘，
/// 也避免区域替换瞬间把未裁剪的新色 EDIT 合成到旧帧上方）。必须在主题状态翻转前调用。
/// 预创建全部空区域再统一提交；任一步失败回滚已隐藏的 EDIT 并返回 `(false, false)`。
pub(super) fn hide_visible_edits(edits: [HWND; 2], radii: [i32; 2]) -> (bool, bool) {
    let mut empty: [*mut core::ffi::c_void; 2] = [null_mut(); 2];
    let mut any = false;
    for (i, &edit) in edits.iter().enumerate() {
        if edit.is_null() || unsafe { IsWindowVisible(edit) } == 0 {
            continue;
        }
        let rgn = unsafe { CreateRectRgn(0, 0, 0, 0) };
        if rgn.is_null() {
            for rest in empty.iter().copied() {
                if !rest.is_null() { unsafe { DeleteObject(rest); } }
            }
            return (false, false);
        }
        empty[i] = rgn;
        any = true;
    }
    if !any { return (true, false); }
    let mut hidden = [false; 2];
    for i in 0..2 {
        if empty[i].is_null() { continue; }
        let rgn = empty[i];
        empty[i] = null_mut();
        if unsafe { SetWindowRgn(edits[i], rgn, 0) } == 0 {
            unsafe { DeleteObject(rgn); }
            for rest in empty.iter().copied() {
                if !rest.is_null() { unsafe { DeleteObject(rest); } }
            }
            for j in 0..i {
                if hidden[j] { restore_round_region(edits[j], radii[j]); }
            }
            return (false, false);
        }
        hidden[i] = true;
    }
    (true, true)
}

fn restore_round_region(edit: HWND, rad: i32) {
    if edit.is_null() { return; }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { GetWindowRect(edit, &mut rc) } == 0 { return; }
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    if w <= 0 || h <= 0 { return; }
    let r = rad.max(2);
    let rgn = unsafe { CreateRoundRectRgn(0, 0, w + 1, h + 1, r, r) };
    if rgn.is_null() { return; }
    // bRedraw=false：回滚不强制重绘，由调用方随后的硬切/重绘路径统一按最终主题刷新。
    if unsafe { SetWindowRgn(edit, rgn, 0) } == 0 {
        unsafe { DeleteObject(rgn); }
    }
}

struct Bake {
    surf: RevealSurface,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    /// PrintWindow 在圆角窗口区域外的四角会残留旧表面像素（深色下为白/黑角），
    /// 贴图时跳过这 4 个 corner×corner 方块，露出主窗新帧自己画好的搜索卡底。
    corner: i32,
    edit: HWND,
    on: bool,
}

impl Bake {
    fn new() -> Self {
        Self { surf: RevealSurface::new(), x: 0, y: 0, w: 0, h: 0, corner: 0, edit: null_mut(), on: false }
    }
    fn clear(&mut self) {
        self.surf.release();
        self.x = 0;
        self.y = 0;
        self.w = 0;
        self.h = 0;
        self.corner = 0;
        self.edit = null_mut();
        self.on = false;
    }
}

/// 两个搜索 EDIT（0=总览搜索框，1=设置搜索浮层）的烘焙层；≥64KB 缓冲随 `release_buffers` 统一释放。
pub(super) struct EditBakes {
    slots: [Bake; 2],
    enabled: bool,
}

impl EditBakes {
    pub fn new() -> Self {
        Self { slots: [Bake::new(), Bake::new()], enabled: false }
    }

    #[inline]
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn clear(&mut self) {
        self.slots[0].clear();
        self.slots[1].clear();
        self.enabled = false;
    }

    /// 仅清元数据、保留 DIB 表面：快速连续换肤重烘焙时复用同一块显存/内存，避免每次中断重建。
    fn disarm(&mut self) {
        for b in &mut self.slots {
            b.x = 0;
            b.y = 0;
            b.w = 0;
            b.h = 0;
            b.corner = 0;
            b.edit = null_mut();
            b.on = false;
        }
        self.enabled = false;
    }

    /// 把当前可见搜索 EDIT 按当前主题离屏渲染进各自表面。
    /// 隐藏/区域置空由 `hide_visible_edits` 在主题翻转前完成：WM_PRINTCLIENT 直接走 EDIT 绘制逻辑，
    /// 不受空区域或旧窗口表面缓存影响，底色/文字/占位符都与新主题一致。全部可见 EDIT 成功才启用烘焙层。
    pub fn bake(&mut self, owner: HWND, ov: HWND, set: HWND, radii: [i32; 2]) -> bool {
        self.disarm();
        if owner.is_null() {
            return false;
        }
        let edits = [ov, set];
        for (i, &edit) in edits.iter().enumerate() {
            if edit.is_null() || unsafe { IsWindowVisible(edit) } == 0 {
                continue;
            }
            if !self.bake_one(i, edit, owner, radii[i]) {
                self.clear();
                return false;
            }
        }
        // 当前页面没有可见搜索框：无需烘焙也无需裁剪，直接视为成功。
        self.enabled = true;
        true
    }

    fn bake_one(&mut self, i: usize, edit: HWND, owner: HWND, rad: i32) -> bool {
        let mut er = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut org = POINT { x: 0, y: 0 };
        if unsafe { GetWindowRect(edit, &mut er) } == 0 || unsafe { ClientToScreen(owner, &mut org) } == 0 {
            return false;
        }
        let w = er.right - er.left;
        let h = er.bottom - er.top;
        if w <= 0 || h <= 0 {
            return false;
        }
        let slot = &mut self.slots[i];
        if !slot.surf.ensure(w, h) {
            return false;
        }
        // 空区域 EDIT 仍可被 WM_PRINTCLIENT 整块离屏渲染；不走 PrintWindow（它会拷贝旧窗口表面像素）。
        let ok = unsafe { SendMessageW(edit, WM_PRINTCLIENT, slot.surf.dc as usize, PRF_CLIENT_ERASE) };
        if ok == 0 {
            return false;
        }
        slot.surf.fill_alpha_rect(0, 0, w, h);
        let cr = (rad.max(2) / 2 + 2).clamp(2, 16).min(w / 2).min(h / 2);
        slot.x = er.left - org.x;
        slot.y = er.top - org.y;
        slot.w = w;
        slot.h = h;
        slot.corner = cr;
        slot.edit = edit;
        slot.on = true;
        true
    }

    /// 把烘焙的 EDIT 像素按主窗客户区坐标贴入新帧画布（玻璃 PArgb 画布与普通后备位图通用）。
    /// 跳过四角 corner 方块：那部分由主窗新帧自己画好的搜索卡背景露出，避免 PrintWindow 圆角外残留。
    pub fn blit(&self, dc: HDC) {
        if !self.enabled || dc.is_null() {
            return;
        }
        for b in &self.slots {
            if !b.on || b.surf.dc.is_null() {
                continue;
            }
            let c = b.corner.clamp(0, b.w / 2).clamp(0, b.h / 2);
            if c <= 0 {
                unsafe { BitBlt(dc, b.x, b.y, b.w, b.h, b.surf.dc, 0, 0, SRCCOPY); }
                continue;
            }
            let mid_w = b.w - 2 * c;
            let mid_h = b.h - 2 * c;
            unsafe {
                if mid_w > 0 {
                    BitBlt(dc, b.x + c, b.y, mid_w, c, b.surf.dc, c, 0, SRCCOPY);
                    BitBlt(dc, b.x + c, b.y + b.h - c, mid_w, c, b.surf.dc, c, b.h - c, SRCCOPY);
                }
                if mid_h > 0 {
                    BitBlt(dc, b.x, b.y + c, b.w, mid_h, b.surf.dc, 0, c, SRCCOPY);
                }
            }
        }
    }
}
