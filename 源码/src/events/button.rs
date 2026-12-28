use core::ptr::null;
use crate::actions_kernel::{adjust_glass_opacity, adjust_hover_delay, close_or_hide, import_plugin_folder, import_plugin_menu, remove_plugin_at, reset_shortcuts, set_dark_mode, switch_page, toggle_autostart, toggle_close_after_save, toggle_explorer_row, toggle_glass, toggle_menu, toggle_path, toggle_plugin, toggle_record, undo_remove_plugin};
use crate::consts::{BTN_CHECK_UPDATE, BTN_CHROME_CLOSE, BTN_CHROME_MIN, BTN_COPY_MCP, BTN_DARK_MODE, BTN_GLASS_OPACITY_MINUS, BTN_GLASS_OPACITY_PLUS, BTN_GLASS_OPACITY_VAL, BTN_HOVER_MINUS, BTN_HOVER_PLUS, BTN_NAV_BASE, BTN_PATH_COPY, BTN_PATH_USAGE, BTN_PLUGIN_BASE, BTN_PLUGIN_DETAIL_BASE, BTN_PLUGIN_DIR, BTN_PLUGIN_FILE, BTN_PLUGIN_REMOVE_BASE, BTN_PLUGIN_UNDO, BTN_ROW_AUTOSTART, BTN_ROW_CLOSESAVE, BTN_ROW_EXPLORER, BTN_ROW_GLASS, BTN_ROW_HOVERDELAY, BTN_ROW_MENU, BTN_ROW_PATH, BTN_ROW_SC_ACTIVE, BTN_ROW_SC_CANCEL, BTN_ROW_SC_DELETE, BTN_ROW_SC_QUICK, BTN_ROW_SC_SAVE, BTN_SC_RESET, PAGE_BTN_EXTRA_BASE, PAGES, SW_MINIMIZE, WM_APP_THEME};
use crate::shortcuts::ScSlot;
use crate::state::State;
use crate::theme::is_dark_mode;
use crate::ui_types::{info_row_id, page_from_code, row_desc};
use crate::update::start_update_check;
use crate::win32::{copy_text_clipboard, FindWindowExW, InvalidateRect, PostMessageW, ShowWindow, wide};
use super::appearance::handle_appearance_button;
use super::editor::handle_editor_button;
use super::overview::handle_overview_button;

pub fn on_button(st: &mut State, id: u32) {
    if id == BTN_DARK_MODE {
        let next = !is_dark_mode();
        set_dark_mode(st, next, true, true);
        // 定向发给所有其它 FolderRemark 主窗/编辑小窗顶层窗口（含其它进程），不走系统广播队列
        unsafe {
            for cls_name in ["FolderRemarkMainWnd", "FolderRemarkEditorWnd"] {
                let wc = wide(cls_name);
                let mut h = FindWindowExW(std::ptr::null_mut(), std::ptr::null_mut(), wc.as_ptr(), std::ptr::null());
                while !h.is_null() {
                    if h != st.hwnd { PostMessageW(h, WM_APP_THEME, if next { 1 } else { 0 }, 0x4644_524B); }
                    h = FindWindowExW(std::ptr::null_mut(), h, wc.as_ptr(), std::ptr::null());
                }
            }
        }
        return;
    }
    // 录制中点到别的控件：先取消录制，再执行本次点击
    if st.recording.is_some() {
        let same = matches!(
            (id, st.recording),
            (BTN_ROW_SC_SAVE, Some(ScSlot::Save))
                | (BTN_ROW_SC_CANCEL, Some(ScSlot::Cancel))
                | (BTN_ROW_SC_DELETE, Some(ScSlot::Delete))
                | (BTN_ROW_SC_QUICK, Some(ScSlot::Quick))
                | (BTN_ROW_SC_ACTIVE, Some(ScSlot::ActiveNote))
        );
        if !same {
            st.recording = None;
            st.rec_state = 0;
            st.rec_preview = None;
            st.rec_msg.clear();
            st.rec_flash_until = 0;
            st.status = "已取消录制".to_string();
            st.status_ok = true;
        }
    }
    if handle_editor_button(st, id) { return; }
    if handle_overview_button(st, id) { return; }
    if handle_appearance_button(st, id) { return; }
    match id {
        BTN_CHROME_MIN => unsafe { ShowWindow(st.hwnd, SW_MINIMIZE); },
        BTN_CHROME_CLOSE => close_or_hide(st),
        id if info_row_id(id).is_some() => {
            // 点击 ⓘ：把补充说明显示到底部状态区（键盘/触屏也可读取，不误触整行开关）
            if let Some(row_id) = info_row_id(id) {
                let desc = row_desc(st, row_id);
                if !desc.is_empty() {
                    st.status = desc.to_string();
                    st.status_ok = true;
                }
            }
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_ROW_SC_SAVE => toggle_record(st, ScSlot::Save),
        BTN_ROW_SC_CANCEL => toggle_record(st, ScSlot::Cancel),
        BTN_ROW_SC_DELETE => toggle_record(st, ScSlot::Delete),
        BTN_SC_RESET => reset_shortcuts(st),
        BTN_ROW_EXPLORER => toggle_explorer_row(st),
        BTN_ROW_HOVERDELAY => {}
        BTN_HOVER_MINUS => adjust_hover_delay(st, false),
        BTN_HOVER_PLUS => adjust_hover_delay(st, true),
        BTN_ROW_MENU => toggle_menu(st),
        BTN_ROW_PATH => toggle_path(st),
        BTN_ROW_AUTOSTART => toggle_autostart(st),
        BTN_ROW_CLOSESAVE => toggle_close_after_save(st),
        BTN_ROW_GLASS => toggle_glass(st),
        BTN_GLASS_OPACITY_MINUS => adjust_glass_opacity(st, false),
        BTN_GLASS_OPACITY_PLUS => adjust_glass_opacity(st, true),
        BTN_GLASS_OPACITY_VAL => {}
        BTN_CHECK_UPDATE => start_update_check(st),
        BTN_PATH_USAGE => {
            st.path_drawer_open = !st.path_drawer_open;
            st.ensure_timer();
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_PATH_COPY => {
            if copy_text_clipboard(st.hwnd, "FolderRemark --set \"文件夹路径\" \"备注内容\"") {
                st.path_copied_until = st.now_ms() + 1500;
                st.status = "示例命令已复制，粘贴到终端替换路径与备注即可使用".to_string();
                st.status_ok = true;
            } else {
                st.status = "复制失败：无法访问剪贴板".to_string();
                st.status_ok = false;
            }
            st.ensure_timer();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_PLUGIN_FILE => import_plugin_menu(st),
        BTN_PLUGIN_DIR => import_plugin_folder(st),
        BTN_PLUGIN_UNDO => undo_remove_plugin(st),
        id if id >= BTN_NAV_BASE && id < BTN_NAV_BASE + PAGES.len() as u32 => {
            if let Some(p) = page_from_code(id - BTN_NAV_BASE) {
                switch_page(st, p);
            }
        }
        BTN_COPY_MCP => {
            if copy_text_clipboard(st.hwnd, &st.mcp_config) {
                st.mcp_copied_until = st.now_ms() + 1800;
                st.status = "MCP 配置已复制，粘贴到 AI 客户端的 MCP 设置里即可接入".to_string();
                st.status_ok = true;
                st.ensure_timer();
            } else {
                st.status = "复制失败：无法访问剪贴板".to_string();
                st.status_ok = false;
            }
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        id if (BTN_PLUGIN_DETAIL_BASE..BTN_PLUGIN_DETAIL_BASE + 100).contains(&id) => {
            let idx = (id - BTN_PLUGIN_DETAIL_BASE) as usize;
            if st.plugin_detail_idx == Some(idx) {
                st.plugin_detail_idx = None;
                st.plugin_detail_prog = 0.0;
            } else {
                st.plugin_detail_idx = Some(idx);
                st.plugin_detail_prog = 0.0;
            }
            st.ensure_timer();
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        id if (PAGE_BTN_EXTRA_BASE..PAGE_BTN_EXTRA_BASE + 100).contains(&id) => {
            let idx = (id - PAGE_BTN_EXTRA_BASE) as usize;
            if let Some(p) = st.plugins.get(idx) {
                if copy_text_clipboard(st.hwnd, &p.path) {
                    st.status = format!("已复制插件路径：{}", p.path);
                    st.status_ok = true;
                    unsafe { InvalidateRect(st.hwnd, null(), 0); }
                }
            }
        }
        id if (BTN_PLUGIN_REMOVE_BASE..BTN_PLUGIN_REMOVE_BASE + 100).contains(&id) => remove_plugin_at(st, (id - BTN_PLUGIN_REMOVE_BASE) as usize),
        id if (BTN_PLUGIN_BASE..BTN_NAV_BASE).contains(&id) => toggle_plugin(st, (id - BTN_PLUGIN_BASE) as usize),

        BTN_ROW_SC_QUICK => toggle_record(st, ScSlot::Quick),
        BTN_ROW_SC_ACTIVE => toggle_record(st, ScSlot::ActiveNote),
        _ => {}
    }
}
