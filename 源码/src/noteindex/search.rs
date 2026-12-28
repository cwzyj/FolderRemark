use crate::noteindex::{extract_links, extract_tags, fuzzy_score_parts, index_generation, index_notes_snapshot, KNOWN_CACHE, note_expand_env, note_path_key, NoteItem, pinyin_initials, PY_CHAR_CACHE, SNAP_MAP_CACHE, STATS_CACHE, TOP_COUNT_CACHE, UNDO_CACHE};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub struct IndexSearchMeta {
    ptr: usize,
    gen: u64,
    notes_blob: String,
    paths_blob: String,
    notes_off: Vec<u32>,
    paths_off: Vec<u32>,
    tags_lc: Vec<Vec<String>>,
}
pub static INDEX_LC_META: OnceLock<Mutex<Option<std::sync::Arc<IndexSearchMeta>>>> = OnceLock::new();

pub fn index_lc_meta(items: &std::sync::Arc<Vec<NoteItem>>) -> std::sync::Arc<IndexSearchMeta> {
    let ptr = std::sync::Arc::as_ptr(items) as usize;
    let gen = index_generation();
    let cell = INDEX_LC_META.get_or_init(|| Mutex::new(None));
    if let Ok(g) = cell.lock() {
        if let Some(m) = g.as_ref() {
            if m.ptr == ptr && m.gen == gen && m.notes_off.len() == items.len() + 1 { return m.clone(); }
        }
    }
    // 小写备注与路径平铺进两块连续 String，消除 2 万次堆小字符串指针跳跃（顺序扫描吃满 L2/预取器带宽）
    let n = items.len();
    let mut notes_blob = String::with_capacity(n * 64);
    let mut paths_blob = String::with_capacity(n * 96);
    let mut notes_off = Vec::with_capacity(n + 1);
    let mut paths_off = Vec::with_capacity(n + 1);
    let mut tags_lc = Vec::with_capacity(n);
    for it in items.iter() {
        notes_off.push(notes_blob.len() as u32);
        paths_off.push(paths_blob.len() as u32);
        notes_blob.push_str(&it.note.to_lowercase());
        paths_blob.push_str(&it.path.to_lowercase());
        tags_lc.push(extract_tags(&it.note).into_iter().map(|t| t.to_lowercase()).collect::<Vec<_>>());
    }
    notes_off.push(notes_blob.len() as u32);
    paths_off.push(paths_blob.len() as u32);
    let meta = std::sync::Arc::new(IndexSearchMeta { ptr, gen, notes_blob, paths_blob, notes_off, paths_off, tags_lc });
    if let Ok(mut g) = cell.lock() { *g = Some(meta.clone()); }
    meta
}

/// 面向索引快照的高速搜索：小写备注/路径与标签索引按代缓存，搜索时直接复用标准库 TwoWay 子串匹配，零 per-item 小写分配。
pub fn filter_index_arc(items: &std::sync::Arc<Vec<NoteItem>>, query: &str, tag: &str, limit: usize) -> Vec<NoteItem> {
    let q = query.trim().to_lowercase();
    let t = tag.trim().trim_start_matches('#').to_lowercase();
    let has_q = !q.is_empty();
    let has_t = !t.is_empty();
    let meta_opt = if has_q || has_t { Some(index_lc_meta(items)) } else { None };
    let mut out = Vec::with_capacity(limit.min(64));
    let mref = meta_opt.as_deref();
    for (i, it) in items.iter().enumerate() {
        if has_t { if let Some(m) = mref { if !m.tags_lc[i].iter().any(|x| x == &t) { continue; } } else { continue; } }
        if has_q {
            let Some(m) = mref else { continue; };
            let (a0, a1) = (m.notes_off[i] as usize, m.notes_off[i + 1] as usize);
            let hit_note = m.notes_blob[a0..a1].contains(&q);
            let hit_path = if hit_note { true } else {
                let (b0, b1) = (m.paths_off[i] as usize, m.paths_off[i + 1] as usize);
                m.paths_blob[b0..b1].contains(&q)
            };
            if !hit_note && !hit_path { continue; }
        }
        out.push(it.clone());
        if out.len() >= limit { break; }
    }
    out
}

pub struct IndexSmartMeta {
    ptr: usize,
    gen: u64,
    py_notes_blob: String,
    py_paths_blob: String,
    py_notes_off: Vec<u32>,
    py_paths_off: Vec<u32>,
}
pub static INDEX_SMART_META: OnceLock<Mutex<Option<std::sync::Arc<IndexSmartMeta>>>> = OnceLock::new();

pub fn index_smart_meta(items: &std::sync::Arc<Vec<NoteItem>>) -> std::sync::Arc<IndexSmartMeta> {
    let ptr = std::sync::Arc::as_ptr(items) as usize;
    let gen = index_generation();
    let cell = INDEX_SMART_META.get_or_init(|| Mutex::new(None));
    if let Ok(g) = cell.lock() {
        if let Some(m) = g.as_ref() {
            if m.ptr == ptr && m.gen == gen && m.py_notes_off.len() == items.len() + 1 { return m.clone(); }
        }
    }
    let n = items.len();
    let mut py_notes_blob = String::with_capacity(n * 24);
    let mut py_paths_blob = String::with_capacity(n * 36);
    let mut py_notes_off = Vec::with_capacity(n + 1);
    let mut py_paths_off = Vec::with_capacity(n + 1);
    for it in items.iter() {
        py_notes_off.push(py_notes_blob.len() as u32);
        py_paths_off.push(py_paths_blob.len() as u32);
        py_notes_blob.push_str(&pinyin_initials(&it.note));
        py_paths_blob.push_str(&pinyin_initials(&it.path));
    }
    py_notes_off.push(py_notes_blob.len() as u32);
    py_paths_off.push(py_paths_blob.len() as u32);
    let meta = std::sync::Arc::new(IndexSmartMeta { ptr, gen, py_notes_blob, py_paths_blob, py_notes_off, py_paths_off });
    if let Ok(mut g) = cell.lock() { *g = Some(meta.clone()); }
    meta
}

/// 面向索引快照的智能搜索：在原有字面搜索基础上支持拼音首字母与短模糊匹配（06）。
pub fn filter_index_arc_smart(items: &std::sync::Arc<Vec<NoteItem>>, query: &str, tag: &str, limit: usize) -> Vec<NoteItem> {
    let q = query.trim().to_lowercase();
    let t = tag.trim().trim_start_matches('#').to_lowercase();
    let has_q = !q.is_empty();
    let has_t = !t.is_empty();
    if !has_q {
        return filter_index_arc(items, "", tag, limit);
    }
    let lc = index_lc_meta(items);
    let py = index_smart_meta(items);
    let mut out = Vec::with_capacity(limit.min(64));
    for (i, it) in items.iter().enumerate() {
        if has_t && !lc.tags_lc[i].iter().any(|x| x == &t) { continue; }
        let (a0, a1) = (lc.notes_off[i] as usize, lc.notes_off[i + 1] as usize);
        let (b0, b1) = (lc.paths_off[i] as usize, lc.paths_off[i + 1] as usize);
        let (c0, c1) = (py.py_notes_off[i] as usize, py.py_notes_off[i + 1] as usize);
        let (d0, d1) = (py.py_paths_off[i] as usize, py.py_paths_off[i + 1] as usize);
        if fuzzy_score_parts(
            &lc.notes_blob[a0..a1], &lc.paths_blob[b0..b1],
            &py.py_notes_blob[c0..c1], &py.py_paths_blob[d0..d1], &q,
        ).is_some() {
            out.push(it.clone());
            if out.len() >= limit { break; }
        }
    }
    out
}

/// 小列表智能过滤（总览反向引用等非 Arc 快照路径）；与 filter_index_arc_smart 语义一致。
pub fn filter_note_items_smart(items: &[NoteItem], query: &str, tag: &str, limit: usize) -> Vec<NoteItem> {
    let q = query.trim().to_lowercase();
    let t = tag.trim().trim_start_matches('#').to_lowercase();
    let need_py = !q.is_empty() && q.chars().all(|c| c.is_ascii_alphabetic());
    let mut out = Vec::new();
    for it in items {
        if !t.is_empty() {
            let has = extract_tags(&it.note).iter().any(|x| x.to_lowercase() == t);
            if !has { continue; }
        }
        if !q.is_empty() {
            let nl = it.note.to_lowercase();
            let pl = it.path.to_lowercase();
            let (pn, pp) = if need_py { (pinyin_initials(&it.note), pinyin_initials(&it.path)) } else { (String::new(), String::new()) };
            if fuzzy_score_parts(&nl, &pl, &pn, &pp, &q).is_none() { continue; }
        }
        out.push(it.clone());
        if out.len() >= limit { break; }
    }
    out
}

/// 反向引用：哪些文件夹的备注里通过 @路径 引用了 target_dir（纯函数）
pub fn note_backlinks_for(target_dir: &str, items: &[NoteItem]) -> Vec<String> {
    let tk = note_path_key(target_dir);
    if tk.is_empty() { return Vec::new(); }
    let mut out = Vec::new();
    for it in items {
        if note_path_key(&it.path) == tk { continue; }
        let ls = extract_links(&it.note);
        if ls.iter().any(|l| note_path_key(&note_expand_env(l)) == tk) {
            out.push(it.path.clone());
        }
    }
    out
}

pub type IndexStats = (usize, usize, usize, Vec<(String, usize)>, usize);

pub fn index_stats_summary(items: &[NoteItem]) -> IndexStats {
    // (带备注目录数, 标签总频次, 去重标签数, Top标签(前12), 平均字数近似由调用方算? 这里返回 max_chars 在调用处或扩展)
    let mut tag_counts: HashMap<String, usize> = HashMap::new();
    let mut tag_names: HashMap<String, String> = HashMap::new();
    let mut max_len = 0usize;
    for it in items {
        for t in extract_tags(&it.note) {
            let key = t.to_lowercase();
            *tag_counts.entry(key.clone()).or_insert(0) += 1;
            tag_names.entry(key).or_insert(t);
        }
        let l = it.note.chars().count();
        if l > max_len { max_len = l; }
    }
    let tag_freq = tag_counts.len();
    let tag_total: usize = tag_counts.values().sum();
    let mut tops: Vec<(String, usize)> = tag_counts.into_iter().map(|(k, c)| (tag_names.get(&k).cloned().unwrap_or(k), c)).collect();
    tops.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    tops.truncate(12);
    (items.len(), tag_total, tag_freq, tops, max_len)
}

pub type IndexStatsCache = OnceLock<Mutex<(u64, usize, std::sync::Arc<IndexStats>)>>;
pub static INDEX_STATS_CACHE: IndexStatsCache = OnceLock::new();

/// 按索引代次（INDEX_GEN）缓存的统计摘要：总览页每帧直接取缓存，索引不变时不再重扫全部标签
pub fn index_stats_cached() -> std::sync::Arc<IndexStats> {
    let gen = index_generation();
    let cell = INDEX_STATS_CACHE.get_or_init(|| Mutex::new((u64::MAX, 0, std::sync::Arc::new(index_stats_summary(&[])))));
    if let Ok(g) = cell.lock() {
        if g.0 == gen { return g.2.clone(); }
    }
    let snap = index_notes_snapshot();
    let summary = index_stats_summary(&snap);
    let arc = std::sync::Arc::new(summary);
    if let Ok(mut g) = cell.lock() { *g = (gen, snap.len(), arc.clone()); }
    arc
}

/// 释放可重建的派生缓存（统计、排序计数、体检/统计摘要、撤销/已知路径缓存、拼音映射），
/// 保留核心备注索引 NOTE_INDEX 以保证托盘态双击快捷搜索依旧即时。下次使用会按需重建。
pub fn trim_note_caches() {
    if let Some(c) = STATS_CACHE.get() { if let Ok(mut m) = c.lock() { m.clear(); } }
    if let Some(c) = TOP_COUNT_CACHE.get() { if let Ok(mut m) = c.lock() { m.clear(); } }
    if let Some(c) = SNAP_MAP_CACHE.get() { if let Ok(mut g) = c.lock() { *g = (0, std::sync::Arc::new(HashMap::new())); } }
    if let Some(c) = KNOWN_CACHE.get() { if let Ok(mut g) = c.lock() { *g = None; } }
    if let Some(c) = UNDO_CACHE.get() { if let Ok(mut g) = c.lock() { *g = (u64::MAX, std::sync::Arc::new(Vec::new())); } }
    if let Some(c) = INDEX_STATS_CACHE.get() {
        if let Ok(mut g) = c.lock() { *g = (u64::MAX, 0, std::sync::Arc::new(index_stats_summary(&[]))); }
    }
    if let Some(c) = PY_CHAR_CACHE.get() { if let Ok(mut m) = c.lock() { m.clear(); } }
    // 搜索结果派生索引（小写备注/路径平铺副本与拼音副本，通常数 MB）：下一次搜索按 NOTE_INDEX 重建
    if let Some(c) = INDEX_LC_META.get() { if let Ok(mut g) = c.lock() { *g = None; } }
    if let Some(c) = INDEX_SMART_META.get() { if let Ok(mut g) = c.lock() { *g = None; } }
}
