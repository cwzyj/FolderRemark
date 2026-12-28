use core::ptr::{null, null_mut};
use crate::actions_kernel::{set_dark_mode, tray_remove};
use crate::config::cfg_dword_get;
use crate::consts::TIMER_ANIM;
use crate::editor::{editor_refresh_aux, get_edit_text};
use crate::glass::apply_acrylic;
use crate::ini::sanitize_note;
use crate::memtrim::acrylic_attach_allowed;
use crate::pinboard::pinboard_refresh_theme;
use crate::shortcuts::{is_modifier_vk, mods_down, ScKey};
use crate::state::State;
use crate::theme::{is_dark_mode, is_glass_mode, system_dark_mode};
use crate::ui_types::Mode;
use crate::win32::{CloseHandle, HWND, InvalidateRect, IsWindowVisible, KillTimer, PostQuitMessage};

/// 处理 `WM_THEMECHANGE`，同步主题相关的外观状态并请求重绘。
pub(super) fn wm_themechange(hwnd: HWND, st: &mut State) -> isize {
            pinboard_refresh_theme();
            // 主题切换后同步 Acrylic 色调。只有可见且未挂起时才重新挂载，避免托盘态恢复 DWM 表面。
            if is_glass_mode() && acrylic_attach_allowed(st) {
                st.acrylic = apply_acrylic(hwnd);
            }
            unsafe { if IsWindowVisible(hwnd) != 0 { InvalidateRect(hwnd, null(), 0); } }
            0
}

/// WM_NCACTIVATE handler for the stateful main-window path.
pub(super) fn wm_nc_activate(hwnd: HWND, _wp: usize, st: &mut State) -> isize {
    if is_glass_mode() && acrylic_attach_allowed(st) {
        st.acrylic = apply_acrylic(hwnd);
    }
    unsafe { InvalidateRect(hwnd, null(), 0); }
    1
}

/// WM_ACTIVATE handler. Acrylic is reapplied on both activation message paths.
pub(super) fn wm_activate(hwnd: HWND, _wp: usize, st: &mut State) -> isize {
    unsafe {
        if is_glass_mode() && acrylic_attach_allowed(st) {
            st.acrylic = apply_acrylic(hwnd);
        }
        InvalidateRect(hwnd, null(), 0);
    }
    0
}

/// 处理 `WM_SETTINGCHANGE`，刷新动效偏好和系统主题变化。
pub(super) fn wm_settingchange(hwnd: HWND, st: &mut State) -> isize {
            crate::ease::refresh_motion_pref();
            if is_glass_mode() && acrylic_attach_allowed(st) {
                // 透明效果或壁纸等系统设置变化后重新确认 Acrylic 状态并重绘。
                st.acrylic = apply_acrylic(hwnd);
                unsafe { InvalidateRect(hwnd, null(), 0); }
            }
            if cfg_dword_get("DarkMode").is_none() {
                let sys = system_dark_mode();
                if sys != is_dark_mode() {
                    set_dark_mode(st, sys, false, true);
                }
            }
            0
}

/// 处理 `WM_KEYUP`，更新快捷键录制中的修饰键预览。
pub(super) fn wm_keyup(hwnd: HWND, wp: usize, st: &mut State) -> isize {
            let vk = wp as u32;
            if st.recording.is_some() && is_modifier_vk(vk) {
                let (mut c, mut a, mut s) = mods_down();
                if matches!(vk, 0x10 | 0xA0 | 0xA1) { s = false; }
                if matches!(vk, 0x11 | 0xA2 | 0xA3) { c = false; }
                if matches!(vk, 0x12 | 0xA4 | 0xA5) { a = false; }
                st.rec_preview = if c || a || s { Some(ScKey { ctrl: c, alt: a, shift: s, vk: 0 }) } else { None };
                unsafe { InvalidateRect(hwnd, null(), 0); }
            }
            0
}

/// 处理 `WM_COMMAND`，分发编辑器和两个顶层搜索框的通知。
pub(super) fn wm_command(hwnd: HWND, wp: usize, lp: isize, st: &mut State) -> isize {
            let raw_id = (wp & 0xFFFF) as u32;
            // 搜索框是顶层 EDIT，没有子控件 ID，按 lParam 中的窗口句柄归类为 2 或 3。
            let ctl = lp as HWND;
            let id = if raw_id == 0 {
                if !ctl.is_null() && ctl == st.ov_search { 2 } else if !ctl.is_null() && ctl == st.settings_search { 3 } else { 0 }
            } else { raw_id };
            let code = ((wp >> 16) & 0xFFFF) as u32;
            if st.mode == Mode::Editor && id == 1 && !st.edit.is_null() {
                match code {
                    0x0300 => {
                        // EN_CHANGE：按保存时相同的空白折叠规则统计字符数，保持与实际保存一致。
                        let n = sanitize_note(&get_edit_text(st.edit)).chars().count();
                        st.note_len = n;
                        editor_refresh_aux(st);
                        st.layout();
                        unsafe { InvalidateRect(hwnd, null(), 0); }
                    }
                    0x0100 => {
                        // EN_SETFOCUS
                        st.edit_focused = true;
                        unsafe {
                            InvalidateRect(hwnd, null(), 0);
                            InvalidateRect(st.edit, null(), 1);
                        }
                    }
                    0x0200 => {
                        // EN_KILLFOCUS
                        st.edit_focused = false;
                        unsafe {
                            InvalidateRect(hwnd, null(), 0);
                            InvalidateRect(st.edit, null(), 1);
                        }
                    }
                    _ => {}
                }
            } else if st.mode == Mode::Config && id == 2 && !st.ov_search.is_null() {
                match code {
                    0x0300 => {
                        st.ov_scroll = 0;
                        st.ov_backlinks_mode = None;
                        st.layout();
                        unsafe { InvalidateRect(hwnd, null(), 0); }
                    }
                    0x0100 => {
                        st.ov_search_focused = true;
                        unsafe { InvalidateRect(hwnd, null(), 0); }
                    }
                    0x0200 => {
                        st.ov_search_focused = false;
                        unsafe { InvalidateRect(hwnd, null(), 0); }
                    }
                    _ => {}
                }
            } else if st.mode == Mode::Config && id == 3 && !st.settings_search.is_null() && code == 0x0300 {
                // EN_CHANGE：匹配结果变化时重置选中项，重新排列按钮并重绘浮层。
                st.settings_search_sel = 0;
                st.layout();
                unsafe { InvalidateRect(hwnd, null(), 0); }
            }
            0
}

/// 处理 `WM_DESTROY`，释放窗口级资源并结束消息循环。
pub(super) fn wm_destroy(hwnd: HWND, st: &mut State) -> isize {
            if st.timer_on {
                unsafe { KillTimer(hwnd, TIMER_ANIM); }
                st.timer_on = false;
            }
            st.in_size_move = false;
            st.sync_hi_res_timer();
            tray_remove(st);
            if !st.mutex.is_null() {
                unsafe { CloseHandle(st.mutex); }
                st.mutex = null_mut();
            }
            unsafe { PostQuitMessage(0); }
            0
}

