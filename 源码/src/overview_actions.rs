//! 备注总览的动作层：导出菜单、导出执行、打开编辑器小窗。
//! 按钮布局与绘制在 `redesign::pages::overview*`，这里只处理用户动作。

use core::ptr::null;
use crate::backup::export_notes_file;
use crate::consts::{TPM_RETURNCMD, WM_NULL};
use crate::state::State;
use crate::win32::{AppendMenuW, ClientToScreen, CreatePopupMenu, current_exe, DestroyMenu, POINT, PostMessageW, SetForegroundWindow, TrackPopupMenu, wide};

pub const BTN_OV_EXPORT_MENU: u32 = 919;

pub fn overview_export_menu(st: &mut State) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() { return; }
        let f1 = wide("导出为 JSON（完整备份，推荐）");
        let f2 = wide("导出为 CSV（Excel 可直接打开）");
        let f3 = wide("导出为 Markdown（便于阅读和粘贴）");
        AppendMenuW(menu, 0, 9901, f1.as_ptr());
        AppendMenuW(menu, 0, 9902, f2.as_ptr());
        AppendMenuW(menu, 0, 9903, f3.as_ptr());
        let mut pt = st.buttons.iter().find(|b| b.id == BTN_OV_EXPORT_MENU).map(|b| POINT { x: b.x, y: b.y + b.h + 4 }).unwrap_or(POINT { x: 100, y: 100 });
        ClientToScreen(st.hwnd, &mut pt);
        SetForegroundWindow(st.hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD, pt.x, pt.y, 0, st.hwnd, null());
        DestroyMenu(menu);
        PostMessageW(st.hwnd, WM_NULL, 0, 0);
        let kind = match cmd {
            9901 => 0,
            9902 => 1,
            9903 => 2,
            _ => return,
        };
        run_export_notes(st, kind);
    }
}

pub fn run_export_notes(st: &mut State, kind: u8) {
    match export_notes_file(st.hwnd, kind) {
        Ok(n) if n > 0 => {
            st.status = format!("已导出 {} 条备注（仅备份路径与备注，不移动任何文件）", n);
            st.status_ok = true;
        }
        Ok(_) => {
            st.status = "已取消导出".to_string();
            st.status_ok = true;
        }
        Err(e) => {
            st.status = e;
            st.status_ok = false;
        }
    }
}

pub fn overview_open_editor(path: &str) {
    let exe = current_exe();
    let _ = std::process::Command::new(exe).arg(path).spawn();
}