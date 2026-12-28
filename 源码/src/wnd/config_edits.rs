//! 主界面配置页的搜索框原生 EDIT：总览搜索框（ID=2）与设置搜索框（ID=3），统一创建/子类化/提示文案/定位。
//!
//! 两者都用「归属主窗的 WS_POPUP 顶层 EDIT」而不是 WS_CHILD：
//! 主窗开启毛玻璃（SetWindowCompositionAttribute Acrylic）后，子 HWND 不会进入 DWM 合成画面，
//! 只能看到系统光标而看不到输入文字；独立顶层 EDIT 由 DWM 单独合成，毛玻璃与不透明模式都能正常显示。

use core::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use crate::consts::{EM_SETCUEBANNER, ES_AUTOHSCROLL, GWLP_USERDATA, GWLP_WNDPROC, SW_HIDE, SW_SHOW, WM_SETFONT, WS_POPUP, WS_TABSTOP};
use crate::i18n::tr;
use crate::state::State;
use crate::win32::{
    ClientToScreen, CombineRgn, CreateEllipticRgn, CreateRectRgn, CreateRoundRectRgn, CreateWindowExW, DeleteObject,
    GetWindowRect, HINSTANCE, HWND, InvalidateRect, IsIconic, IsWindowVisible, POINT, RECT, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, SetWindowRgn, SetWindowTheme, ShowWindow, UpdateWindow, wide,
};
use super::{OV_SEARCH_OLD_PROC, SETTINGS_SEARCH_OLD_PROC, ov_search_proc, settings_search_proc};

const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const SWP_NOZORDER_NOREDRAW_NOACTIVATE: u32 = 0x001C;
// Win32 区域组合常量：RGN_AND=1（2=OR，3=XOR，4=DIFF）。误写成 3 会把「圆内露出 EDIT」变成取反，
// 表现为圆形扩散扫过搜索框时文字凭空消失、只剩右侧圆外旧像素；单测 `rgn_and_constant_keeps_intersection` 守住。
const RGN_AND: i32 = 1;

/// 总览搜索框圆角半径（`sync_overview_search_box` 与换肤恢复共用唯一口径）。
#[inline]
pub fn overview_search_radius(scale: f32) -> i32 { (7.0 * scale).round().max(2.0) as i32 }

/// 设置搜索框圆角半径（`redesign/search_ui.rs` 与换肤恢复共用唯一口径）。
#[inline]
pub fn settings_search_radius(scale: f32) -> i32 { (8.0 * scale).round().max(2.0) as i32 }

fn make_search_edit(owner: HWND, inst: HINSTANCE, st_ptr: *mut State, cue: &str, proc_fn: usize, old_slot: &std::sync::atomic::AtomicIsize) -> HWND {
    let edit = unsafe {
        // 顶层 popup 的 hMenu 必须是 NULL（传控制 ID 会被当作非法菜单句柄导致创建失败）；
        // 通知归属改由 wm_command 按 lParam 的 HWND 识别。
        CreateWindowExW(
            WS_EX_TOOLWINDOW, wide("EDIT").as_ptr(), null(),
            WS_POPUP | WS_TABSTOP | ES_AUTOHSCROLL,
            0, 0, 10, 10, owner, null_mut(), inst, null_mut(),
        )
    };
    if !edit.is_null() {
        unsafe {
            let st = &*st_ptr;
            SetWindowTheme(edit, wide("Plain").as_ptr(), null());
            SetWindowLongPtrW(edit, GWLP_USERDATA, st_ptr as isize);
            SendMessageW(edit, WM_SETFONT, st.font_ui as usize, 1);
            let cue_w = wide(cue);
            SendMessageW(edit, EM_SETCUEBANNER, 1, cue_w.as_ptr() as isize);
            old_slot.store(SetWindowLongPtrW(edit, GWLP_WNDPROC, proc_fn as isize), Ordering::Relaxed);
        }
    }
    edit
}

/// 把一个搜索 EDIT 按主窗客户区矩形摆到屏幕对应位置，按需显示并同步圆角裁剪。
/// 归属顶层窗口不会随主窗客户区自动移动，所以每次布局/窗口移动/打开都要调用。
/// `preserve_region=true`（换肤动画进行中）时只移动/改尺寸，不把已被烘焙或圆裁剪改写的窗口区域重置为完整圆角。
pub fn place_popup_edit(edit: HWND, owner: HWND, r: &RECT, radius_px: i32, show: bool, preserve_region: bool) {
    if edit.is_null() || owner.is_null() { return; }
    // 顶层 popup 不随 owner 的可见性自动收敛：主窗隐藏（隐藏自启/托盘）或最小化时，
    // 任何后续布局/刷新都不能把它重新 ShowWindow 出来，统一在这里按 owner 状态拦截。
    let show = show && unsafe { IsWindowVisible(owner) != 0 && IsIconic(owner) == 0 };
    let ew = (r.right - r.left).max(1);
    let eh = (r.bottom - r.top).max(1);
    let mut tl = POINT { x: r.left, y: r.top };
    unsafe {
        ClientToScreen(owner, &mut tl);
        let mut cur = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(edit, &mut cur);
        let cw = cur.right - cur.left;
        let ch = cur.bottom - cur.top;
        if cur.left != tl.x || cur.top != tl.y || cw != ew || ch != eh {
            SetWindowPos(edit, null_mut(), tl.x, tl.y, ew, eh, SWP_NOZORDER_NOREDRAW_NOACTIVATE);
            if (cw != ew || ch != eh) && !preserve_region {
                let rad = radius_px.max(2);
                let rgn = CreateRoundRectRgn(0, 0, ew + 1, eh + 1, rad, rad);
                if !rgn.is_null() { SetWindowRgn(edit, rgn, 0); }
            }
            crate::win32::InvalidateRect(edit, null(), 0);
        }
        let visible = IsWindowVisible(edit) != 0;
        if show && !visible { ShowWindow(edit, SW_SHOW); }
        if !show && visible { ShowWindow(edit, SW_HIDE); }
    }
}

pub(super) fn create_config_edits(hwnd: HWND, inst: HINSTANCE, st: &mut State, st_ptr: *mut State) {
    st.ov_search = make_search_edit(hwnd, inst, st_ptr, tr("搜索备注、路径或 #标签…"), ov_search_proc as *const () as usize, &OV_SEARCH_OLD_PROC);
    st.settings_search = make_search_edit(hwnd, inst, st_ptr, tr("搜索设置名称、英文别名或拼音首字母…"), settings_search_proc as *const () as usize, &SETTINGS_SEARCH_OLD_PROC);
    st.layout();
}

/// 按 `now` 时刻的圆形扩散半径裁剪两个顶层搜索 EDIT：调用方必须传入与主窗本帧合成相同的 `now`
/// （`wm_paint` 每帧只取一次时间），否则 EDIT 会比主窗圆形边界超前/滞后约一帧。
/// 返回本次是否有 EDIT 被标记为需要重画（有才需要在主帧后同步 `UpdateWindow`）。
pub fn clip_search_edits_to_reveal(st: &mut State, now: u64) -> bool {
    let (cx, cy) = st.reveal.center();
    let r = st.reveal.current_radius(now);
    let scale = st.scale;
    let (owner, ov, set) = (st.hwnd, st.ov_search, st.settings_search);
    let mut touched = false;
    let mut dirty = false;
    for (idx, edit, rad) in [
        (0usize, ov, overview_search_radius(scale)),
        (1usize, set, settings_search_radius(scale)),
    ] {
        if edit.is_null() || unsafe { IsWindowVisible(edit) == 0 } { continue; }
        let last = st.reveal.popup_last_r(idx);
        let (changed, new_last, redraw) = clip_popup_edit_to_circle(edit, owner, rad, cx, cy, r, last);
        if changed {
            st.reveal.set_popup_last_r(idx, new_last);
            touched = true;
            dirty |= redraw;
        }
    }
    if touched { st.reveal.set_popups_clipped(true); }
    dirty
}

/// 换肤结束/中断/隐藏时恢复两个顶层搜索 EDIT 的完整圆角区域（隐藏的 EDIT 也要恢复，避免下次打开仍是裁剪态）。
pub fn restore_search_edit_regions(st: &State) {
    let scale = st.scale;
    for (edit, rad) in [
        (st.ov_search, overview_search_radius(scale)),
        (st.settings_search, settings_search_radius(scale)),
    ] {
        if edit.is_null() { continue; }
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if unsafe { GetWindowRect(edit, &mut rc) } == 0 { continue; }
        let ew = rc.right - rc.left;
        let eh = rc.bottom - rc.top;
        if ew <= 0 || eh <= 0 { continue; }
        let rad = rad.max(2);
        let rgn = unsafe { CreateRoundRectRgn(0, 0, ew + 1, eh + 1, rad, rad) };
        if rgn.is_null() { continue; }
        if unsafe { SetWindowRgn(edit, rgn, 1) } == 0 {
            unsafe { DeleteObject(rgn); }
        } else if unsafe { IsWindowVisible(edit) != 0 } {
            // 恢复圆角时让 EDIT 立即提交当前主题，避免真实窗口表面带着旧色追上主窗缓存帧。
            unsafe { InvalidateRect(edit, null(), 0); }
        }
    }
}

/// 同步重绘可见搜索 EDIT：烘焙换肤恢复完整区域后立即用当前主题内容覆盖旧窗口表面，避免露出旧帧一瞬。
pub fn refresh_visible_search_edits(st: &State) {
    for edit in [st.ov_search, st.settings_search] {
        if !edit.is_null() && unsafe { IsWindowVisible(edit) != 0 } {
            unsafe { UpdateWindow(edit); }
        }
    }
}

/// 把单个搜索 EDIT 的窗口区域设为「完整圆角 ∩ 圆形扩散范围」。
/// 返回 `(是否改写过区域, 供下次比较的半径, 是否需要重画 EDIT)`；圆未触及（空区域）与已全包（完整圆角）
/// 两个阶段只在进入时设置一次区域，不再逐帧 SetWindowRgn + 重画，避免 600ms 动画被 EDIT 刷新拖出掉帧。
fn clip_popup_edit_to_circle(edit: HWND, owner: HWND, rad: i32, cx: f32, cy: f32, r: f32, last_r: f32) -> (bool, f32, bool) {
    if edit.is_null() || owner.is_null() { return (false, last_r, false); }
    let mut er = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { GetWindowRect(edit, &mut er) } == 0 { return (false, last_r, false); }
    let mut tl = POINT { x: 0, y: 0 };
    if unsafe { ClientToScreen(owner, &mut tl) } == 0 { return (false, last_r, false); }
    let ew = er.right - er.left;
    let eh = er.bottom - er.top;
    if ew <= 0 || eh <= 0 { return (false, last_r, false); }
    // 圆变换到 EDIT 局部坐标（EDIT 客户区原点在 owner 客户区中的位置）。
    let lx = cx - (er.left - tl.x) as f32;
    let ly = cy - (er.top - tl.y) as f32;
    let wf = ew as f32;
    let hf = eh as f32;
    let near_dx = if lx < 0.0 { -lx } else if lx > wf { lx - wf } else { 0.0 };
    let near_dy = if ly < 0.0 { -ly } else if ly > hf { ly - hf } else { 0.0 };
    let far_dx = lx.abs().max((lx - wf).abs());
    let far_dy = ly.abs().max((ly - hf).abs());
    let near_d = (near_dx * near_dx + near_dy * near_dy).sqrt();
    let far_d = (far_dx * far_dx + far_dy * far_dy).sqrt();
    // 0=圆未触及（空区域） 1=部分相交（逐帧更新） 2=已全包（完整圆角）；-1=尚未裁剪过。
    let phase = |v: f32| if v < 0.0 { -1i8 } else if v <= near_d { 0 } else if v < far_d { 1 } else { 2 };
    let now_phase: i8 = if r <= near_d { 0 } else if r < far_d { 1 } else { 2 };
    if now_phase == phase(last_r) && (now_phase != 1 || (r - last_r).abs() < 0.5) {
        return (false, last_r, false);
    }
    let rad = rad.max(2);
    if now_phase == 0 {
        // 圆还没碰到 EDIT：空区域，圆外完全由旧帧快照展示旧颜色/旧文字。
        let empty = unsafe { CreateRectRgn(0, 0, 0, 0) };
        if empty.is_null() { return (false, last_r, false); }
        if unsafe { SetWindowRgn(edit, empty, 0) } == 0 {
            unsafe { DeleteObject(empty); }
            return (false, last_r, false);
        }
        return (true, r, false);
    }
    let full = unsafe { CreateRoundRectRgn(0, 0, ew + 1, eh + 1, rad, rad) };
    if full.is_null() { return (false, last_r, false); }
    if now_phase == 1 {
        let ir = r.round().max(1.0) as i32;
        let ix = lx.round() as i32;
        let iy = ly.round() as i32;
        let circle = unsafe { CreateEllipticRgn(ix - ir, iy - ir, ix + ir, iy + ir) };
        if !circle.is_null() {
            unsafe {
                CombineRgn(full, full, circle, RGN_AND);
                DeleteObject(circle);
            }
        }
    }
    if unsafe { SetWindowRgn(edit, full, 0) } == 0 {
        unsafe { DeleteObject(full); }
        return (false, last_r, false);
    }
    unsafe { InvalidateRect(edit, null(), 1); }
    (true, r, true)
}

#[cfg(test)]
mod tests {
    use super::RGN_AND;
    use crate::win32::RECT;
    use core::ffi::c_void;
    #[link(name = "gdi32", kind = "raw-dylib")]
    extern "system" {
        fn CreateRectRgn(l: i32, t: i32, r: i32, b: i32) -> *mut c_void;
        fn CreateEllipticRgn(l: i32, t: i32, r: i32, b: i32) -> *mut c_void;
        fn CombineRgn(dst: *mut c_void, s1: *mut c_void, s2: *mut c_void, mode: i32) -> i32;
        fn GetRgnBox(rgn: *mut c_void, rc: *mut RECT) -> i32;
        fn DeleteObject(obj: *mut c_void) -> i32;
    }

    #[test]
    fn rgn_and_constant_keeps_intersection() {
        // 搜索 EDIT 666×38，圆心在其局部坐标 (-176,746)、半径 760：与圆相交后只剩左下楔形
        // （上缘 y≈7 才进入圆，底缘右界≈98）；误用 XOR(3) 会把圆外整条矩形并回来（包围盒越出 EDIT、右缘=665），换肤时文字消失即由此而来。
        unsafe {
            let full = CreateRectRgn(0, 0, 666, 38);
            let circle = CreateEllipticRgn(-176 - 760, 746 - 760, -176 + 760, 746 + 760);
            assert_eq!(CombineRgn(full, full, circle, RGN_AND), 3);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetRgnBox(full, &mut rc);
            assert_eq!(rc.left, 0);
            assert_eq!(rc.top, 7);
            assert_eq!(rc.bottom, 38);
            assert!(rc.right >= 95 && rc.right <= 102, "right={}", rc.right);
            DeleteObject(circle);
            DeleteObject(full);
        }
    }
}
