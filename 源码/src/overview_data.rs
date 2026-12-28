//! 备注总览的数据层：搜索查询文本、智能过滤、备注体检缓存、历史版本与选中项解析。
//! 不含任何绘制或直接弹窗逻辑，`redesign::pages::overview*` 与事件处理都从这里取数据。

use crate::editor::get_edit_text;
use crate::noteindex::{filter_index_arc_smart, filter_note_items_smart, HistoryVersion, index_generation, index_notes_snapshot, note_backlinks_for, note_history_timeline, note_path_key, note_paths_match, NoteItem, snapshot_generation, stale_info_for, undo_log_shared};
use crate::overview_health::{overview_health_generation, overview_health_map, trim_health_cache};
use crate::state::State;
use std::sync::{Mutex, OnceLock};

pub fn overview_query(st: &State) -> String {
    if st.ov_search.is_null() { String::new() } else { get_edit_text(st.ov_search) }
}

/// 纯过滤（总览列表缓存内层）：智能文本/拼音首字母/模糊匹配 + 标签筛选，不读磁盘
pub fn overview_filter_notes(items: &[NoteItem], q: &str, tag: &str) -> Vec<NoteItem> {
    filter_note_items_smart(items, q, tag, 600)
}

/// 总览缓存 key 末位附带体检快照代次，后台体检完成会自动触发「只看体检项」筛选刷新。
type OvCacheKey = (u64, u64, String, String, bool, String, bool, bool, u64);
static OV_CACHE: OnceLock<Mutex<(OvCacheKey, std::sync::Arc<Vec<NoteItem>>)>> = OnceLock::new();

/// 释放总览页的筛选结果与体检缓存；隐藏到托盘后调用，下次进入总览按需重建。
pub fn trim_overview_caches() {
    if let Some(c) = OV_CACHE.get() {
        if let Ok(mut g) = c.lock() {
            g.0 = (u64::MAX, u64::MAX, String::new(), String::new(), false, String::new(), false, false, 0);
            g.1 = std::sync::Arc::new(Vec::new());
        }
    }
    trim_health_cache();
}

pub fn overview_filtered_items(st: &State) -> std::sync::Arc<Vec<NoteItem>> {
    let q = overview_query(st);
    let key: OvCacheKey = (index_generation(), snapshot_generation(), q.clone(), st.ov_filter_tag.clone(), st.ov_stale_only, st.ov_backlinks_mode.clone().unwrap_or_default(), st.ov_health_only, st.ov_tab_undo, overview_health_generation());
    let cell = OV_CACHE.get_or_init(|| Mutex::new((key.clone(), std::sync::Arc::new(Vec::new()))));
    if let Ok(mut g) = cell.lock() {
        if g.0 == key {
            return g.1.clone();
        }
        let all = index_notes_snapshot();
        let base: std::sync::Arc<Vec<NoteItem>> = match &st.ov_backlinks_mode {
            Some(target) => {
                let paths = note_backlinks_for(target, &all);
                std::sync::Arc::new(all.iter().filter(|it| paths.iter().any(|p| note_paths_match(p, &it.path))).cloned().collect())
            }
            None => all.clone(),
        };
        let mut list = if st.ov_backlinks_mode.is_none() { filter_index_arc_smart(&all, &q, &st.ov_filter_tag, 600) } else { overview_filter_notes(&base, &q, &st.ov_filter_tag) };
        if st.ov_stale_only {
            list.retain(|it| stale_info_for(&it.path).is_some());
        }
        if st.ov_health_only {
            let hm = overview_health_map(st.hwnd);
            list.retain(|it| hm.contains_key(&note_path_key(&it.path)));
        }
        let arc_list = std::sync::Arc::new(list);
        *g = (key, arc_list.clone());
        return arc_list;
    }
    index_notes_snapshot()
}

/// 单个目录的历史时间线（当前内容 + 去重后的旧版本，最多 limit 条）
pub fn overview_history_items(path: &str, limit: usize) -> Vec<HistoryVersion> {
    let all = index_notes_snapshot();
    let cur = all.iter().find(|it| note_paths_match(&it.path, path)).map(|it| it.note.clone()).unwrap_or_default();
    note_history_timeline(&undo_log_shared(), path, &cur, limit)
}

pub fn overview_selected_item(st: &State, list: &[NoteItem]) -> Option<NoteItem> {
    if !st.ov_sel_path.is_empty() {
        if let Some(it) = list.iter().find(|it| note_paths_match(&it.path, &st.ov_sel_path)) {
            return Some(it.clone());
        }
    }
    list.first().cloned()
}