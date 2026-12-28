use core::ptr::null;
use crate::consts::{GWLP_USERDATA, WM_ACTIVATE, WM_APP_QUICK_TOGGLE, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SYSKEYDOWN, WM_TIMER};
use crate::quickpick::{qp_activate, qp_draw, qp_handle_anim_timer, qp_hide_window, qp_wake_timer, QP_HWND, qp_keep_sel_visible, QP_OLD_EDIT_PROC, qp_refresh_results, qp_row_index_at, QPState, quickpick_toggle_by_hwnd, TIMER_QP_ANIM};
use crate::shortcuts::key_down;
use crate::theme::{C_INPUT_BG, C_TEXT, cached_brush, with_gp};
use crate::win32::{BeginPaint, BitBlt, CallWindowProcW, CreateCompatibleBitmap, CreateCompatibleDC, DefWindowProcW, DeleteDC, DeleteObject, edit_select_all, EndPaint, GetClientRect, GetKeyState, GetWindowLongPtrW, HDC, HWND, ime_composing, InvalidateRect, PAINTSTRUCT, RECT, SelectObject, SetBkColor, SetTextColor, show_edit_context_menu};
use std::sync::atomic::Ordering;

pub fn qp_handle_nav_key(qp: &mut QPState, vk: u32) -> bool {
    match vk {
        38 /*Up*/ => {
            if !qp.results.is_empty() {
                qp.sel = if qp.sel == 0 { qp.results.len() - 1 } else { qp.sel - 1 };
                qp_keep_sel_visible(qp);
                qp_wake_timer(qp);
                unsafe { InvalidateRect(qp.hwnd, null(), 0); }
            }
            true
        }
        40 /*Down*/ => {
            if !qp.results.is_empty() {
                qp.sel = (qp.sel + 1) % qp.results.len();
                qp_keep_sel_visible(qp);
                qp_wake_timer(qp);
                unsafe { InvalidateRect(qp.hwnd, null(), 0); }
            }
            true
        }
        13 /*Enter*/ => {
            let ctrl = unsafe { GetKeyState(0x11) } < 0;
            qp_activate(qp, ctrl);
            true
        }
        27 /*Esc*/ => {
            qp_hide_window(qp);
            true
        }
        _ => false,
    }
}

pub extern "system" fn qp_edit_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    // 中文输入法组字期间不拦截 Enter/方向键，否则选候选词会误触发结果切换
    let composing = ime_composing(hwnd);
    if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
        if !composing && wp as u32 == 0x41 && key_down(0x11) {
            edit_select_all(hwnd);
            return 0;
        }
        if !composing {
            let qp_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut QPState;
            if !qp_ptr.is_null()
                && qp_handle_nav_key(unsafe { &mut *qp_ptr }, wp as u32) {
                    return 0;
                }
        }
    }
    if msg == 0x007B { // WM_CONTEXTMENU
        if show_edit_context_menu(hwnd) { return 0; }
    }
    if msg == WM_CHAR {
        let c = wp as u32;
        if c == 13 || c == 27 { return 0; } // 吞掉回车/Esc 默认蜂鸣
    }
    let old = QP_OLD_EDIT_PROC.load(Ordering::Relaxed);
    if old != 0 {
        unsafe { CallWindowProcW(old, hwnd, msg, wp, lp) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }
}

pub extern "system" fn qp_wnd_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let qp_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut QPState;
    match msg {
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let w = rc.right.max(1);
            let h = rc.bottom.max(1);
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(mem, bmp);
            if !qp_ptr.is_null() {
                let qp = &mut *qp_ptr;
                with_gp(mem, || qp_draw(qp, mem));
            }
            BitBlt(hdc, 0, 0, w, h, mem, 0, 0, 0x00CC0020);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(hwnd, &ps);
            0
        },
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => 1, // MA_ACTIVATE
        WM_MOUSEMOVE => {
            if !qp_ptr.is_null() {
                let qp = unsafe { &mut *qp_ptr };
                let x = (lp & 0xFFFF) as i16 as i32;
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                if let Some(idx) = qp_row_index_at(qp, x, y) {
                    if qp.sel != idx {
                        qp.sel = idx;
                        qp_wake_timer(qp);
                        unsafe { InvalidateRect(hwnd, null(), 0); }
                    }
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if !qp_ptr.is_null() {
                let qp = unsafe { &mut *qp_ptr };
                let x = (lp & 0xFFFF) as i16 as i32;
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                if let Some(idx) = qp_row_index_at(qp, x, y) {
                    qp.sel = idx;
                    let ctrl = unsafe { GetKeyState(0x11) } < 0;
                    qp_activate(qp, ctrl);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            if !qp_ptr.is_null() {
                let qp = unsafe { &mut *qp_ptr };
                let delta = ((wp >> 16) & 0xFFFF) as i16 as i32;
                if !qp.results.is_empty() {
                    if delta > 0 { qp.sel = qp.sel.saturating_sub(1); } else { qp.sel = (qp.sel + 1).min(qp.results.len() - 1); }
                    qp_keep_sel_visible(qp);
                    qp_wake_timer(qp);
                    unsafe { InvalidateRect(hwnd, null(), 0); }
                }
            }
            0
        }
        WM_TIMER => {
            if wp == TIMER_QP_ANIM && !qp_ptr.is_null() {
                qp_handle_anim_timer(unsafe { &mut *qp_ptr });
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if !qp_ptr.is_null() && qp_handle_nav_key(unsafe { &mut *qp_ptr }, wp as u32) {
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_CTLCOLOREDIT => {
            unsafe {
                let hdc = wp as HDC;
                SetBkColor(hdc, C_INPUT_BG());
                SetTextColor(hdc, C_TEXT());
            }
            cached_brush(C_INPUT_BG()) as isize
        }
        WM_COMMAND => {
            let id = (wp & 0xFFFF) as u32;
            let code = ((wp >> 16) & 0xFFFF) as u32;
            if id == 1 && code == 0x0300 && !qp_ptr.is_null() {
                let qp = unsafe { &mut *qp_ptr };
                qp.sel = 0;
                qp.scroll = 0;
                qp_refresh_results(qp);
        if !qp.edit.is_null() { unsafe { InvalidateRect(qp.edit, null(), 0); } }
            }
            0
        }
        WM_ACTIVATE => {
            if (wp & 0xFFFF) == 0 && !qp_ptr.is_null() { // WA_INACTIVE：点击外部自动收起
                qp_hide_window(unsafe { &mut *qp_ptr });
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_APP_QUICK_TOGGLE => {
            quickpick_toggle_by_hwnd(hwnd);
            0
        }
        WM_CLOSE => {
            if !qp_ptr.is_null() {
                qp_hide_window(unsafe { &mut *qp_ptr });
            }
            0
        }
        WM_DESTROY => {
            // 绝不 PostQuitMessage：浮窗关闭只隐藏自身
            QP_HWND.store(0, Ordering::Relaxed);
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

