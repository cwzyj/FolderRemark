use core::ptr::null;
use crate::backup::{begin_import, execute_plan};
use crate::consts::{BTN_OV_BACKLINKS, BTN_OV_CLEAR_TAG, BTN_OV_COPY_SEL, BTN_OV_EDIT_SEL, BTN_OV_HEALTH_FILTER, BTN_OV_HISTORY, BTN_OV_HISTORY_BACK, BTN_OV_HISTORY_RESTORE_BASE, BTN_OV_IMPORT, BTN_OV_OPEN_SEL, BTN_OV_ROW_BASE, BTN_OV_SCAN, BTN_OV_SNAP_RESET, BTN_OV_STALE_FILTER, BTN_OV_TAB_NOTES, BTN_OV_TAB_UNDO, BTN_OV_TAGCHIP_BASE, BTN_OV_UNDO_BATCH, BTN_OV_UNDO_SEL};
use crate::noteindex::{extract_tags, format_epoch_md_hm, index_notes_snapshot, mono_ms, next_undo_batch, note_apply, note_backlinks_for, note_undo_selected, refresh_note_index_async, snapshot_set_dir, SRC_MANUAL, undo_log_shared};
use crate::overview_actions::{BTN_OV_EXPORT_MENU, overview_export_menu, overview_open_editor};
use crate::overview_data::{overview_filtered_items, overview_history_items, overview_selected_item};
use crate::quickpick::open_folder_in_explorer;
use crate::state::State;
use crate::util::folder_title_name;
use crate::win32::{confirm_yes, copy_text_clipboard, InvalidateRect};

pub fn handle_overview_button(st: &mut State, id: u32) -> bool {
    match id {
        BTN_OV_TAB_NOTES => { st.ov_tab_undo = false; st.ov_health_only = false; st.ov_history_mode = None; st.ov_scroll = 0; st.layout(); unsafe { InvalidateRect(st.hwnd, null(), 0); } }
        BTN_OV_TAB_UNDO => { st.ov_tab_undo = true; st.ov_health_only = false; st.ov_history_mode = None; st.ov_scroll = 0; st.ov_undo_sel_idx = None; st.layout(); unsafe { InvalidateRect(st.hwnd, null(), 0); } }
        BTN_OV_HEALTH_FILTER => {
            if st.ov_health_only && !st.ov_tab_undo { st.ov_health_only = false; } else { st.ov_tab_undo = false; st.ov_history_mode = None; st.ov_health_only = true; }
            st.ov_scroll = 0;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_OV_HISTORY_BACK => { st.ov_history_mode = None; st.ov_scroll = 0; st.layout(); unsafe { InvalidateRect(st.hwnd, null(), 0); } }
        BTN_OV_HISTORY => {
            let list = overview_filtered_items(st);
            if let Some(it) = overview_selected_item(st, &list) {
                st.ov_history_mode = Some(it.path.clone());
                st.ov_tab_undo = false;
                st.ov_backlinks_mode = None;
                st.ov_scroll = 0;
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        BTN_OV_SNAP_RESET => {
            let list = overview_filtered_items(st);
            if let Some(it) = overview_selected_item(st, &list) {
                snapshot_set_dir(&it.path);
                st.status = format!("已把「{}」当前的文件夹数量记为新的有效基线，不再提示可能过时", folder_title_name(&it.path));
                st.status_ok = true;
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        BTN_OV_SCAN => {
            let started = refresh_note_index_async(st.hwnd as usize, true);
            st.status = if started { "正在后台扫描桌面、文档与本地磁盘的备注索引，完成后自动刷新…".to_string() } else { "索引扫描正在进行中，请稍候…".to_string() };
            st.status_ok = true;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_OV_EXPORT_MENU => overview_export_menu(st),
        BTN_OV_IMPORT => {
            match begin_import(st.hwnd) {
                Ok(Some(plan)) => {
                    st.ov_import_preview = Some(plan);
                    st.ov_import_scroll = 0;
                    st.pressed = None;
                    st.hover = None;
                }
                Ok(None) => {
                    st.status = "已取消导入".to_string();
                    st.status_ok = true;
                }
                Err(e) => {
                    st.status = format!("导入失败：{}", e);
                    st.status_ok = false;
                }
            }
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        crate::consts::BTN_IMPORT_CONFIRM => {
            let plan = st.ov_import_preview.take();
            if let Some(plan) = plan {
                if plan.writable > 0 {
                    let (ok_n, skip_n, batch) = execute_plan(&plan);
                    st.status = format!("成功导入 {} 条备注（跳过 {} 条）· 批次 #{}，可在「撤销中心」整批回滚", ok_n, skip_n, batch);
                    st.status_ok = ok_n > 0;
                } else {
                    st.status = "没有可写入的备注变更".to_string();
                    st.status_ok = true;
                }
            }
            st.pressed = None;
            st.hover = None;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        crate::consts::BTN_IMPORT_CANCEL => {
            if st.ov_import_preview.take().is_some() {
                st.status = "已取消导入".to_string();
                st.status_ok = true;
            }
            st.pressed = None;
            st.hover = None;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        crate::consts::BTN_IMPORT_UP => crate::redesign::import_ui::scroll_by(st, -1),
        crate::consts::BTN_IMPORT_DOWN => crate::redesign::import_ui::scroll_by(st, 1),
        BTN_OV_STALE_FILTER => { st.ov_stale_only = !st.ov_stale_only; st.ov_scroll = 0; st.layout(); unsafe { InvalidateRect(st.hwnd, null(), 0); } }
        BTN_OV_CLEAR_TAG => { st.ov_filter_tag.clear(); st.ov_scroll = 0; st.layout(); unsafe { InvalidateRect(st.hwnd, null(), 0); } }
        BTN_OV_EDIT_SEL => {
            let list = overview_filtered_items(st);
            if let Some(it) = overview_selected_item(st, &list) { overview_open_editor(&it.path); }
        }
        BTN_OV_OPEN_SEL => {
            let list = overview_filtered_items(st);
            if let Some(it) = overview_selected_item(st, &list) { open_folder_in_explorer(&it.path); }
        }
        BTN_OV_COPY_SEL => {
            let list = overview_filtered_items(st);
            if let Some(it) = overview_selected_item(st, &list) {
                if copy_text_clipboard(st.hwnd, &it.note) {
                    st.ov_copy_until = mono_ms() + 1500;
                    st.status = "备注内容已复制到剪贴板".to_string();
                    st.status_ok = true;
                    st.ensure_timer();
                } else {
                    st.status = "复制失败：无法访问剪贴板".to_string();
                    st.status_ok = false;
                }
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        BTN_OV_BACKLINKS => {
            if st.ov_backlinks_mode.is_some() {
                st.ov_backlinks_mode = None;
                st.status = "已返回全部备注列表".to_string();
                st.status_ok = true;
            } else {
                let list = overview_filtered_items(st);
                if let Some(it) = overview_selected_item(st, &list) {
                    let bls = note_backlinks_for(&it.path, &index_notes_snapshot());
                    if bls.is_empty() {
                        st.status = "暂未发现其它备注通过 @路径 引用此文件夹（可在其它备注里写 @目录路径 建立关联）".to_string();
                        st.status_ok = true;
                    } else {
                        st.ov_backlinks_mode = Some(it.path.clone());
                        st.status = format!("找到 {} 条引用此文件夹的备注，点右侧「返回全部」恢复", bls.len());
                        st.status_ok = true;
                    }
                }
            }
            st.ov_scroll = 0;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_OV_UNDO_SEL => {
            if let Some(idx) = st.ov_undo_sel_idx {
                let (n, err) = note_undo_selected(&[idx]);
                st.ov_undo_sel_idx = None;
                st.status = if n > 0 { format!("已撤销该次备注修改（恢复原内容）{}", if err.is_empty() { String::new() } else { format!(" · {}", err) }) } else { err };
                st.status_ok = n > 0;
            } else {
                st.status = "请先在列表中点击选中一条撤销记录".to_string();
                st.status_ok = false;
            }
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_OV_UNDO_BATCH => {
            if let Some(idx) = st.ov_undo_sel_idx {
                let entries = undo_log_shared();
                if let Some(e) = entries.get(idx) {
                    let batch = e.batch;
                    let indices: Vec<usize> = entries.iter().enumerate().filter(|(_, x)| x.batch == batch).map(|(i, _)| i).collect();
                    let ok_go = indices.len() <= 1 || confirm_yes(st.hwnd, &format!("确认整批撤销 #批次 {} 的 {} 条备注修改？\n\n只会把备注回滚到该批次修改前的内容，不会移动、删除或改动任何用户文件。", batch, indices.len()), "整批回滚备注");
                    if ok_go {
                        let (n, err) = note_undo_selected(&indices);
                        st.ov_undo_sel_idx = None;
                        st.status = format!("整批回滚完成：共恢复 {} 条备注{}", n, if err.is_empty() { String::new() } else { format!(" · {}", err) });
                        st.status_ok = n > 0;
                    }
                }
            } else {
                st.status = "请先点击选中一条属于目标批次的记录".to_string();
                st.status_ok = false;
            }
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        id if (BTN_OV_HISTORY_RESTORE_BASE..BTN_OV_HISTORY_RESTORE_BASE + 40).contains(&id) => {
            let slot = (id - BTN_OV_HISTORY_RESTORE_BASE) as usize;
            if let Some(hpath) = st.ov_history_mode.clone() {
                let hist = overview_history_items(&hpath, 30);
                let idx = st.ov_scroll + slot;
                if let Some(v) = hist.get(idx) {
                    if !v.is_current {
                        let batch = next_undo_batch();
                        match note_apply(&hpath, &v.note, SRC_MANUAL, batch) {
                            Ok(_) => {
                                st.status = format!("已把「{}」的备注恢复为 {} 的版本（本次恢复也记录在撤销中心，可再次回滚）", folder_title_name(&hpath), format_epoch_md_hm(v.ts));
                                st.status_ok = true;
                            }
                            Err(e) => {
                                st.status = format!("恢复历史版本失败：{}", e);
                                st.status_ok = false;
                            }
                        }
                        st.layout();
                        unsafe { InvalidateRect(st.hwnd, null(), 0); }
                    }
                }
            }
        }
        id if (BTN_OV_TAGCHIP_BASE..BTN_OV_TAGCHIP_BASE + 10).contains(&id) => {
            let j = (id - BTN_OV_TAGCHIP_BASE) as usize;
            let list = overview_filtered_items(st);
            if let Some(it) = overview_selected_item(st, &list) {
                let tags = extract_tags(&it.note);
                if let Some(t) = tags.get(j) {
                    if st.ov_filter_tag.eq_ignore_ascii_case(t) { st.ov_filter_tag.clear(); } else { st.ov_filter_tag = t.clone(); }
                    st.ov_scroll = 0;
                    st.layout();
                    unsafe { InvalidateRect(st.hwnd, null(), 0); }
                }
            }
        }
        id if (BTN_OV_ROW_BASE..BTN_OV_TAGCHIP_BASE).contains(&id) => {
            let slot = (id - BTN_OV_ROW_BASE) as usize;
            if st.ov_history_mode.is_some() {
                if let Some(hp) = st.ov_history_mode.clone() { st.ov_sel_path = hp; }
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            } else if !st.ov_tab_undo {
                let list = overview_filtered_items(st);
                if let Some(it) = list.get(st.ov_scroll + slot) {
                    st.ov_sel_path = it.path.clone();
                    st.ensure_timer();
                    st.layout();
                    unsafe { InvalidateRect(st.hwnd, null(), 0); }
                }
            } else {
                let idx = st.ov_scroll + slot;
                let entries = undo_log_shared();
                if idx < entries.len() {
                    st.ov_undo_sel_idx = if st.ov_undo_sel_idx == Some(idx) { None } else { Some(idx) };
                    st.ensure_timer();
                    unsafe { InvalidateRect(st.hwnd, null(), 0); }
                }
            }
        }
        _ => return false,
    }
    true
}
