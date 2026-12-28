use crate::config::{cfg_bin_get, cfg_bin_set};
use crate::consts::MAX_NOTE_CHARS;
use crate::ini::{cleanup_ini_tmp, dir_is_valid, get_folder_note, sanitize_note, set_folder_note};
use crate::noteindex::{add_known_paths_batch, BinReader, epoch_secs_now, folder_stats_clear, index_upsert_note, looks_like_win_path, note_norm_path, note_path_key, push_undo_entry, snapshot_set_dir, undo_log_snapshot, undo_log_store, UndoEntry};
use std::collections::HashSet;


pub fn health_prev_ok(note: &str, idx: usize) -> bool {
    match note[..idx].chars().next_back() {
        None => true,
        Some(p) => p.is_whitespace() || (p.is_ascii_punctuation() && p != '/' && p != '\\') || (!p.is_ascii() && p != '，' && p != '。'),
    }
}

/// 去掉备注中的 #标签 与合法 @路径 标记后，只保留字母/数字/汉字并小写化；用于判断“只剩标签/链接”的空壳备注。
pub fn note_core_key(note: &str) -> String {
    let chars: Vec<(usize, char)> = note.char_indices().collect();
    let mut out = String::with_capacity(note.len());
    let mut i = 0usize;
    while i < chars.len() {
        let (byte_i, c) = chars[i];
        if c == '#' && health_prev_ok(note, byte_i) {
            let mut j = i + 1;
            let mut has = false;
            while j < chars.len() && (chars[j].1.is_alphanumeric() || chars[j].1 == '_' || chars[j].1 == '-') {
                has = true;
                j += 1;
            }
            if has { i = j; continue; }
        }
        if c == '@' && health_prev_ok(note, byte_i) {
            let mut raw = String::new();
            let mut j = i + 1;
            if j < chars.len() && chars[j].1 == '"' {
                j += 1;
                while j < chars.len() && chars[j].1 != '"' && raw.chars().count() < 400 {
                    raw.push(chars[j].1);
                    j += 1;
                }
                if j < chars.len() && chars[j].1 == '"' { j += 1; }
            } else {
                while j < chars.len() && raw.chars().count() < 400 {
                    let nc = chars[j].1;
                    if nc.is_whitespace() || matches!(nc, '"' | '<' | '>' | '|' | '（' | '(' | '）' | ')' | '【' | '】' | '[' | ']' | '「' | '」' | '，' | '、' | '：' | '！' | '？' | '；' | '。') { break; }
                    raw.push(nc);
                    j += 1;
                }
                while raw.ends_with('.') || raw.ends_with(',') || raw.ends_with('，') || raw.ends_with('。') || raw.ends_with(';') || raw.ends_with('；') { raw.pop(); }
            }
            if looks_like_win_path(&raw) { i = j.max(i + 1); continue; }
        }
        if c.is_alphanumeric() || !c.is_ascii() && !c.is_whitespace() && !c.is_ascii_punctuation() && !matches!(c, '，' | '。' | '、' | '；' | '：' | '！' | '？' | '（' | '）' | '【' | '】' | '「' | '」') {
            for lc in c.to_lowercase() { out.push(lc); }
        }
        i += 1;
    }
    out
}

/// 备注是否只剩标签/链接/标点（体检里的“空壳备注”）。
pub fn note_is_shell_empty(note: &str) -> bool {
    note_core_key(note).is_empty()
}

pub fn core_bigrams(s: &str) -> HashSet<(char, char)> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = HashSet::new();
    for w in cs.windows(2) { out.insert((w[0], w[1])); }
    out
}

/// 判断两条备注是否重复或高度相似（仅备注文本，用于体检提醒，不自动改动任何内容）。
pub fn notes_duplicate_or_similar(a: &str, b: &str) -> bool {
    let ka = note_core_key(a);
    let kb = note_core_key(b);
    if ka.is_empty() || kb.is_empty() { return false; }
    if ka == kb { return true; }
    if ka.chars().count() < 10 || kb.chars().count() < 10 { return false; }
    let sa = core_bigrams(&ka);
    let sb = core_bigrams(&kb);
    if sa.is_empty() || sb.is_empty() { return false; }
    let inter = sa.intersection(&sb).count();
    let union = sa.union(&sb).count();
    union > 0 && (inter as f32 / union as f32) >= 0.72
}

const PENDING_APPLY_KEY: &str = "PendingApplyBin";

/// 备注写入事务日志：写入 desktop.ini 前落盘，成功后与撤销历史一起清理；
/// 若进程在两步之间崩溃，下次启动由 `note_apply_recover_pending` 补齐历史或清理残留。
#[derive(Clone, Debug, PartialEq)]
pub struct PendingApply {
    pub ts: u64,
    pub batch: u32,
    pub src: u8,
    pub dir: String,
    pub old_note: String,
    pub new_note: String,
}

pub fn encode_pending_apply(p: &PendingApply) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + p.dir.len() + p.old_note.len() + p.new_note.len());
    out.extend_from_slice(b"FRP1");
    out.extend_from_slice(&p.ts.to_le_bytes());
    out.extend_from_slice(&p.batch.to_le_bytes());
    out.push(p.src);
    for s in [&p.dir, &p.old_note, &p.new_note] {
        let b = s.as_bytes();
        let n = b.len().min(8192);
        out.extend_from_slice(&(n as u32).to_le_bytes());
        out.extend_from_slice(&b[..n]);
    }
    out
}

pub fn decode_pending_apply(data: &[u8]) -> Option<PendingApply> {
    let mut r = BinReader::new(data);
    if r.take(4)? != b"FRP1" { return None; }
    let ts = r.u64()?;
    let batch = r.u32()?;
    let src = r.take(1)?[0];
    let dir = r.str(8192)?;
    let old_note = r.str(8192)?;
    let new_note = r.str(8192)?;
    Some(PendingApply { ts, batch, src, dir, old_note, new_note })
}

fn pending_apply_load() -> Option<PendingApply> {
    decode_pending_apply(&cfg_bin_get(PENDING_APPLY_KEY)?)
}

fn pending_apply_store(p: &PendingApply) -> bool {
    cfg_bin_set(PENDING_APPLY_KEY, &encode_pending_apply(p))
}

fn pending_apply_clear() {
    let _ = cfg_bin_set(PENDING_APPLY_KEY, &[]);
}

/// 启动补偿：上次写入 desktop.ini 成功但撤销历史未落盘（崩溃/注册表写失败）时补记历史；磁盘仍为旧值或已被外部改动时只清理日志。
pub fn note_apply_recover_pending() -> bool {
    let Some(p) = pending_apply_load() else { return false; };
    cleanup_ini_tmp(&p.dir);
    let cur = get_folder_note(&p.dir);
    if cur == p.new_note && p.old_note != p.new_note {
        let ok = push_undo_entry(UndoEntry {
            ts: p.ts,
            batch: p.batch,
            src: p.src,
            dir: p.dir.clone(),
            old_note: p.old_note.clone(),
            new_note: p.new_note.clone(),
        });
        if !ok {
            return false;
        }
    }
    pending_apply_clear();
    snapshot_set_dir(&p.dir);
    folder_stats_clear(&p.dir);
    add_known_paths_batch(std::slice::from_ref(&p.dir));
    index_upsert_note(&p.dir, &cur);
    true
}

/// 统一备注写入入口：自动记录撤销历史、更新过时基准、登记已知路径并刷新内存索引。所有 GUI/CLI/MCP 写入都走这里。
pub fn note_apply(dir: &str, note: &str, src: u8, batch: u32) -> Result<String, String> {
    let norm_dir = note_norm_path(dir);
    let clean = sanitize_note(note);
    if clean.chars().count() > MAX_NOTE_CHARS {
        return Err(format!("备注太长：{} 字（上限 {} 字）", clean.chars().count(), MAX_NOTE_CHARS));
    }
    if !dir_is_valid(&norm_dir) {
        return Err(format!("文件夹不存在或不是目录：{}", norm_dir));
    }
    let old = get_folder_note(&norm_dir);
    // 先落事务日志再改文件：即使写盘成功紧接着崩溃，也可在下次启动补齐撤销历史
    let pending = PendingApply {
        ts: epoch_secs_now(),
        batch,
        src,
        dir: norm_dir.clone(),
        old_note: old.clone(),
        new_note: clean.clone(),
    };
    // 事务日志是崩溃安全网：写失败不阻断备注写入，但必须显式记录结果，不能静默忽略
    let pending_saved = pending_apply_store(&pending);
    if let Err(e) = set_folder_note(&norm_dir, &clean) {
        pending_apply_clear();
        return Err(e);
    }
    let journal_done = if old != clean {
        push_undo_entry(UndoEntry {
            ts: pending.ts,
            batch,
            src,
            dir: norm_dir.clone(),
            old_note: old,
            new_note: clean.clone(),
        })
    } else {
        true
    };
    // 历史未持久化成功时保留 pending 日志，下次启动重试补记；
    // 若事务日志与撤销日志同时写失败，备注虽已落盘但无法回滚，明确告知调用方而不是假装完全成功。
    if journal_done {
        pending_apply_clear();
    } else if !pending_saved {
        return Err("备注已写入，但撤销历史保存失败（注册表不可写，无法回滚）".to_string());
    }
    snapshot_set_dir(&norm_dir);
    folder_stats_clear(&norm_dir);
    add_known_paths_batch(std::slice::from_ref(&norm_dir));
    index_upsert_note(&norm_dir, &clean);
    Ok(clean)
}

/// 生成按最新历史优先的撤销下标，重复下标只执行一次。
pub fn undo_indices_newest_first(indices: &[usize]) -> Vec<usize> {
    let mut ord: Vec<usize> = indices.to_vec();
    ord.sort_unstable_by(|a, b| b.cmp(a));
    ord.dedup();
    ord
}

/// 按撤销日志下标回滚指定记录（内部强制按“新→旧”顺序回滚，保证同一文件夹多次修改能正确退回旧值）
pub fn note_undo_selected(indices: &[usize]) -> (usize, String) {
    let list = undo_log_snapshot();
    let valid: Vec<usize> = indices.iter().copied().filter(|&i| i < list.len()).collect();
    let ord = undo_indices_newest_first(&valid);


    if ord.is_empty() {
        return (0, "没有可撤销的记录".to_string());
    }
    let mut done: Vec<usize> = Vec::new();
    let mut first_err = String::new();
    let mut stored = true;
    for i in ord {
        let e = list[i].clone();
        match set_folder_note(&e.dir, &e.old_note) {
            Ok(_) => {
                done.push(i);
                snapshot_set_dir(&e.dir);
                folder_stats_clear(&e.dir);
                index_upsert_note(&e.dir, &e.old_note);
                // 每成功回滚一条就立即持久化剩余日志，缩小“文件已回滚但历史未落盘”的崩溃窗口
                let remain_now: Vec<UndoEntry> = list.iter().enumerate()
                    .filter(|(j, _)| !done.contains(j))
                    .map(|(_, x)| x.clone())
                    .collect();
                if !undo_log_store(&remain_now) { stored = false; }
            }
            Err(err) => {
                if first_err.is_empty() { first_err = err; }
            }
        }
    }
    let n = done.len();
    let mut msg = if n == 0 { format!("撤销失败：{}", first_err) } else { first_err };
    if !stored {
        if !msg.is_empty() { msg.push('；'); }
        msg.push_str("撤销历史保存失败，重启后可能重复出现");
    }
    (n, msg)
}

pub fn note_undo_dir_last(dir: &str) -> Result<String, String> {
    let list = undo_log_snapshot();
    let key = note_path_key(dir);
    match list.iter().position(|e| note_path_key(&e.dir) == key) {
        Some(idx) => {
            let target = list[idx].old_note.clone();
            let (n, err) = note_undo_selected(&[idx]);
            if n == 1 { Ok(target) } else { Err(if err.is_empty() { "回滚失败".to_string() } else { err }) }
        }
        None => Err("该文件夹没有可回滚的历史修改记录".to_string()),
    }
}

pub fn note_undo_batch(batch: u32) -> (usize, String) {
    let list = undo_log_snapshot();
    let idx: Vec<usize> = list.iter().enumerate().filter(|(_, e)| e.batch == batch).map(|(i, _)| i).collect();
    note_undo_selected(&idx)
}

