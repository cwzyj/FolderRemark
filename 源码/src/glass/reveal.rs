//! 圆形扩散换肤（毛玻璃开关 / 深色模式开关共用的 circular reveal）。
//!
//! 切换时不再整窗硬切闪一下：先把切换前刚画好的整帧抓进同尺寸 32bpp 快照，
//! 随后每帧按「圆内新帧、圆外旧帧」在快照缓冲里逐行合成后单次 BitBlt 上屏。
//! 半径由临界阻尼弹簧推进（约 0.7s 平滑收敛），圆外旧画面保持原样，只有圆内逐步露出新皮肤。
//!
//! 注意：
//! - 旧帧是切换前从屏幕 DC 抓取的主窗客户区「已合成画面」（含 Acrylic 背景/主题 tint/顶层搜索 EDIT），alpha 置 255；
//!   这样切换主题导致 DWM tint / 深色属性变化时，圆外仍被不透明旧画面遮住，背景与搜索框不会提前变色；
//! - 圆内新帧保留玻璃画布预乘 alpha（非玻璃为不透明），DWM 用新的 Acrylic 背景合成圆内；
//! - 快照与合成缓冲 ≥64KB，惰性创建并挂到 `memtrim::release_render_buffers` 清理。

use crate::glass::GlassCache;
use crate::glass::reveal_bits::RevealSurface;
use crate::glass::reveal_ring::{compose_frame, RingSpec};
use self::reveal_spring::RevealSpring;
use crate::win32::{ClientToScreen, GdiFlush, HDC, HWND, POINT};

pub struct GlassReveal {
    pub(super) old: RevealSurface,
    comp: RevealSurface,
    pub(super) active: bool,
    pub(super) cx: f32,
    pub(super) cy: f32,
    pub(super) max_r: f32,
    /// 临界阻尼弹簧运动核（p0/v0/p_to 与计时基点都在其中，重定向时位移与速度同时连续）。
    spring: RevealSpring,
    /// 换皮控件 id 与圆内帧对应的开关值（圆内帧始终缓存在主画布，重定向不重画它）。
    kind: u32,
    inside_on: bool,
    /// 冲击波/跑马灯光效参数：DPI 缩放与圆内帧深浅（决定冷色虹彩亮度）。
    scale: f32,
    dark_inside: bool,
    /// 扩散期间新状态整帧只画一次并缓存在现有画布（玻璃画布/后备位图），动画期间只做合成上屏，
    /// 避免每帧重跑整窗 GDI+ 绘制导致掉帧卡顿；尺寸变化或切换模式时失效重画。
    frame_ready: bool,
    fw: i32,
    fh: i32,
    /// 本轮动画是否改写过两个顶层搜索 EDIT 的窗口区域，结束时需恢复完整圆角。
    popups_clipped: bool,
    /// 两个顶层搜索 EDIT 上次应用的裁剪半径（-1=未裁过）。圆未触及/已全包时区域不再逐帧重建，
    /// 避免动画期间每帧 SetWindowRgn + 强制重画 EDIT 造成掉帧。
    popup_r: [f32; 2],
    bakes: super::reveal_bake::EditBakes,
}

impl GlassReveal {
    pub fn new() -> Self {
        Self {
            old: RevealSurface::new(), comp: RevealSurface::new(),
            active: false, cx: 0.0, cy: 0.0, max_r: 0.0,
            spring: RevealSpring::new(), kind: 0, inside_on: false, scale: 1.0, dark_inside: false,
            frame_ready: false, fw: 0, fh: 0, popups_clipped: false, popup_r: [-1.0, -1.0], bakes: super::reveal_bake::EditBakes::new(),
        }
    }

    #[inline]
    pub fn active(&self) -> bool { self.active }

    #[inline]
    pub fn center(&self) -> (f32, f32) { (self.cx, self.cy) }

    #[inline]
    pub fn kind(&self) -> u32 { self.kind }

    /// 圆内缓存帧对应的开关状态；逻辑目标与该值相反时动画反向收缩。
    #[inline]
    pub fn inside_on(&self) -> bool { self.inside_on }

    /// 本轮动画收尾时圆内帧是否覆盖全窗（true=以圆内主题结束，false=收缩回圆外旧帧）。
    #[inline]
    pub fn ends_inside(&self) -> bool { self.spring.to_inside() }

    /// 动画进行中切换逻辑目标：不重画任何一帧、不抓屏；以即时半径和径向速度为新初值继续弹簧推进，
    /// 反转时先自然减速再回卷，圆半径与速度全程连续。
    pub fn retarget(&mut self, now: u64, expand: bool) -> bool {
        if !self.active { return false; }
        self.spring.retarget(now, expand);
        true
    }

    #[inline]
    pub fn current_radius(&self, now: u64) -> f32 { if self.active { self.radius_at(now) } else { self.max_r } }

    #[inline]
    pub fn popups_clipped(&self) -> bool { self.popups_clipped }
    #[inline]
    pub fn set_popups_clipped(&mut self, on: bool) { self.popups_clipped = on; }

    #[inline]
    pub fn popup_last_r(&self, i: usize) -> f32 { self.popup_r[i.min(1)] }
    #[inline]
    pub fn set_popup_last_r(&mut self, i: usize, r: f32) { self.popup_r[i.min(1)] = r; }

    #[inline]
    pub fn take_popups_clipped(&mut self) -> bool {
        let v = self.popups_clipped;
        self.popups_clipped = false;
        v
    }

    /// 首帧真正上屏后再换段计时基点，避免把重画首帧耗时算进动画进度；半径与速度保持连续。
    #[inline]
    pub fn restart_clock(&mut self, now: u64) { if self.active { self.spring.rebase(now); } }

    /// 当前动画的新状态整帧是否已缓存且尺寸匹配（尺寸变化时自动视为未缓存）。
    #[inline]
    pub fn frame_ready(&self, w: i32, h: i32) -> bool { self.frame_ready && self.fw == w && self.fh == h }

    #[inline]
    pub fn mark_frame(&mut self, w: i32, h: i32) {
        self.frame_ready = true;
        self.fw = w;
        self.fh = h;
    }

    #[inline]
    pub fn clear_frame(&mut self) { self.frame_ready = false; }

    fn release_buffers(&mut self) {
        self.old.release();
        self.comp.release();
        self.bakes.clear();
    }
    /// 在主题翻转前把两个可见搜索 EDIT 的窗口区域置空（bRedraw=false，避免触发新主题重绘露出）。
    /// 返回 `(是否成功, 是否隐藏过任意 EDIT)`；失败时已回滚，调用方应取消本轮动画走硬切。
    pub fn hide_search_edits(&mut self, ov: HWND, set: HWND, radii: [i32; 2]) -> (bool, bool) {
        let (ok, hid) = super::reveal_bake::hide_visible_edits([ov, set], radii);
        if ok && hid { self.popups_clipped = true; }
        (ok, hid)
    }
    /// 在主题翻转后按新主题烘焙当前搜索 EDIT 像素（区域已置空；WM_PRINTCLIENT 走绘制逻辑实时渲染）。
    pub fn bake_search_edits(&mut self, owner: HWND, ov: HWND, set: HWND, radii: [i32; 2]) -> bool {
        self.bakes.bake(owner, ov, set, radii)
    }
    #[inline]
    pub fn baked_edits(&self) -> bool { self.bakes.enabled() }
    #[inline]
    pub fn blit_baked_edits(&self, dc: HDC) { self.bakes.blit(dc); }
    /// 释放快照并结束动画（取消/中断：同时清掉帧缓存，下次重绘走实时画面）。
    fn reset_state(&mut self, keep_frame: bool) {
        self.release_buffers();
        self.active = false;
        self.max_r = 0.0;
        self.spring.reset();
        self.kind = 0;
        self.inside_on = false;
        self.scale = 1.0;
        self.dark_inside = false;
        self.popups_clipped = false;
        self.popup_r = [-1.0, -1.0];
        if !keep_frame { self.clear_frame(); }
    }

    /// 释放快照并结束动画（取消/中断：同时清掉帧缓存，下次重绘走实时画面）。
    pub fn release(&mut self) { self.reset_state(false); }

    /// 自然结束：释放快照但保留已画好的新帧缓存，让收尾帧直接上屏，不再重跑一次整窗 GDI+ 绘制。
    pub fn finish_keep_frame(&mut self) { self.reset_state(true); }
    /// 尺寸不匹配或已完全覆盖时返回 false，调用方回退到普通整帧提交。
    #[inline]
    pub fn matches(&self, w: i32, h: i32) -> bool { self.old.matches(w, h) }

    /// 抓取统一 PArgb 画布快照（玻璃保留预乘 alpha，不透明 alpha=255）。
    pub fn capture_glass(&mut self, glass: &GlassCache, w: i32, h: i32) -> bool {
        let sw = glass.w();
        let sh = glass.h();
        let src = glass.bits();
        if src.is_null() || sw < w || sh < h || !self.old.ensure(w, h) { return false; }
        self.old.copy_rows(src as *const u32, sw as usize, w, h)
    }

    /// 把已抓取的旧帧不透明快照立刻贴回主窗（切 DWM tint 前调用，挡住首帧重绘前的背景闪变）。
    pub fn present_old_window(&self, owner: HWND) -> bool { self.old.present_window(owner) }

    /// 抓切换前窗口客户区的屏幕已合成画面（含 Acrylic 背景与顶层搜索 EDIT），alpha 置 255。
    pub fn capture_screen(&mut self, owner: HWND, w: i32, h: i32) -> bool {
        if owner.is_null() || w <= 0 || h <= 0 || !self.old.ensure(w, h) { return false; }
        let mut tl = POINT { x: 0, y: 0 };
        if unsafe { ClientToScreen(owner, &mut tl) } == 0 { return false; }
        if !self.old.copy_from_screen_opaque(tl.x, tl.y, w, h) { return false; }
        unsafe { GdiFlush(); }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, now: u64, cx: f32, cy: f32, w: i32, h: i32, kind: u32, inside_on: bool, scale: f32) {
        if w <= 0 || h <= 0 || !self.old.matches(w, h) { self.active = false; return; }
        let wf = w as f32;
        let hf = h as f32;
        let d = |x: f32, y: f32| ((cx - x) * (cx - x) + (cy - y) * (cy - y)).sqrt();
        let max_r = d(0.0, 0.0).max(d(wf, 0.0)).max(d(0.0, hf)).max(d(wf, hf)) + 2.0;
        self.cx = cx;
        self.cy = cy;
        self.max_r = max_r;
        self.spring.start(now);
        self.kind = kind;
        self.inside_on = inside_on;
        self.scale = scale.max(0.4);
        self.dark_inside = crate::theme::is_dark_mode();
        self.frame_ready = false;
        self.fw = 0;
        self.fh = 0;
        self.popups_clipped = false;
        self.popup_r = [-1.0, -1.0];
        self.active = true;
    }

    #[inline]
    fn p_fraction(&self, now: u64) -> f32 {
        self.spring.p(now)
    }

    pub fn finished(&self, now: u64) -> bool {
        !self.active || self.spring.finished(now, self.max_r)
    }

    pub(super) fn radius_at(&self, now: u64) -> f32 {
        if self.finished(now) { return self.max_r * self.spring.target(); }
        self.max_r * self.p_fraction(now)
    }

    fn ring_spec(&self, now: u64, r: f32) -> RingSpec {
        RingSpec {
            cx: self.cx, cy: self.cy, r, max_r: self.max_r,
            p: self.p_fraction(now).clamp(0.0, 1.0), now_ms: now,
            scale: self.scale, dark_inside: self.dark_inside,
        }
    }

    /// 玻璃画布路径：旧快照 + GlassCache 新帧逐行合成（含冲击波/跑马灯环带）→ 合成缓冲单次 BitBlt 上屏。
    pub fn compose_glass(&mut self, hdc: HDC, glass: &GlassCache, w: i32, h: i32, now: u64) -> bool {
        if !self.active || !self.old.matches(w, h) { return false; }
        let sw = glass.w();
        let sh = glass.h();
        let nb = glass.bits() as *const u32;
        if nb.is_null() || sw < w || sh < h || !self.comp.ensure(w, h) { return false; }
        let r = self.radius_at(now);
        let spec = self.ring_spec(now, r);
        unsafe {
            compose_frame(self.old.bits, nb, sw as usize, self.comp.bits, w, h, spec);
        }
        self.comp.present(hdc)
    }

}

mod reveal_end;
mod reveal_spring;
pub use reveal_end::*;

impl Default for GlassReveal {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
impl GlassReveal {
    pub(crate) fn test_surface(&mut self, w: i32, h: i32) -> bool { self.old.ensure(w, h) }
    pub(crate) fn test_fill(&mut self, px: u32) {
        for i in 0..(self.old.w as usize * self.old.h as usize) { unsafe { *self.old.bits.add(i) = px; } }
    }
    pub(crate) fn test_compose(&mut self, new_bits: *const u32, w: i32, h: i32, now: u64) -> bool {
        if !self.active || !self.old.matches(w, h) || !self.comp.ensure(w, h) { return false; }
        let r = self.radius_at(now);
        let spec = self.ring_spec(now, r);
        unsafe { compose_frame(self.old.bits, new_bits, w as usize, self.comp.bits, w, h, spec); }
        true
    }
    pub(crate) fn test_comp_bits(&self) -> *mut u32 { self.comp.bits }
}
