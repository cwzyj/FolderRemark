use core::ptr::null_mut;
use crate::noteindex::{extract_tags, NoteItem};
use crate::win32::{CompareStringEx, wide};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

// =========================================================================
// 4.5 中文拼音首字母与模糊搜索（06）
// =========================================================================

pub static PY_CHAR_CACHE: OnceLock<Mutex<HashMap<char, Option<char>>>> = OnceLock::new();
pub static PY_ZH_LOCALE: OnceLock<Vec<u16>> = OnceLock::new();
pub static PY_BOUNDS: [&str; 23] = [
    "阿", "八", "擦", "搭", "蛾", "发", "噶", "哈", "击", "喀", "垃", "妈",
    "拿", "哦", "啪", "期", "然", "撒", "塌", "挖", "昔", "压", "匝",
];
pub const PY_LETTERS: &[u8] = b"abcdefghjklmnopqrstwxyz";

pub fn zh_compare(a: &str, b: &str) -> i32 {
    unsafe {
        let loc = PY_ZH_LOCALE.get_or_init(|| wide("zh-CN").to_vec());
        let wa = wide(a);
        let wb = wide(b);
        CompareStringEx(loc.as_ptr(), 0, wa.as_ptr(), -1, wb.as_ptr(), -1, null_mut(), null_mut(), 0)
    }
}

pub fn pinyin_initial_uncached(ch: char) -> Option<char> {
    if ch.is_ascii_alphabetic() {
        return Some(ch.to_ascii_lowercase());
    }
    if !('\u{3400}'..='\u{9FFF}').contains(&ch) {
        return None;
    }
    let mut s = String::with_capacity(4);
    s.push(ch);
    let mut lo = 0usize;
    let mut hi = PY_BOUNDS.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        let r = zh_compare(&s, PY_BOUNDS[mid]);
        if r == 0 { return None; }
        if r >= 2 { lo = mid + 1; } else { hi = mid; }
    }
    // 位于“阿”之前的生僻字按零声母 a 处理；其余落在对应首字母区间
    let idx = if lo == 0 { 0 } else { lo - 1 };
    PY_LETTERS.get(idx).map(|&b| b as char)
}

/// 单个汉字的拼音首字母：利用 Windows zh-CN 排序规则（无需内置几万字符表）。
pub fn pinyin_initial(ch: char) -> Option<char> {
    if ch.is_ascii_alphabetic() { return Some(ch.to_ascii_lowercase()); }
    if !('\u{3400}'..='\u{9FFF}').contains(&ch) { return None; }
    let cell = PY_CHAR_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut m) = cell.lock() {
        if let Some(v) = m.get(&ch) { return *v; }
        let v = pinyin_initial_uncached(ch);
        if m.len() < 20000 { m.insert(ch, v); }
        return v;
    }
    pinyin_initial_uncached(ch)
}

/// 把字符串压缩成拼音首字母串（ASCII 字母保留、数字与标点跳过），用于 “xm” 匹配 “项目”。
pub fn pinyin_initials(s: &str) -> String {
    let mut out = String::with_capacity(s.chars().count().min(64));
    for ch in s.chars() {
        if let Some(c) = pinyin_initial(ch) {
            out.push(c);
        }
    }
    out
}

pub fn is_subsequence(q: &str, hay: &str) -> bool {
    let mut it = hay.chars();
    q.chars().all(|c| it.any(|h| h == c))
}

/// 智能匹配评分：正文/路径字面子串优先，其次拼音首字母子串，最后是长度 >=2 的字符子序列模糊匹配。
pub fn fuzzy_score_parts(note_lc: &str, path_lc: &str, py_note: &str, py_path: &str, q_lc: &str) -> Option<i32> {
    let q = q_lc.trim();
    if q.is_empty() { return Some(0); }
    let mut best = 0i32;
    if note_lc.contains(q) {
        best = best.max(100 + if note_lc.starts_with(q) { 20 } else { 0 });
    }
    if path_lc.contains(q) {
        best = best.max(80 + if path_lc.starts_with(q) { 10 } else { 0 });
    }
    let q_alpha = !q.is_empty() && q.chars().all(|c| c.is_ascii_alphabetic());
    if q_alpha {
        if !py_note.is_empty() && py_note.contains(q) {
            best = best.max(65 + if py_note.starts_with(q) { 10 } else { 0 });
        }
        if !py_path.is_empty() && py_path.contains(q) {
            best = best.max(55);
        }
    }
    if best == 0 && q.chars().count() >= 2 {
        if is_subsequence(q, note_lc) { best = 35; }
        else if is_subsequence(q, path_lc) { best = 30; }
        else if q_alpha && is_subsequence(q, py_note) { best = 25; }
        else if q_alpha && is_subsequence(q, py_path) { best = 20; }
    }
    if best > 0 { Some(best) } else { None }
}

/// 纯过滤（保留旧有字面语义，供性能基准与老测试对照）
pub fn filter_note_items(items: &[NoteItem], query: &str, tag: &str, limit: usize) -> Vec<NoteItem> {
    let q = query.trim().to_lowercase();
    let t = tag.trim().trim_start_matches('#').to_lowercase();
    let mut out = Vec::new();
    for it in items {
        if !t.is_empty() {
            let has = extract_tags(&it.note).iter().any(|x| x.to_lowercase() == t);
            if !has { continue; }
        }
        if !q.is_empty() {
            let in_note = it.note.to_lowercase().contains(&q);
            let in_path = if in_note { true } else { it.path.to_lowercase().contains(&q) };
            if !in_note && !in_path { continue; }
        }
        out.push(it.clone());
        if out.len() >= limit { break; }
    }
    out
}

