use core::ffi::c_void;
use core::ptr::{null, null_mut};
use crate::consts::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, EM_SETCUEBANNER, EM_SETSEL, ES_AUTOHSCROLL, GWLP_USERDATA, GWLP_WNDPROC, IDC_ARROW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_SETFONT, WS_CHILD, WS_POPUP, WS_TABSTOP, WS_VISIBLE};
use crate::quickpick::{QP_CACHE, QP_CLASS_INIT, qp_edit_proc, qp_hide_window, QP_HWND, QP_OLD_EDIT_PROC, qp_refresh_results, qp_window_size, qp_wnd_proc, QPState};
use crate::state::State;
use crate::theme::{is_dark_mode, make_font};
use crate::win32::{app_icon, BringWindowToTop, CreateWindowExW, DwmSetWindowAttribute, GetSystemMetrics, GetWindowLongPtrW, HANDLE, HWND, InvalidateRect, IsWindowVisible, LoadCursorW, RegisterClassExW, SendMessageW, SetFocus, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, wide, WNDCLASSEXW};
use std::sync::atomic::Ordering;
use std::time::Instant;

pub fn ensure_quickpick_window(st: &State) -> HWND {
    unsafe {
        if QP_HWND.load(Ordering::Relaxed) != 0 {
            return QP_HWND.load(Ordering::Relaxed) as HWND;
        }
        let inst = st.inst;
        QP_CLASS_INIT.get_or_init(|| {
            let cls = wide("FolderRemarkQuickPickWnd");
            let wc = WNDCLASSEXW {
                cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0x0002_0000, // CS_DROPSHADOW
                wnd_proc: qp_wnd_proc as *const () as usize,
                cls_extra: 0, wnd_extra: 0, inst,
                icon: app_icon(false),
                cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
                background: null_mut(), menu_name: null(),
                class_name: cls.as_ptr(), icon_sm: app_icon(true),
            };
            RegisterClassExW(&wc);
            true
        });
        let qp = Box::new(QPState {
            hwnd: null_mut(), edit: null_mut(), inst,
            scale: st.scale, results: Vec::new(), sel: 0, scroll: 0,
            font_ui: make_font((14.0 * st.scale).round() as i32, 400, "Microsoft YaHei UI"),
            font_small: make_font((11.5 * st.scale).round() as i32, 400, "Microsoft YaHei UI"),
            font_btn: make_font((13.0 * st.scale).round() as i32, 600, "Microsoft YaHei UI"),
            exe: st.exe.clone(),
            t0: Instant::now(),
            anim_from_h: 0.0,
            anim_to_h: 0.0,
            anim_t0: None,
            row_fx: crate::redesign::row_fx::RowFx::new(),
        });
        let qptr = Box::into_raw(qp);
        let cls = wide("FolderRemarkQuickPickWnd");
        let title = wide("快捷搜索备注");
        let (w, h) = qp_window_size(st.scale, 0);
        let exstyle = 0x0008 | 0x0080; // WS_EX_TOPMOST | WS_EX_TOOLWINDOW
        let hwnd = CreateWindowExW(exstyle, cls.as_ptr(), title.as_ptr(), WS_POPUP | 0x0200_0000, 0, 0, w, h, null_mut(), null_mut(), inst, null_mut());
        if hwnd.is_null() {
            drop(Box::from_raw(qptr));
            return null_mut();
        }
        (*qptr).hwnd = hwnd;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, qptr as isize);
        let da: u32 = if is_dark_mode() { 1 } else { 0 };
        DwmSetWindowAttribute(hwnd, 20, &da as *const u32 as *const c_void, 4);
        let corner: u32 = DWMWCP_ROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const u32 as *const c_void, 4);

        // 搜索框子控件：宽度留出左侧放大镜位置，带原生占位提示
        let e_left = (46.0 * st.scale).round() as i32;
        let e_top = (13.0 * st.scale).round() as i32;
        let e_h = (30.0 * st.scale).round() as i32;
        let e_w = w - e_left - (18.0 * st.scale).round() as i32;
        let cue = wide("搜索备注内容、路径或 #标签…");
        let edit = CreateWindowExW(0, wide("EDIT").as_ptr(), null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL, e_left, e_top, e_w, e_h, hwnd, 1usize as HANDLE, inst, null_mut());
        if !edit.is_null() {
            (*qptr).edit = edit;
            SetWindowLongPtrW(edit, GWLP_USERDATA, qptr as isize);
            SendMessageW(edit, WM_SETFONT, (*qptr).font_ui as usize, 1);
            SendMessageW(edit, EM_SETCUEBANNER, 1, cue.as_ptr() as isize);
            let op = SetWindowLongPtrW(edit, GWLP_WNDPROC, qp_edit_proc as *const () as usize as isize);
            QP_OLD_EDIT_PROC.store(op, Ordering::Relaxed);
        }
        QP_HWND.store(hwnd as isize, Ordering::Relaxed);
        hwnd
    }
}

pub fn quickpick_toggle(st: &State) {
    unsafe {
        let hwnd = ensure_quickpick_window(st);
        if hwnd.is_null() { return; }
        let qp = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut QPState);
        if IsWindowVisible(hwnd) != 0 {
            qp_hide_window(qp);
            return;
        }
        qp_refresh_results(qp);
        if !qp.edit.is_null() { InvalidateRect(qp.edit, null(), 0); }
        let (w, h) = qp_window_size(qp.scale, qp.results.len());
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sw - w) / 2).max(0);
        let y = ((sh as f32) * 0.26).round() as i32;
        // 置顶显示并抢前台焦点（由全局热键/双击 Ctrl 触发时有前台权限）
        SetWindowPos(hwnd, (-1isize) as HWND, x, y, w, h, 0x0040); // SWP_SHOWWINDOW
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        BringWindowToTop(hwnd);
        if !qp.edit.is_null() {
            SetFocus(qp.edit);
            SendMessageW(qp.edit, EM_SETSEL, 0, -1);
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

pub fn quickpick_toggle_by_hwnd(qp_hwnd: HWND) {
    unsafe {
        if qp_hwnd.is_null() { return; }
        let qp = &mut *(GetWindowLongPtrW(qp_hwnd, GWLP_USERDATA) as *mut QPState);
        if IsWindowVisible(qp_hwnd) != 0 {
            qp_hide_window(qp);
            return;
        }
        qp_refresh_results(qp);
        if !qp.edit.is_null() { InvalidateRect(qp.edit, null(), 0); }
        let (w, h) = qp_window_size(qp.scale, qp.results.len());
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        SetWindowPos(qp_hwnd, (-1isize) as HWND, ((sw - w) / 2).max(0), ((sh as f32) * 0.26).round() as i32, w, h, 0x0040);
        ShowWindow(qp_hwnd, SW_SHOW);
        SetForegroundWindow(qp_hwnd);
        if !qp.edit.is_null() {
            SetFocus(qp.edit);
            SendMessageW(qp.edit, EM_SETSEL, 0, -1);
        }
        InvalidateRect(qp_hwnd, null(), 0);
    }
}

/// 释放快捷搜索的派生条目缓存（含小写/拼音副本），下次呼出时按索引与已知路径惰性重建。
pub fn trim_quick_cache() {
    if let Some(c) = QP_CACHE.get() {
        if let Ok(mut g) = c.lock() {
            g.idx_gen = u64::MAX;
            g.known_gen = u64::MAX;
            g.entries = std::sync::Arc::new(Vec::new());
        }
    }
}
