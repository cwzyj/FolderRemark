use core::ptr::null;
use crate::consts::{NAV_H, NAV_TOP, SW_HIDE, SW_RESTORE, SW_SHOW, WM_APP_DESTROY};
use crate::glass::apply_acrylic;
use crate::memtrim::{acrylic_attach_allowed, release_hidden, restore_visible};
use crate::state::State;
use crate::theme::is_glass_mode;
use crate::ui_types::{Mode, Page};
use crate::win32::{HWND, InvalidateRect, PostMessageW, SetForegroundWindow, ShowWindow};

pub fn relayout(st: &mut State) {
    st.hover = None;
    st.pressed = None;
    st.layout();
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

/// 切页：清理悬停/录制状态并按当前页重建按钮布局，同时触发导航指示条滑动与入场微动效
pub fn switch_page(st: &mut State, page: Page) {
    if st.page == page {
        return;
    }
    st.page = page;
    st.hover = None;
    st.pressed = None;
    st.settings_search_highlight = None;
    if st.settings_search_open {
        st.settings_search_open = false;
        if !st.settings_search.is_null() { unsafe { ShowWindow(st.settings_search, SW_HIDE); } }
    }
    st.status.clear();
    st.status_ok = true;
    if st.recording.is_some() {
        st.recording = None;
        st.status = "已取消录制".to_string();
        st.status_ok = true;
    }
    st.rec_state = 0;
    st.rec_preview = None;
    st.rec_msg.clear();
    st.rec_flash_until = 0;
    st.rec_flash_slot = None;
    st.plugin_scroll = 0;
    st.ov_scroll = 0;
    st.ap_scroll = 0;
    st.page_scroll = 0;
    crate::redesign::sync_overview_search_box(st);
    st.nav_bar_from = if st.nav_bar_pos > 0.0 { st.nav_bar_pos } else { st.px(NAV_TOP) as f32 + st.px(NAV_H) as f32 / 2.0 };
    st.nav_bar_t = 0.0;
    st.page_anim_t = 0.0;
    st.ensure_timer();
    st.layout();
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

pub fn hide_main_to_tray(st: &mut State) {
    unsafe { ShowWindow(st.hwnd, SW_HIDE); }
    st.hover = None;
    st.pressed = None;
    st.recording = None;
    st.rec_preview = None;
    st.rec_state = 0;
    // 顶层搜索 EDIT 与渲染缓存统一由 release_hidden 收口隐藏（最小化/自启隐藏同路径）
    release_hidden(st);
}

pub fn show_main_window(st: &mut State) {
    st.recording = None;
    st.rec_preview = None;
    st.rec_state = 0;
    restore_visible(st);
    unsafe {
        ShowWindow(st.hwnd, SW_SHOW);
        ShowWindow(st.hwnd, SW_RESTORE);
        // 显式重新提交 Acrylic：隐藏期间 DWM 可能已撤掉模糊，而 st.acrylic 标记仍为 true 会让 ensure_acrylic 跳过
        if is_glass_mode() && acrylic_attach_allowed(st) {
            st.acrylic = apply_acrylic(st.hwnd);
        }
        SetForegroundWindow(st.hwnd);
        if st.mode == Mode::Config {
            crate::redesign::sync_overview_search_box(st);
        }
        InvalidateRect(st.hwnd, null(), 0);
    }
}

/// 延后销毁窗口：避免在持有 &mut State 的调用栈里同步 DestroyWindow 重入窗口过程
pub fn request_destroy(hwnd: HWND) {
    unsafe { PostMessageW(hwnd, WM_APP_DESTROY, 0, 0); }
}

pub fn close_or_hide(st: &mut State) {
    if st.mode == Mode::Config {
        hide_main_to_tray(st);
    } else {
        request_destroy(st.hwnd);
    }
}

