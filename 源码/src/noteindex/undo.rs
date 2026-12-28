use crate::config::{cfg_bin_get, cfg_bin_set, cfg_dword_get, cfg_dword_set};
use crate::noteindex::{BinReader, mono_ms, note_path_key, note_paths_match, SRC_BATCH, SRC_IMPORT, SRC_MCP};
use crate::win32::{FILETIME, FileTimeToLocalFileTime, FileTimeToSystemTime, SYSTEMTIME};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

// =========================================================================
// 5. 持久化备注撤销日志 + 历史版本与最近常用复用（仅备注，不动任何文件）
// =========================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct UndoEntry {
    pub ts: u64,
    pub batch: u32,
    pub src: u8,
    pub dir: String,
    pub old_note: String,
    pub new_note: String,
}

pub fn undo_src_label(src: u8) -> &'static str {
    match src {
        SRC_MCP => "AI/MCP",
        SRC_IMPORT => "导入",
        SRC_BATCH => "批量",
        _ => "手动",
    }
}

pub const MAX_UNDO_ENTRIES: usize = 300;
/// 单目录最多保留的历史记录条数（同一目录高频修改不挤掉其他目录的历史）
pub const MAX_UNDO_PER_DIR: usize = 40;

/// 按目录限额与全局限额裁剪撤销历史：输入按新→旧排序，保留每目录最新 `MAX_UNDO_PER_DIR` 条与全局前 `MAX_UNDO_ENTRIES` 条。
pub fn prune_undo_entries(entries: Vec<UndoEntry>) -> Vec<UndoEntry> {
    let mut per_dir: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::with_capacity(entries.len().min(MAX_UNDO_ENTRIES));
    for e in entries {
        if out.len() >= MAX_UNDO_ENTRIES {
            break;
        }
        let key = note_path_key(&e.dir);
        let cnt = per_dir.entry(key).or_insert(0);
        if *cnt >= MAX_UNDO_PER_DIR {
            continue;
        }
        *cnt += 1;
        out.push(e);
    }
    out
}

pub fn encode_undo_log(entries: &[UndoEntry]) -> Vec<u8> {
    let slice = if entries.len() > MAX_UNDO_ENTRIES { &entries[..MAX_UNDO_ENTRIES] } else { entries };
    let mut out = Vec::with_capacity(16 + slice.len() * 80);
    out.extend_from_slice(b"FRU2");
    out.extend_from_slice(&(slice.len() as u32).to_le_bytes());
    for e in slice {
        out.extend_from_slice(&e.ts.to_le_bytes());
        out.extend_from_slice(&e.batch.to_le_bytes());
        out.push(e.src);
        for s in [&e.dir, &e.old_note, &e.new_note] {
            let b = s.as_bytes();
            let n = b.len().min(8192);
            out.extend_from_slice(&(n as u32).to_le_bytes());
            out.extend_from_slice(&b[..n]);
        }
    }
    out
}

pub fn decode_undo_log(data: &[u8]) -> Vec<UndoEntry> {
    let mut r = BinReader::new(data);
    if r.take(4) != Some(&b"FRU2"[..]) { return Vec::new(); }
    let n = match r.u32() { Some(n) if n <= MAX_UNDO_ENTRIES as u32 => n as usize, _ => return Vec::new() };
    let mut out = Vec::with_capacity(n.min(64));
    for _ in 0..n {
        let (ts, batch, src) = match (r.u64(), r.u32(), r.take(1)) {
            (Some(ts), Some(b), Some(s)) => (ts, b, s[0]),
            _ => break,
        };
        let dir = match r.str(8192) { Some(s) => s, None => break };
        let old_note = match r.str(8192) { Some(s) => s, None => break };
        let new_note = match r.str(8192) { Some(s) => s, None => break };
        out.push(UndoEntry { ts, batch, src, dir, old_note, new_note });
    }
    out
}

pub static UNDO_CACHE: OnceLock<Mutex<(u64, std::sync::Arc<Vec<UndoEntry>>)>> = OnceLock::new();

/// UI 只读共享视图：缓存命中仅 Arc 引用计数 +1，不再整表深拷贝
pub fn undo_log_shared() -> std::sync::Arc<Vec<UndoEntry>> {
    let now = mono_ms();
    let cell = UNDO_CACHE.get_or_init(|| Mutex::new((u64::MAX, std::sync::Arc::new(Vec::new()))));
    if let Ok(mut g) = cell.lock() {
        if g.0 == u64::MAX || now.saturating_sub(g.0) > 1200 {
            let data = cfg_bin_get("UndoBinV2").unwrap_or_default();
            g.1 = std::sync::Arc::new(decode_undo_log(&data));
            g.0 = now;
        }
        return g.1.clone();
    }
    std::sync::Arc::new(decode_undo_log(&cfg_bin_get("UndoBinV2").unwrap_or_default()))
}

pub fn undo_log_len() -> usize { undo_log_shared().len() }

pub fn undo_log_snapshot() -> Vec<UndoEntry> {
    (*undo_log_shared()).clone()
}

/// 持久化撤销日志；返回是否真正写入注册表成功。即使写入失败也会更新内存缓存，保证本次会话视图一致，
/// 调用方（note_apply）可据返回值保留 pending 日志，下次启动重试补记，避免备注已改却丢历史。
pub fn undo_log_store(list: &[UndoEntry]) -> bool {
    let kept = prune_undo_entries(list.to_vec());
    let ok = cfg_bin_set("UndoBinV2", &encode_undo_log(&kept));
    if let Some(cell) = UNDO_CACHE.get() {
        if let Ok(mut g) = cell.lock() {
            g.1 = std::sync::Arc::new(kept);
            g.0 = mono_ms();
        }
    }
    ok
}

/// 追加一条历史并返回持久化是否成功（相同目录/文本的重复写入并入最新记录之外，重复直接跳过也算成功）。
pub fn push_undo_entry(e: UndoEntry) -> bool {
    let mut list = undo_log_snapshot();
    if let Some(top) = list.first() {
        if note_paths_match(&top.dir, &e.dir) && top.old_note == e.old_note && top.new_note == e.new_note {
            return true;
        }
    }
    list.insert(0, e);
    undo_log_store(&list)
}

pub fn next_undo_batch() -> u32 {
    let cur = cfg_dword_get("LastBatchId").unwrap_or(0);
    let next = if cur >= 999_999_999 { 1 } else { cur + 1 };
    cfg_dword_set("LastBatchId", next);
    next
}

/// 该文件夹的历史版本（新到旧，去重，含记录起点之前的最初版本），纯函数
pub fn note_history_versions(entries: &[UndoEntry], dir: &str, limit: usize) -> Vec<String> {
    let key = note_path_key(dir);
    let mut out: Vec<String> = Vec::new();
    for e in entries.iter().rev().filter(|e| note_path_key(&e.dir) == key) {
        let t = e.old_note.trim();
        if !t.is_empty() && !out.iter().any(|x| x == t) {
            out.push(t.to_string());
            if out.len() >= limit { break; }
        }
    }
    out
}
/// 最近常用备注：统计非空写入内容的复用频次，按频次降序、首次出现位置升序排列，纯函数
pub fn recent_frequent_notes(entries: &[UndoEntry], limit: usize) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize, usize)> = Vec::new(); // (文本, 次数, 首次序号)
    for (i, e) in entries.iter().enumerate() {
        let t = e.new_note.trim();
        if t.is_empty() { continue; }
        if let Some(c) = counts.iter_mut().find(|c| c.0 == t) {
            c.1 += 1;
        } else {
            counts.push((t.to_string(), 1, i));
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
    counts.into_iter().map(|(s, n, _)| (s, n)).take(limit).collect()
}

// =========================================================================
// 5.5 单目录备注历史时间线（18）与备注体检纯辅助（17）
// =========================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryVersion {
    pub ts: u64,
    pub src: u8,        // 0xFF 表示当前版本
    pub note: String,
    pub is_current: bool,
}

/// 单目录时间线：第一项是当前备注（非空时），随后按时间从新到旧列出历史旧版本（去重，忽略空版本）。
pub fn note_history_timeline(entries: &[UndoEntry], dir: &str, current_note: &str, limit: usize) -> Vec<HistoryVersion> {
    let key = note_path_key(dir);
    let mut out: Vec<HistoryVersion> = Vec::new();
    let cur = current_note.trim();
    if !cur.is_empty() {
        out.push(HistoryVersion { ts: 0, src: 0xFF, note: cur.to_string(), is_current: true });
    }
    for e in entries.iter().filter(|e| note_path_key(&e.dir) == key) {
        if out.len() >= limit { break; }
        let old = e.old_note.trim();
        if old.is_empty() { continue; }
        if !cur.is_empty() && old == cur { continue; }
        if out.iter().any(|v| v.note == old) { continue; }
        out.push(HistoryVersion { ts: e.ts, src: e.src, note: old.to_string(), is_current: false });
    }
    out
}

/// 把 Unix 秒格式化成 “MM-DD HH:MM”（本地时区）；失败时回退为时间戳。
pub fn format_epoch_md_hm(ts: u64) -> String {
    if ts == 0 { return "当前".to_string(); }
    unsafe {
        let ticks = ts.saturating_add(11_644_473_600).saturating_mul(10_000_000);
        let ft = FILETIME { low: (ticks & 0xFFFF_FFFF) as u32, high: (ticks >> 32) as u32 };
        let mut lft = FILETIME { low: 0, high: 0 };
        let mut st: SYSTEMTIME = std::mem::zeroed();
        if FileTimeToLocalFileTime(&ft, &mut lft) != 0 && FileTimeToSystemTime(&lft, &mut st) != 0 {
            return format!("{:02}-{:02} {:02}:{:02}", st.month, st.day, st.hour, st.minute);
        }
    }
    format!("ts:{}", ts)
}
