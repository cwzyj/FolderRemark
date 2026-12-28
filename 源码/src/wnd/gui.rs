use super::gui_after::run_gui_after_create;
use core::ffi::c_void;
use core::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use crate::{uiscale, actions_kernel::tray_add, config::{cfg_dword_get, close_after_save_on, hover_delay_ms, note_card_on}, consts::{EC_LEFTMARGIN, EC_RIGHTMARGIN, ED_MIN_H, ED_MIN_W, EDIT_RAW_LIMIT_CHARS, EM_SETLIMITTEXT, EM_SETMARGINS, ERROR_ALREADY_EXISTS, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, GLASS_OPACITY_DEFAULT, GLASS_OPACITY_MAX, GLASS_OPACITY_MIN, GWLP_USERDATA, GWLP_WNDPROC, IDC_ARROW, IDC_HAND, NAV_GAP, NAV_H, NAV_TOP, REG_VALUE_GLASS_OPACITY, WIN_EDITOR_H, WIN_EDITOR_W, WIN_FIT_MARGIN, WIN_H, WIN_MIN_H, WIN_MIN_W, WIN_W, WM_APP_SHOW, WM_SETFONT, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_APPWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_THICKFRAME, WS_VISIBLE}, editor::{edit_proc, editor_refresh_aux}, glass::GlassCache, i18n::init_language, ini::{get_folder_note, sanitize_note}, mcp::mcp_config_json, noteindex::{MAIN_HWND, note_apply_recover_pending}, plugins::{Plugin, plugin_list, plugin_migrate_legacy, remove_legacy_hint_plugin}, shell::{ctx_files_ready, ctx_pkg_installed, ctx_pref_ensure_main, get_user_path, menu_installed, modern_menu_supported, path_has_dir, reg_run_get, sync_explorer_infotip, uninstall_menu}, shortcuts::{load_shortcut, ScSlot}, state::{SlideInd, State}, theme::{C_INPUT_BG, DARK_MODE, GLASS_MODE, glass_opacity, is_dark_mode, set_glass_opacity, system_dark_mode, THEME_PERMILLE, THEME_PREV_DARK}, ui_types::{Mode, Page, page_index}, util::folder_title_name, win32::{app_icon, CloseHandle, CreateMutexW, CreateSolidBrush, CreateWindowExW, DwmSetWindowAttribute, ExitProcess, FindWindowW, GdiplusStartup, GdiplusStartupInput, GetLastError, GetModuleHandleW, HANDLE, LoadCursorW, MoveWindow, PostMessageW, RECT, RegisterClassExW, RegisterWindowMessageW, SendMessageW, SetProcessDPIAware, SetProcessDpiAwarenessContext, SetWindowLongPtrW, SetWindowTheme, wide, WNDCLASSEXW}, wnd::{apply_borderless_dwm, wnd_proc}};

/// 按当前屏幕工作区与统一缩放倍率计算初始窗口逻辑尺寸：
/// 默认 900×600，工作区放不下时等比收缩（不低于最小逻辑尺寸的 75%）
pub fn initial_window_size(scale: f32) -> (f32, f32) {
    let (_, _, ww, wh) = unsafe { uiscale::primary_work_area() };
    uiscale::fit_logical_to_work(WIN_W, WIN_H, scale, ww, wh, WIN_FIT_MARGIN, WIN_MIN_W, WIN_MIN_H)
}

// 内嵌应用图标（icon.rc 中资源 ID = 1，由 build.cmd 通过 rc.exe 嵌入）

pub fn run_gui(mode: Mode, folder: String, exe: String, exe_dir: String, start_hidden: bool) {
    unsafe {
        // PerMonitorV2：窗口按显示器物理像素 1:1 渲染，避免系统 DPI 为 96 而显示器 192 时被 DWM 位图放大 2 倍发糊
        SetProcessDpiAwarenessContext(-4);
        SetProcessDPIAware();
        let mut gp_token: usize = 0;
        let gp_in = GdiplusStartupInput { version: 1, debug_event_callback: null(), suppress_background_thread: 0, suppress_external_codecs: 0 };
        GdiplusStartup(&mut gp_token, &gp_in, null_mut());
        if std::env::var_os("FR_UI_AUDIT_DIR").is_none() {
            let _ = note_apply_recover_pending();
        }
        let init_dark = cfg_dword_get("DarkMode").map(|v| v != 0).unwrap_or_else(system_dark_mode);
        DARK_MODE.store(init_dark, std::sync::atomic::Ordering::Relaxed);
        let init_glass = cfg_dword_get("GlassMode").map(|v| v != 0).unwrap_or(false);
        GLASS_MODE.store(init_glass, std::sync::atomic::Ordering::Relaxed);
        let init_opacity = cfg_dword_get(REG_VALUE_GLASS_OPACITY)
            .map(|v| v.clamp(GLASS_OPACITY_MIN, GLASS_OPACITY_MAX))
            .unwrap_or(GLASS_OPACITY_DEFAULT);
        set_glass_opacity(init_opacity);
        THEME_PREV_DARK.store(init_dark, std::sync::atomic::Ordering::Relaxed);
        THEME_PERMILLE.store(1000, std::sync::atomic::Ordering::Relaxed);
        init_language();
        // 统一缩放：DPI 倍率 × 逻辑工作区密度（详见 uiscale.rs），全程序主窗/编辑窗/悬停卡/浮窗共用
        let scale = uiscale::initial_scale();

        // 主界面单实例：已有托盘实例时，普通启动唤出已有主界面，--startup 重复触发直接退出
        let ui_audit_dir = std::env::var("FR_UI_AUDIT_DIR").ok();
        let bench_out = std::env::var("FR_REAL_BENCH_OUT").ok();
        let mut mutex: HANDLE = null_mut();
        if mode == Mode::Config && ui_audit_dir.is_none() && bench_out.is_none() {
            let mname = wide("Local\\FolderRemarkMainInstance");
            mutex = CreateMutexW(null_mut(), 0, mname.as_ptr());
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let cls = wide("FolderRemarkMainWnd");
                let existing = FindWindowW(cls.as_ptr(), null());
                if !existing.is_null() && !start_hidden {
                    PostMessageW(existing, WM_APP_SHOW, 0, 0);
                }
                if !mutex.is_null() {
                    CloseHandle(mutex);
                }
                return;
            }
        }

        let inst = GetModuleHandleW(null_mut());
        let arrow = LoadCursorW(null_mut(), IDC_ARROW as *const u16);
        let hand = LoadCursorW(null_mut(), IDC_HAND as *const u16);
        let icon = app_icon(false);
        let icon_sm = app_icon(true);

        let class_str = if mode == Mode::Editor { "FolderRemarkEditorWnd" } else { "FolderRemarkMainWnd" };
        let class_name = wide(class_str);
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0x00020000 /*CS_DROPSHADOW*/,
            wnd_proc: wnd_proc as *const () as usize,
            cls_extra: 0, wnd_extra: 0, inst, icon, cursor: arrow,
            background: null_mut(), menu_name: null(), class_name: class_name.as_ptr(), icon_sm,
        };
        RegisterClassExW(&wc);

        let (work_l, work_t, work_w, work_h) = uiscale::primary_work_area();
        let (logical_w, logical_h) = match mode {
            Mode::Editor => {
                let lw = cfg_dword_get("EdWinW").map(|v| (v as f32).clamp(ED_MIN_W, 1200.0)).unwrap_or(WIN_EDITOR_W);
                let lh = cfg_dword_get("EdWinH").map(|v| (v as f32).clamp(ED_MIN_H, 1400.0)).unwrap_or(WIN_EDITOR_H);
                uiscale::fit_logical_to_work(lw, lh, scale, work_w, work_h, 24.0, ED_MIN_W, ED_MIN_H)
            }
            Mode::Config => {
                let (bw, bh) = initial_window_size(scale);
                let lw = cfg_dword_get("MainWinW").map(|v| (v as f32).clamp(WIN_MIN_W, 2200.0)).unwrap_or(bw);
                let lh = cfg_dword_get("MainWinH").map(|v| (v as f32).clamp(WIN_MIN_H, 1600.0)).unwrap_or(bh);
                uiscale::fit_logical_to_work(lw, lh, scale, work_w, work_h, WIN_FIT_MARGIN, WIN_MIN_W, WIN_MIN_H)
            }
        };
        let cw = (logical_w * scale).round() as i32;
        let ch = (logical_h * scale).round() as i32;
        // 主窗必须带完整的原生 WS_OVERLAPPEDWINDOW 样式位（标题栏/边框仍由 WM_NCCALCSIZE 隐藏）：
        // 纯 WS_POPUP 窗口点任务栏最小化/恢复时没有系统缩放淡入动画，补上 CAPTION/SYSMENU/MAXIMIZEBOX 后恢复原生任务栏动画；编辑小窗保持弹出样式。
        let style = if mode == Mode::Config {
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_CLIPCHILDREN | WS_THICKFRAME
        } else {
            WS_POPUP | WS_MINIMIZEBOX | WS_CLIPCHILDREN | WS_THICKFRAME
        };
        let exstyle = WS_EX_APPWINDOW;
        let win_w = cw;
        let win_h = ch;
        // 在当前显示器工作区内居中，避免多屏或任务栏导致窗口跑出可视区域
        let sx = work_l + work_w;
        let sy = work_t + work_h;
        let x = work_l + (work_w - win_w) / 2;
        let y = work_t + (work_h - win_h) / 2;
        let _ = (sx, sy);
        let ui_fonts = crate::state::create_ui_fonts(scale);

        // 只有主界面需要设置项与插件列表；右键小窗只加载快捷键
        let mut plugins0: Vec<Plugin> = Vec::new();
        let mut menu_on0 = false;
        if mode == Mode::Config {
            // 现代菜单是否安装：整段初始化只查一次（未安装时全表枚举较慢，原逻辑重复查了 3 次）
            let modern_ready = modern_menu_supported() && ctx_files_ready(&exe_dir);
            let ctx_inst = if modern_ready { ctx_pkg_installed() } else { false };
            // Win11 且应用扩展组件齐全时，清掉旧版留下的传统注册表项，避免与新菜单重复/状态混淆
            if modern_ready && !ctx_inst && menu_installed() {
                let _ = uninstall_menu();
            }
            if modern_ready && ctx_inst {
                ctx_pref_ensure_main();
            }
            plugin_migrate_legacy(&exe_dir);
            remove_legacy_hint_plugin();
            plugins0 = plugin_list();
            let _ = sync_explorer_infotip();
            menu_on0 = if modern_ready { ctx_inst } else { menu_installed() };
        }
        let taskbar_msg = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let mcp_config = mcp_config_json(&exe);
        let mut st = Box::new(State {
            mode,
            page: if mode == Mode::Config { Page::Overview } else { Page::General },
            close_after_save: close_after_save_on(),
            recording: None,
            hover_delay: hover_delay_ms(),
            glass_opacity: glass_opacity(),
            sc_save: load_shortcut(ScSlot::Save),
            sc_cancel: load_shortcut(ScSlot::Cancel),
            sc_delete: load_shortcut(ScSlot::Delete),
            sc_quick: load_shortcut(ScSlot::Quick),
            sc_active: load_shortcut(ScSlot::ActiveNote),
            tray_added: false,
            tray_icon: icon_sm,
            wm_taskbar_created: taskbar_msg,
            mutex,
            glass: GlassCache::new(),
            reveal: crate::glass::GlassReveal::new(),
            cursor_inside: false,
            acrylic: false,
            render_suspended: false,
            in_size_move: false,
            hi_res_timer: false,
            hwnd: null_mut(), edit: null_mut(), edit_old_proc: 0, inst,
            folder: folder.clone(), exe, exe_dir,
            scale, cw, ch,
            font_page: ui_fonts[0],
            font_ui: ui_fonts[1],
            font_small: ui_fonts[2],
            font_btn: ui_fonts[3],
            font_mono: ui_fonts[4],
            font_mono_b: ui_fonts[5],
            font_tiny: ui_fonts[6],
            font_h1: ui_fonts[7],
            font_label: ui_fonts[8],
            font_btn_sm: ui_fonts[9],
            page_scroll: 0, page_scroll_max: 0,
            mcp_config,
            edit_bg: CreateSolidBrush(C_INPUT_BG()),
            hand_cursor: hand, arrow_cursor: arrow,
            buttons: Vec::new(), hover: None, pressed: None, stepper_drag: None, tracking: false,
            mouse_x: -1, mouse_y: -1,
            explorer_on: note_card_on(),
            menu_on: menu_on0, menu_busy: false,
            update_busy: false, update_latest: String::new(),
            path_on: false,
            autostart_on: reg_run_get("FolderRemark").is_some(),
            plugins: plugins0, plugins_shown: 0, plugin_top: 0, mcp_top: 0,
            editor_card: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            editor_edit: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            note_exists: false,
            status: String::new(), status_ok: true,
            edit_focused: false, note_len: 0,
            t0: std::time::Instant::now(), last_tick_ms: 0, timer_on: false,
            sw_phys: std::collections::HashMap::new(),
            path_drawer_open: false, path_drawer_prog: 0.0, path_copied_until: 0,
            delay_dim: if note_card_on() { 1.0 } else { 0.0 },
            nav_bar_pos: 0.0, nav_bar_from: 0.0, nav_bar_t: 1.0, ap_ind: SlideInd::new(), page_anim_t: 1.0,
            plugin_scroll: 0, plugin_list_top: 0, plugin_list_bottom: 0, plugin_max_scroll: 0,
            plugin_detail_idx: None, plugin_detail_prog: 0.0,
            plugin_undo: None,
            rec_state: 0, rec_flash_until: 0, rec_flash_slot: None,
            rec_bad_key: None, rec_preview: None, rec_msg: String::new(),
            sc_reset_until: 0, mcp_copied_until: 0,
            del_armed_until: 0, undo_until: 0, undo_text: String::new(),
            save_anim_until: 0, close_pending_at: 0,
            ov_search: null_mut(), ov_search_focused: false, ov_scroll: 0, ov_sel_path: String::new(),
            ov_tab_undo: false, ov_filter_tag: String::new(), ov_stale_only: false, ov_backlinks_mode: None,
            ov_health_only: false, ov_history_mode: None,
            ov_undo_sel_idx: None, ov_copy_until: 0,
            ap_tab: 0, ap_scroll: 0, ap_sel_key: String::new(),
            ai_prompt_copied_until: 0, click_x: -1, click_y: -1,
            ed_hist_chips: Vec::new(), ed_links_parsed: Vec::new(),
            settings_search: null_mut(), settings_search_open: false, settings_search_sel: 0, settings_search_highlight: None,
            ov_import_preview: None, ov_import_scroll: 0,
        });

        st.path_on = path_has_dir(&get_user_path().0, &st.exe_dir);
        st.nav_bar_pos = (st.px(NAV_TOP) + (page_index(st.page) as i32) * (st.px(NAV_H) + st.px(NAV_GAP)) + st.px(NAV_H) / 2) as f32;
        st.layout();

        let title_s = if mode == Mode::Editor { format!("{} — 编辑备注", folder_title_name(&folder)) } else { "文件夹备注".to_string() };
        let wt = wide(&title_s);

        let hwnd = CreateWindowExW(exstyle, class_name.as_ptr(), wt.as_ptr(), style, x, y, win_w, win_h, null_mut(), null_mut(), inst, null_mut());

        st.hwnd = hwnd;
        if !hwnd.is_null() { MAIN_HWND.store(hwnd as usize, Ordering::Relaxed); }
        if !hwnd.is_null() { let da: u32 = if is_dark_mode() { 1 } else { 0 }; DwmSetWindowAttribute(hwnd, 20, &da as *const u32 as *const c_void, 4); }
        // State 指针挂到窗口的 GWLP_USERDATA（替代全局 STATE_PTR）
        let st_ptr: *mut State = &mut *st as *mut State;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, st_ptr as isize);
        // 显式设置大小图标，保证任务栏 / Alt+Tab 使用应用图标
        SendMessageW(hwnd, 0x0080 /*WM_SETICON*/, 1 /*ICON_BIG*/, icon as isize);
        SendMessageW(hwnd, 0x0080 /*WM_SETICON*/, 0 /*ICON_SMALL*/, icon_sm as isize);

        // Win11 圆角（Win10 自动忽略）
        apply_borderless_dwm(hwnd);
        // Acrylic 延迟到窗口真正可见后的 WM_PAINT 按统一可见性守卫挂载，隐藏自启不创建 DWM 表面。
        st.acrylic = false;

        // 编辑器：放多行文本框（无边框，嵌在输入卡片内）
        if mode == Mode::Editor {
            let note_text = get_folder_note(&folder);
            st.note_exists = !note_text.trim().is_empty();
            st.note_len = sanitize_note(&note_text).chars().count();
            let er = st.editor_edit;
            let etext = wide(&note_text);
            let edit = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                etext.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | ES_NOHIDESEL,
                er.left, er.top, er.right - er.left, er.bottom - er.top, hwnd, 1usize as HANDLE, inst, null_mut(),
            );
            st.edit = edit;
            if !edit.is_null() {
                // 关闭 UxTheme 自绘主题底（否则深色模式 WM_PAINT 仍画白底，WM_CTLCOLOREDIT 的深色刷子被盖掉）
                SetWindowTheme(edit, wide("Plain").as_ptr(), null());
            }
            SetWindowLongPtrW(edit, GWLP_USERDATA, st_ptr as isize);
            SendMessageW(edit, WM_SETFONT, st.font_ui as usize, 1);
            SendMessageW(edit, EM_SETLIMITTEXT, EDIT_RAW_LIMIT_CHARS, 0);
            let lm = st.px(2.0);
            SendMessageW(edit, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, ((lm << 16) | lm) as isize);
            st.edit_old_proc = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as usize as isize);
            // 删除备注按钮可见性依赖 note_exists，重建一次布局
            editor_refresh_aux(&mut st);
            st.layout();
            let er2 = st.editor_edit;
            MoveWindow(edit, er2.left, er2.top, er2.right - er2.left, er2.bottom - er2.top, 1);
        }

        // 总览搜索框（ID=2）与设置搜索框（ID=3）统一由 config_edits 创建（初始隐藏）
        if mode == Mode::Config {
            super::config_edits::create_config_edits(hwnd, inst, &mut st, st_ptr);
        }


        if let Some(out) = bench_out { crate::bench::run_real_bench(&mut st, &out); crate::bench::exit_cli_now(0); }
        if let Some(dir) = ui_audit_dir { crate::uiaudit::run_ui_audit(&mut st, &dir); ExitProcess(0); }
        // 主界面：添加托盘图标（自启隐藏时也常驻托盘）
        if mode == Mode::Config {
            tray_add(&mut st);
        }

        let raw = Box::into_raw(st);

        run_gui_after_create(hwnd, raw, mode, start_hidden, gp_token);
    }
}
