//! 设置搜索原生 EDIT 子类：Esc 关闭、↑↓ 切换结果、Enter 跳转；中文输入法组字期间不拦截按键。

use std::sync::atomic::{AtomicIsize, Ordering};
use crate::consts::{GWLP_USERDATA, WM_KEYDOWN};
use crate::redesign::search_ui;
use crate::state::State;
use crate::theme::{cached_brush, C_INPUT_BG};
use crate::ui_types::Mode;
use crate::win32::{CallWindowProcW, DefWindowProcW, FillRect, GetClientRect, GetWindowLongPtrW, HDC, HWND};

pub static SETTINGS_SEARCH_OLD_PROC: AtomicIsize = AtomicIsize::new(0);

pub extern "system" fn settings_search_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == 0x0014 {
        unsafe {
            let mut cr = crate::win32::RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut cr);
            FillRect(wp as HDC, &cr, cached_brush(C_INPUT_BG()));
        }
        return 1;
    }
    let sp = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
    if !sp.is_null() {
        let st = unsafe { &mut *sp };
        if msg == WM_KEYDOWN && st.mode == Mode::Config && st.settings_search_open {
            let vk = wp as u32;
            if vk == 0x1B { search_ui::close(st, true); return 0; }
            if vk == 0x26 { search_ui::move_sel(st, -1); return 0; }
            if vk == 0x28 { search_ui::move_sel(st, 1); return 0; }
            if vk == 0x0D { search_ui::jump_selected(st); return 0; }
        }
        if msg == 0x0102 /*WM_CHAR*/ && (wp as u32 == 13 || wp as u32 == 27) { return 0; }
    }
    let old = SETTINGS_SEARCH_OLD_PROC.load(Ordering::Relaxed);
    if old != 0 {
        unsafe { CallWindowProcW(old, hwnd, msg, wp, lp) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }
}