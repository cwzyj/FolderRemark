use core::ffi::c_void;
use core::ptr::null;
use crate::config::cfg_dword_set;
use crate::consts::{BTN_DARK_MODE, BTN_ROW_AUTOSTART, BTN_ROW_PATH, ERROR_CANCELLED, WM_APP_MENU_DONE};
use crate::glass::apply_acrylic;
use crate::memtrim::acrylic_attach_allowed;
use crate::pinboard::WM_THEMECHANGE;
use crate::shell::{ctx_files_ready, ctx_notify_shell_refresh, ctx_pkg_installed, ctx_pref_clear, ctx_promote_main_menu, install_menu, menu_on_actual, modern_menu_supported, path_add_dir, path_remove_dir, reg_run_delete, reg_run_set, run_elevated_self, uninstall_menu};
use crate::state::State;
use crate::theme::{DARK_MODE, is_dark_mode, is_glass_mode, THEME_PERMILLE, THEME_PREV_DARK};
use crate::actions_kernel::{run_skin_switch, SkinSwitchSpec, SwitchPass};
use crate::win32::{DwmSetWindowAttribute, FindWindowExW, HWND, InvalidateRect, IsWindowVisible, PostMessageW, UpdateWindow, wide};

pub fn set_dark_mode(st: &mut State, on: bool, persist: bool, animate: bool) {
    let old = is_dark_mode();
    run_skin_switch(
        st,
        SkinSwitchSpec { switch_id: BTN_DARK_MODE, require_config: true },
        old,
        on,
        animate,
        |state: &mut State| state.dark_mode_toggle_center(),
        |_s: &mut State, pass: SwitchPass| {
            if pass.reveal {
                // 圆形扩散/重定向直接呈现目标主题整帧：禁用 220ms 中间色渐变，避免动画或连点期间整窗发灰闪动
                THEME_PREV_DARK.store(old, std::sync::atomic::Ordering::Relaxed);
                THEME_PERMILLE.store(1000, std::sync::atomic::Ordering::Relaxed);
            } else if animate && old != on {
                THEME_PREV_DARK.store(old, std::sync::atomic::Ordering::Relaxed);
                THEME_PERMILLE.store(0, std::sync::atomic::Ordering::Relaxed);
            } else if !animate {
                THEME_PERMILLE.store(1000, std::sync::atomic::Ordering::Relaxed);
            }
            DARK_MODE.store(on, std::sync::atomic::Ordering::Relaxed);
            if persist {
                cfg_dword_set("DarkMode", if on { 1 } else { 0 });
            }
        },
        |state: &mut State, pass: SwitchPass| {
            unsafe {
                let dark_attr: u32 = if on { 1 } else { 0 };
                if !state.hwnd.is_null() {
                    if !pass.retarget {
                        DwmSetWindowAttribute(state.hwnd, 20, &dark_attr as *const u32 as *const c_void, 4);
                        // 切主题同步更新 Acrylic tint 与深色属性；圆外由不透明旧帧快照遮住，不会提前变色。
                        // 动画中重定向时圆内帧仍是旧目标帧，DWM/Acrylic 延迟到动画收尾一次性对齐最终主题。
                        if is_glass_mode() && acrylic_attach_allowed(state) {
                            state.acrylic = apply_acrylic(state.hwnd);
                        }
                    }
                    InvalidateRect(state.hwnd, std::ptr::null(), 0);
                    UpdateWindow(state.hwnd);
                }
                if !state.edit.is_null() {
                    InvalidateRect(state.edit, std::ptr::null(), 1);
                    UpdateWindow(state.edit);
                }
                // 换肤动画期间两个搜索 EDIT 由 wm_paint 按圆裁剪并同拍刷新，不能在这里直接整块刷新成新色
                if !state.reveal.active() {
                    if !state.ov_search.is_null() {
                        InvalidateRect(state.ov_search, std::ptr::null(), 1);
                        UpdateWindow(state.ov_search);
                    }
                    if !state.settings_search.is_null() && IsWindowVisible(state.settings_search) != 0 {
                        InvalidateRect(state.settings_search, std::ptr::null(), 1);
                        UpdateWindow(state.settings_search);
                    }
                }
                // 同步刷新同进程内打开的编辑小窗与悬浮卡片窗口
                for cls_name in ["FolderRemarkEditorWnd", "FolderRemarkHoverCard", "FolderRemarkPinWnd", "FolderRemarkQuickPickWnd"] {
                    let wc = wide(cls_name);
                    let mut h = FindWindowExW(std::ptr::null_mut(), std::ptr::null_mut(), wc.as_ptr(), std::ptr::null());
                    while !h.is_null() {
                        DwmSetWindowAttribute(h, 20, &dark_attr as *const u32 as *const c_void, 4);
                        PostMessageW(h, WM_THEMECHANGE, 0, 0);
                        InvalidateRect(h, std::ptr::null(), 0);
                        UpdateWindow(h);
                        h = FindWindowExW(std::ptr::null_mut(), h, wc.as_ptr(), std::ptr::null());
                    }
                }
            }
        },
    );
}
/// 开启/关闭右键菜单：Win11 且有伴生组件时走应用扩展（提权一次），否则回退传统注册表菜单
pub fn start_menu_change(st: &mut State, install: bool) {
    if st.menu_busy {
        return;
    }
    let modern = modern_menu_supported() && ctx_files_ready(&st.exe_dir);
    if install && !modern {
        let missed = modern_menu_supported();
        match install_menu(&st.exe) {
            Ok(()) => {
                st.menu_on = menu_on_actual(&st.exe_dir);
                st.status = if missed {
                    "已开启（传统模式）：缺少应用扩展组件，Windows 11 主菜单不显示，位于「显示更多选项」".to_string()
                } else {
                    "已开启：右键文件夹或空白处 → 「备注」".to_string()
                };
                st.status_ok = true;
            }
            Err(e) => {
                st.status = e;
                st.status_ok = false;
            }
        }
        unsafe { InvalidateRect(st.hwnd, null(), 1); }
        return;
    }
    if !install && !ctx_pkg_installed() {
        let res = uninstall_menu();
        st.menu_on = menu_on_actual(&st.exe_dir);
        match res {
            Ok(()) => {
                st.status = "已关闭文件夹右键菜单".to_string();
                st.status_ok = true;
            }
            Err(e) => {
                st.status = e;
                st.status_ok = false;
            }
        }
        unsafe { InvalidateRect(st.hwnd, null(), 1); }
        return;
    }
    st.menu_busy = true;
    st.status = if install {
        "正在请求管理员权限注册右键菜单扩展…（请在弹出的窗口中点「是」）".to_string()
    } else {
        "正在请求管理员权限移除右键菜单扩展…（请在弹出的窗口中点「是」）".to_string()
    };
    st.status_ok = true;
    let hwnd_raw = st.hwnd as usize;
    let exe = st.exe.clone();
    std::thread::spawn(move || {
        let arg = if install { "--ctx-install" } else { "--ctx-uninstall" };
        let (ok, code) = run_elevated_self(&exe, arg);
        let wp: usize = (if ok { 1 } else { 0 }) | (if install { 2 } else { 0 });
        unsafe { PostMessageW(hwnd_raw as HWND, WM_APP_MENU_DONE, wp, code as isize); }
    });
    unsafe { InvalidateRect(st.hwnd, null(), 1); }
}

pub fn on_menu_done(st: &mut State, wp: usize, lp: isize) {
    let ok = (wp & 1) != 0;
    let install = (wp & 2) != 0;
    st.menu_busy = false;
    if ok {
        // 现代扩展接管后清掉传统注册表项，避免「显示更多选项」里出现重复「备注」
        let _ = uninstall_menu();
        st.menu_on = menu_on_actual(&st.exe_dir);
        if install {
            let promoted = if st.menu_on { ctx_promote_main_menu() } else { false };
            if st.menu_on {
                st.status = if promoted {
                    "已开启：右键主菜单已出现「备注」；若未立即出现，请重启资源管理器或重新登录".to_string()
                } else {
                    "已开启：右键「备注」已注册（位于「应用扩展」子菜单，可在 设置 → 个性化 → 上下文菜单 中设为显示在主菜单）".to_string()
                };
                st.status_ok = true;
            } else {
                st.status = "已请求注册，但尚未检测到应用扩展生效，请重启资源管理器或重新登录后重试".to_string();
                st.status_ok = false;
            }
        } else {
            ctx_pref_clear();
            st.menu_on = false;
            st.status = "已关闭文件夹右键菜单".to_string();
            st.status_ok = true;
        }
        ctx_notify_shell_refresh();
    } else {
        st.menu_on = menu_on_actual(&st.exe_dir);
        let code = lp as i32;
        if code == ERROR_CANCELLED || code == 5 {
            st.status = "已取消：未获得管理员权限，右键菜单保持原状".to_string();
        } else if install {
            st.status = format!("注册右键菜单扩展失败（错误 {}），可稍后重试", code);
        } else {
            st.status = format!("移除右键菜单扩展失败（错误 {}）", code);
        }
        st.status_ok = false;
    }
    unsafe { InvalidateRect(st.hwnd, null(), 1); }
}

pub fn toggle_menu(st: &mut State) {
    if st.menu_busy {
        return;
    }
    start_menu_change(st, !st.menu_on);
}

pub fn toggle_path(st: &mut State) {
    let old_on = st.path_on;
    if st.path_on {
        match path_remove_dir(&st.exe_dir) {
            Ok(()) => {
                st.path_on = false;
                st.status = "已从用户 PATH 中移除".to_string();
                st.status_ok = true;
            }
            Err(e) => {
                st.status = e;
                st.status_ok = false;
            }
        }
    } else {
        match path_add_dir(&st.exe_dir) {
            Ok(()) => {
                st.path_on = true;
                st.status = "已加入用户 PATH（新开的终端里生效）".to_string();
                st.status_ok = true;
            }
            Err(e) => {
                st.status = e;
                st.status_ok = false;
            }
        }
    }
    if st.path_on != old_on {
        st.start_switch_anim(BTN_ROW_PATH, old_on);
    }
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

pub fn toggle_autostart(st: &mut State) {
    let old_on = st.autostart_on;
    if st.autostart_on {
        if reg_run_delete("FolderRemark") {
            st.autostart_on = false;
            st.status = "已关闭 FolderRemark 开机自启".to_string();
            st.status_ok = true;
        } else {
            st.status = "关闭开机自启失败：无法写入注册表 Run 项".to_string();
            st.status_ok = false;
        }
    } else {
        let cmd = format!("\"{}\" --startup", st.exe);
        if reg_run_set("FolderRemark", &cmd) {
            st.autostart_on = true;
            st.status = "已开启 FolderRemark 开机自启（下次登录生效）".to_string();
            st.status_ok = true;
        } else {
            st.status = "开启开机自启失败：无法写入注册表 Run 项".to_string();
            st.status_ok = false;
        }
    }
    st.start_switch_anim(BTN_ROW_AUTOSTART, old_on);
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

