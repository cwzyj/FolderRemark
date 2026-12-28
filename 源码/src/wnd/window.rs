use core::ffi::c_void;
use core::ptr::null;
use std::sync::atomic::Ordering;
use crate::consts::{DRAG_H_EDITOR, DRAG_H_MAIN, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_DISALLOW_PEEK, DWMWA_EXCLUDED_FROM_PEEK, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, GWLP_USERDATA, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, WM_KEYDOWN, WM_SETTEXT};
use crate::noteindex::note_paths_match;
use crate::overview_actions::overview_open_editor;
use crate::overview_data::overview_filtered_items;
use crate::state::State;
use crate::theme::{C_INPUT_BG, cached_brush};
use crate::ui_types::{BtnKind, Mode};
use crate::win32::{CallWindowProcW, DwmSetWindowAttribute, FillRect, GetAncestor, GetClientRect, GetCursorPos, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, HDC, HWND, InvalidateRect, IsZoomed, POINT, RECT, SendMessageW, SetFocus, wide, WindowFromPoint};

/// 无系统标题栏时的拖动区判定：顶部拖动带内且不压在自绘窗口按钮上则按标题栏处理
/// 纯函数：按窗口外框内坐标计算边框缩放命中码（便于单元测试与复用）
pub fn resize_border_hit(px: i32, py: i32, ww: i32, wh: i32, border: i32, corner: i32) -> isize {
    if px < 0 || py < 0 || px >= ww || py >= wh { return -1; } // -1 表示不在窗口内
    let on_l = px < border;
    let on_r = px >= ww - border;
    let on_t = py < border;
    let on_b = py >= wh - border;
    let in_cl = px < corner;
    let in_cr = px >= ww - corner;
    let in_ct = py < corner;
    let in_cb = py >= wh - corner;
    if (on_t && on_l) || (in_ct && in_cl) { return HTTOPLEFT; }
    if (on_t && on_r) || (in_ct && in_cr) { return HTTOPRIGHT; }
    if (on_b && on_l) || (in_cb && in_cl) { return HTBOTTOMLEFT; }
    if (on_b && on_r) || (in_cb && in_cr) { return HTBOTTOMRIGHT; }
    if on_l { return HTLEFT; }
    if on_r { return HTRIGHT; }
    if on_t { return HTTOP; }
    if on_b { return HTBOTTOM; }
    HTCLIENT
}

/// 无边框窗口命中测试：以窗口外框为基准做宽边框热区（默认 9px 边 / 13px 角），
/// 返回 HTLEFT 等非客户区码交给 Windows 原生缩放循环，光标自动变成双向缩放箭头。
pub fn hit_test_drag(st: &State, lp: isize) -> isize {
    unsafe {
        let sx = (lp & 0xFFFF) as i16 as i32;
        let sy = ((lp >> 16) & 0xFFFF) as i16 as i32;
        let mut wrc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(st.hwnd, &mut wrc);
        let ww = (wrc.right - wrc.left).max(1);
        let wh = (wrc.bottom - wrc.top).max(1);
        let px = sx - wrc.left;
        let py = sy - wrc.top;

        // 最大化时不允许边框拉伸，标题栏仍可拖动还原
        if IsZoomed(st.hwnd) == 0 {
            let bpx = ((9.0 * st.scale).round() as i32).max(6);
            let corner = ((13.0 * st.scale).round() as i32).max(10);
            let h = resize_border_hit(px, py, ww, wh, bpx, corner);
            if h != HTCLIENT && h != -1 { return h; }
        }
        if px < 0 || py < 0 || px >= ww || py >= wh { return HTCLIENT; }

        let drag_h = st.px(if st.mode == Mode::Editor { DRAG_H_EDITOR } else { DRAG_H_MAIN });
        if py >= drag_h { return HTCLIENT; }
        // 标题带内压在任意可见自绘按钮（含最小化/关闭/复制链接）上时不触发窗口拖动
        let cl_x = px;
        let cl_y = py;
        for b in st.buttons.iter() {
            if b.visible && cl_x >= b.x && cl_x < b.x + b.w && cl_y >= b.y && cl_y < b.y + b.h {
                return HTCLIENT;
            }
        }
        HTCAPTION
    }
}

pub static OV_SEARCH_OLD_PROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// 总览搜索框键盘：Esc 清空或退出焦点，↑↓ 选择条目并保持滚动可见，Enter 打开对应目录编辑小窗
pub extern "system" fn ov_search_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == 0x0014 {
        // WM_ERASEBKGND：显式按当前主题色擦除，避免主题化 EDIT 在深色模式下用白底覆盖
        unsafe {
            let mut cr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut cr);
            FillRect(wp as HDC, &cr, cached_brush(C_INPUT_BG()));
        }
        return 1;
    }
    let sp = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
    if !sp.is_null() && msg == WM_KEYDOWN {
        let st = unsafe { &mut *sp };
        let vk = wp as u32;
        if vk == 0x1B {
            if st.ov_history_mode.is_some() {
                st.ov_history_mode = None;
                st.ov_scroll = 0;
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            } else if !st.ov_filter_tag.is_empty() || st.ov_backlinks_mode.is_some() || st.ov_health_only {
                st.ov_filter_tag.clear();
                st.ov_backlinks_mode = None;
                st.ov_health_only = false;
                st.ov_scroll = 0;
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            } else if unsafe { GetWindowTextLengthW(hwnd) } > 0 {
                let e = wide("");
                unsafe { SendMessageW(hwnd, WM_SETTEXT, 0, e.as_ptr() as isize); }
            } else {
                unsafe { SetFocus(st.hwnd); }
            }
            return 0;
        }
        if vk == 0x28 || vk == 0x26 {
            let items = overview_filtered_items(st);
            if !items.is_empty() {
                let cur = items.iter().position(|it| note_paths_match(&it.path, &st.ov_sel_path)).map(|v| v as i32).unwrap_or(-1);
                let ni = if vk == 0x28 { (cur + 1).min(items.len() as i32 - 1) } else { (cur - 1).max(0) }.max(0);
                let vis = crate::redesign::ov_metrics(st).vis_slots.max(1) as i32;
                let start = st.ov_scroll as i32;
                if ni < start { st.ov_scroll = ni as usize; }
                else if ni >= start + vis { st.ov_scroll = (ni - vis + 1) as usize; }
                st.ov_sel_path = items[ni as usize].path.clone();
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
            return 0;
        }
        if vk == 0x0D {
            let items = overview_filtered_items(st);
            if let Some(it) = items.iter().find(|it| note_paths_match(&it.path, &st.ov_sel_path)).or_else(|| items.first()) {
                overview_open_editor(&it.path);
            }
            return 0;
        }
    }
    unsafe { CallWindowProcW(OV_SEARCH_OLD_PROC.load(Ordering::Relaxed), hwnd, msg, wp, lp) }
}

/// 鼠标当前是否仍在窗口本身（含 EDIT 等子控件）上，避免子控件触发父窗口 WM_MOUSELEAVE 时误判为移出。
pub fn cursor_over_root(hwnd: HWND) -> bool {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 { return true; }
        let h = WindowFromPoint(pt);
        if h.is_null() { return false; }
        GetAncestor(h, 2 /*GA_ROOT*/) == hwnd
    }
}

/// 鼠标回到窗口：始终使用实时画布（不再截屏贴旧图，也不再轮询任务栏 Peek）。
pub fn on_cursor_enter(st: &mut State) {

    st.cursor_inside = true;
}

/// 鼠标离开客户区/非客户区共同处理：清悬停高亮。
pub fn on_cursor_leave(st: &mut State, hwnd: HWND) {
    st.tracking = false;
    // 拖动步进器滑轨期间已 SetCapture，指针移出客户区仍由本窗接收移动消息，保持高亮不闪断
    if st.stepper_drag.is_some() { return; }
    // 进入 EDIT 等子控件或从非客户区回到客户区时指针还在本窗口根内，不算移出
    if cursor_over_root(hwnd) {
        on_cursor_enter(st);
        return;
    }
    st.cursor_inside = false;

    if let Some(i) = st.hover {
        st.hover = None;
        let was_info = st.buttons.get(i).map(|b| b.kind == BtnKind::Info).unwrap_or(false);
        unsafe {
            if was_info {
                InvalidateRect(hwnd, null(), 0);
            } else if let Some(b) = st.buttons.get(i) {
                let rc = RECT { left: b.x - 3, top: b.y - 3, right: b.x + b.w + 3, bottom: b.y + b.h + 3 };
                InvalidateRect(hwnd, &rc, 0);
            } else {
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }
}

/// 统一应用无边框窗口的 Win11 DWM 外观：关闭 DWM 圆角裁剪（避免深色 Acrylic 外角露出亮色背景
/// 形成白色楔形毛边，轮廓由整窗满覆盖画布 + 内描边承担）+ 禁止 DWM 自身绘制边框；Win10 调用失败时静默忽略。
pub fn apply_borderless_dwm(hwnd: HWND) {
    if hwnd.is_null() { return; }
    unsafe {
        let corner: u32 = DWMWCP_DONOTROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const u32 as *const c_void, 4);
        let none: u32 = DWMWA_COLOR_NONE;
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &none as *const u32 as *const c_void, 4);
        // Keep the normal taskbar thumbnail/Peek pipeline.
        let allow_peek: u32 = 0;
        DwmSetWindowAttribute(hwnd, DWMWA_DISALLOW_PEEK, &allow_peek as *const u32 as *const c_void, 4);
        // Activation reattaches Acrylic instead of suppressing Peek.
        DwmSetWindowAttribute(hwnd, DWMWA_EXCLUDED_FROM_PEEK, &allow_peek as *const u32 as *const c_void, 4);
    }
}

