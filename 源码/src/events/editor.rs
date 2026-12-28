use core::ptr::null;
use crate::actions_kernel::request_destroy;
use crate::consts::{BTN_CANCEL, BTN_COPY_ED_PATH, BTN_DELETE, BTN_DONE, BTN_ED_HIST_BASE, BTN_ED_LINK_ADD, BTN_ED_LINK_OPEN_BASE, BTN_ED_ROLLBACK, BTN_ED_UNDO, BTN_SAVE, WM_SETTEXT};
use crate::editor::{do_delete, do_save, editor_fill_edit_text, editor_insert_link, editor_refresh_aux, undo_delete};
use crate::ini::{dir_is_valid, sanitize_note};
use crate::noteindex::{note_expand_env, note_undo_dir_last};
use crate::quickpick::open_folder_in_explorer;
use crate::shell::pick_folder_dialog;
use crate::state::State;
use crate::win32::{copy_text_clipboard, InvalidateRect, SendMessageW, wide};

pub fn handle_editor_button(st: &mut State, id: u32) -> bool {
    match id {
        BTN_SAVE => do_save(st),
        BTN_CANCEL | BTN_DONE => request_destroy(st.hwnd),
        BTN_DELETE => do_delete(st),
        BTN_ED_UNDO => undo_delete(st),
        BTN_COPY_ED_PATH => {
            if copy_text_clipboard(st.hwnd, &st.folder) {
                st.path_copied_until = st.now_ms() + 1500;
                st.status = "完整路径已复制".to_string();
                st.status_ok = true;
                st.ensure_timer();
            } else {
                st.status = "复制失败：无法访问剪贴板".to_string();
                st.status_ok = false;
            }
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        // ---------- 编辑器增强：回滚、双向关联、历史复用 ----------
        BTN_ED_ROLLBACK => {
            match note_undo_dir_last(&st.folder) {
                Ok(restored) => {
                    let w = wide(&restored);
                    unsafe { SendMessageW(st.edit, WM_SETTEXT, 0, w.as_ptr() as isize); }
                    st.note_len = sanitize_note(&restored).chars().count();
                    st.note_exists = !restored.trim().is_empty();
                    st.undo_until = 0;
                    st.status = "已回滚并写回该文件夹上一次修改前的备注".to_string();
                    st.status_ok = true;
                    editor_refresh_aux(st);
                    st.layout();
                    unsafe { InvalidateRect(st.hwnd, null(), 0); }
                }
                Err(e) => {
                    st.status = format!("回滚失败：{}", e);
                    st.status_ok = false;
                    unsafe { InvalidateRect(st.hwnd, null(), 0); }
                }
            }
        }
        BTN_ED_LINK_ADD => {
            if let Some(dir) = pick_folder_dialog(st.hwnd, "选择要关联的文件夹（将以 @路径 形式写入备注）") {
                editor_insert_link(st, &dir);
            }
        }
        id if (BTN_ED_HIST_BASE..BTN_ED_HIST_BASE + 10).contains(&id) => {
            let j = (id - BTN_ED_HIST_BASE) as usize;
            if let Some(text) = st.ed_hist_chips.get(j).cloned() {
                editor_fill_edit_text(st, &text);
                st.status = "已填入历史/常用备注，确认无误后点「保存」生效".to_string();
                st.status_ok = true;
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        id if (BTN_ED_LINK_OPEN_BASE..BTN_ED_LINK_OPEN_BASE + 10).contains(&id) => {
            let j = (id - BTN_ED_LINK_OPEN_BASE) as usize;
            if let Some(p) = st.ed_links_parsed.get(j).cloned() {
                let ex = note_expand_env(&p);
                if dir_is_valid(&ex) {
                    open_folder_in_explorer(&ex);
                } else {
                    st.status = format!("关联的文件夹不存在：{}", ex);
                    st.status_ok = false;
                    unsafe { InvalidateRect(st.hwnd, null(), 0); }
                }
            }
        }
        _ => return false,
    }
    true
}
