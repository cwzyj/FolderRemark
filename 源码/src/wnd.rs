use core::ptr::null;
use crate::actions_kernel::{close_or_hide, handle_record_key, handle_window_shortcut, on_menu_done, set_dark_mode, set_glass_mode, show_main_window, tray_add, tray_popup_menu};
use crate::activefolder::open_active_folder_editor;
use crate::consts::{GWLP_USERDATA, HOTKEY_ACTIVE_ID, HOTKEY_QUICK_ID, TIMER_ANIM, WM_ACTIVATE, WM_APP_DESTROY, WM_APP_GLASS, WM_APP_HEALTH_DONE, WM_APP_INDEX_DONE, WM_APP_MENU_DONE, WM_APP_PIN_ADD, WM_APP_QUICK_TOGGLE, WM_APP_SHOW, WM_APP_THEME, WM_APP_UPDATE, WM_APP_UPDATE_PACKAGE, WM_CAPTURECHANGED, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSELEAVE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCPAINT, WM_PAINT, WM_SETCURSOR, WM_SETTINGCHANGE, WM_SIZE, WM_SYSCHAR, WM_SYSKEYDOWN, WM_TIMER, WM_TRAY};
use crate::events::on_timer_tick;
use crate::memtrim::{trim_after_bulk_scan, trim_transient_caches, trim_working_set};
use crate::pinboard::{pinboard_drain_pending, WM_THEMECHANGE};
use crate::quickpick::quickpick_toggle;
use crate::state::State;
use crate::theme::{C_INPUT_BG, C_TEXT, cached_brush, is_dark_mode, is_glass_mode};
use crate::ui_types::{Mode, Page};
use crate::update::{on_update_package, on_update_result};
use crate::win32::{DefWindowProcW, DestroyWindow, GetMonitorInfoW, GetWindowLongPtrW, HDC, HWND, InvalidateRect, IsWindowVisible, IsZoomed, MonitorFromWindow, MONITORINFO, RECT, SetBkColor, SetTextColor};

mod config_edits;
mod gui;
mod gui_after;
mod settings_search_proc;
mod window;
mod wm_mouse;
mod wm_paint;
mod wm_resize;
mod wm_ui;

pub use config_edits::{
    clip_search_edits_to_reveal, overview_search_radius, place_popup_edit,
    refresh_visible_search_edits, restore_search_edit_regions, settings_search_radius,
};
pub use gui::*;
pub use settings_search_proc::*;
pub use window::*;

use wm_mouse::{wm_lbuttondown, wm_lbuttonup, wm_mousemove, wm_mousewheel, wm_ncmousemove, wm_setcursor};
use wm_paint::wm_paint;
use wm_resize::{wm_dpichanged, wm_exitsizemove, wm_getminmaxinfo, wm_size};
use wm_ui::{wm_activate, wm_command, wm_destroy, wm_keyup, wm_nc_activate, wm_settingchange, wm_themechange};

pub extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    // 延后销毁：在取 &mut State 之前处理，避免重入产生别名可变引用
    if msg == WM_APP_DESTROY {
        unsafe { DestroyWindow(hwnd); }
        return 0;
    }
    // 无边框客户区/非客户区消息必须在 CreateWindowEx 阶段就先处理：
    // 此时 GWLP_USERDATA 还没挂上 State，若落到 DefWindowProc，系统会按 WS_CAPTION/WS_THICKFRAME
    // 把客户区从右侧和底部缩小（WM_NCPAINT 又不绘制），表现为启动即出现右边/底部黑边、内容错位。
    if msg == WM_NCCALCSIZE {
        // 最大化时把客户区精确限制在当前显示器工作区，避免系统外扩导致右/下越界或任务栏遮挡
        unsafe {
            if wp != 0 && lp != 0 && IsZoomed(hwnd) != 0 {
                let hm = MonitorFromWindow(hwnd, 2);
                if !hm.is_null() {
                    let mut mi = MONITORINFO {
                        cb_size: std::mem::size_of::<MONITORINFO>() as u32,
                        rc_monitor: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                        rc_work: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                        dw_flags: 0,
                    };
                    if GetMonitorInfoW(hm, &mut mi) != 0 {
                        *(lp as *mut RECT) = mi.rc_work;
                    }
                }
            }
        }
        return 0;
    }
    if msg == WM_NCPAINT { return 0; }
    if msg == WM_NCACTIVATE {
        apply_borderless_dwm(hwnd);
        let sp = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
        if !sp.is_null() {
            return wm_nc_activate(hwnd, wp, unsafe { &mut *sp });
        }
        return 1;
    }
    let sp = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
    if sp.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    }
    let st = unsafe { &mut *sp };
    // 资源管理器重启后重建托盘图标
    if st.wm_taskbar_created != 0 && msg == st.wm_taskbar_created {
        if st.mode == Mode::Config && st.tray_added {
            st.tray_added = false;
            tray_add(st);
        }
        return 0;
    }
    match msg {
        WM_ERASEBKGND => 1,
        WM_GETMINMAXINFO => wm_getminmaxinfo(hwnd, lp, st),
        WM_NCCALCSIZE => {
            // 无边框自绘窗口：客户区始终覆盖整个外框。
            // wp=0 也必须返回 0：主窗补上原生 WS_CAPTION/WS_THICKFRAME 样式位后，
            // 某些激活/恢复路径会带 wp=0 调用 WM_NCCALCSIZE，若交给 DefWindowProc 会按系统边框
            // 把客户区从右侧/底部缩小，WM_NCPAINT 又被吞掉，表现为右边和底部出现黑边、内容整体错位。
            0
        }
        WM_NCPAINT => 0,
        0x0003 /*WM_MOVE*/ => {
            // 搜索框是归属顶层 EDIT，主窗移动时按新客户区位置同步，避免留在旧屏幕位置
            st.layout();
            0
        }
        WM_DPICHANGED => wm_dpichanged(hwnd, wp, lp, st),
        WM_SIZE => wm_size(hwnd, wp, st),
        WM_ENTERSIZEMOVE => {
            st.in_size_move = true;
            st.sync_hi_res_timer();
            0
        }
        WM_EXITSIZEMOVE => wm_exitsizemove(hwnd, st),
        WM_HOTKEY => {
            if wp as i32 == HOTKEY_QUICK_ID {
                quickpick_toggle(st);
            } else if wp as i32 == HOTKEY_ACTIVE_ID {
                open_active_folder_editor(st.exe.clone());
            }
            0
        }
        WM_APP_QUICK_TOGGLE => {
            quickpick_toggle(st);
            0
        }
        WM_APP_PIN_ADD => {
            pinboard_drain_pending();
            0
        }
        WM_APP_HEALTH_DONE => {
            if st.mode == Mode::Config && st.page == Page::Overview {
                st.layout();
                unsafe { InvalidateRect(hwnd, null(), 0); }
            }
            0
        }
        WM_APP_INDEX_DONE => {
            st.layout();
            unsafe {
                if IsWindowVisible(hwnd) == 0 {
                    // 隐藏/自启常驻时索引扫描完成：只保留 NOTE_INDEX，清掉派生缓存并再次回收
                    trim_transient_caches();
                    trim_working_set();
                } else {
                    // 可见态首次索引完成后回收扫描阶段占用的工作集，不打断当前渲染缓存
                    trim_after_bulk_scan();
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_THEMECHANGE => wm_themechange(hwnd, st),
        WM_PAINT => wm_paint(hwnd, st),
        WM_ACTIVATE => wm_activate(hwnd, wp, st),
        WM_NCHITTEST => hit_test_drag(st, lp),
        WM_NCLBUTTONDBLCLK => 0,
        WM_APP_SHOW => {
            if st.mode == Mode::Config {
                show_main_window(st);
            }
            0
        }
        WM_APP_MENU_DONE => {
            on_menu_done(st, wp, lp);
            0
        }
        WM_APP_UPDATE => {
            on_update_result(st, lp);
            0
        }
        WM_APP_UPDATE_PACKAGE => {
            on_update_package(st, wp, lp);
            0
        }
        WM_TRAY => {
            let ev = (lp & 0xFFFF) as u32;
            if ev == 0x0202 /*WM_LBUTTONUP*/ || ev == 0x0203 /*WM_LBUTTONDBLCLK*/ {
                show_main_window(st);
            } else if ev == 0x0205 /*WM_RBUTTONUP*/ {
                tray_popup_menu(st);
            }
            0
        }
        WM_MOUSEMOVE => wm_mousemove(hwnd, lp, st),
        WM_NCMOUSEMOVE => wm_ncmousemove(hwnd, st),
        WM_NCMOUSELEAVE => {
            on_cursor_leave(st, hwnd);
            0
        }
        WM_MOUSELEAVE => {
            on_cursor_leave(st, hwnd);
            0
        }
        WM_TIMER => {
            if wp == TIMER_ANIM {
                on_timer_tick(st);
            }
            0
        }
        WM_APP_GLASS => {
            if lp == 0x474C_4153 && (wp == 0 || wp == 1) && (wp == 1) != is_glass_mode() {
                set_glass_mode(st, wp == 1, false, true);
            }
            0
        }
        WM_APP_THEME => {
            if lp == 0x4644_524B && (wp == 0 || wp == 1) && (wp == 1) != is_dark_mode() {
                set_dark_mode(st, wp == 1, false, true);
            }
            0
        }
        WM_SETTINGCHANGE => wm_settingchange(hwnd, st),
        WM_KEYUP => wm_keyup(hwnd, wp, st),
        WM_MOUSEWHEEL => wm_mousewheel(hwnd, wp, st),
        WM_LBUTTONDOWN => wm_lbuttondown(hwnd, lp, st),
        WM_LBUTTONUP => wm_lbuttonup(hwnd, lp, st),
        WM_CAPTURECHANGED => {
            // 拖动中鼠标捕获被系统收回（如弹出菜单/切换窗口）：中止拖动并重绘，避免卡在拖动态
            if st.stepper_drag.take().is_some() {
                unsafe { InvalidateRect(hwnd, null(), 0); }
            }
            0
        }
        WM_SETCURSOR => wm_setcursor(hwnd, msg, wp, lp, st),
        WM_CTLCOLOREDIT => {
            let hdc = wp as HDC;
            unsafe {
                SetBkColor(hdc, C_INPUT_BG());
                SetTextColor(hdc, C_TEXT());
            }
            cached_brush(C_INPUT_BG()) as isize
        }
        WM_COMMAND => wm_command(hwnd, wp, lp, st),
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wp as u32;
            if st.recording.is_some() {
                handle_record_key(st, vk);
                return 0;
            }
            if handle_window_shortcut(st, vk) {
                return 0;
            }
            // 未命中的系统键（如 Alt+F4）交回系统处理，不再一律吞掉
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_SYSCHAR => {
            if st.recording.is_some() { 0 } else { unsafe { DefWindowProcW(hwnd, msg, wp, lp) } }
        }
        WM_DESTROY => wm_destroy(hwnd, st),
        WM_CLOSE => {
            close_or_hide(st);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
