use crate::noteindex::{mono_ms, note_path_key};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

// =========================================================================
// 3. 实时目录统计（有界递归 + 15 秒内存缓存；不占备注 512 字）
// =========================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FolderStats {
    pub files: u64,
    pub dirs: u64,
    pub bytes: u64,
    pub truncated: bool,
}

pub fn compute_folder_stats(dir: &str, max_depth: u32, max_items: usize) -> FolderStats {
    let mut st = FolderStats { files: 0, dirs: 0, bytes: 0, truncated: false };
    let mut stack: Vec<(String, u32)> = vec![(dir.to_string(), 0)];
    let mut visited = 0usize;
    while let Some((cur, depth)) = stack.pop() {
        if visited >= max_items {
            st.truncated = true;
            break;
        }
        let rd = match std::fs::read_dir(&cur) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for ent in rd {
            let ent = match ent { Ok(e) => e, Err(_) => continue };
            visited += 1;
            if visited > max_items {
                st.truncated = true;
                break;
            }
            // desktop.ini 本身不计入业务文件数？资源管理器里隐藏不可见，这里排除它更贴近用户感知
            let name = ent.file_name();
            if name.to_string_lossy().eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let ft = match ent.file_type() { Ok(t) => t, Err(_) => continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                st.dirs += 1;
                if depth < max_depth {
                    stack.push((ent.path().to_string_lossy().into_owned(), depth + 1));
                } else {
                    st.truncated = true;
                }
            } else if ft.is_file() {
                st.files += 1;
                if let Ok(md) = ent.metadata() {
                    st.bytes = st.bytes.saturating_add(md.len());
                }
            }
        }
    }
    st
}

pub static STATS_CACHE: OnceLock<Mutex<HashMap<String, (u64, FolderStats)>>> = OnceLock::new();

pub fn folder_stats_cached(dir: &str) -> FolderStats {
    let key = note_path_key(dir);
    let now = mono_ms();
    let cell = STATS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut m) = cell.lock() {
        if let Some(&(t, s)) = m.get(&key) {
            if now.saturating_sub(t) < 15_000 {
                return s;
            }
        }
        let s = compute_folder_stats(dir, 3, 3000);
        if m.len() > 512 {
            m.clear();
        }
        m.insert(key, (now, s));
        return s;
    }
    compute_folder_stats(dir, 3, 3000)
}

pub fn folder_stats_clear(dir: &str) {
    let key = note_path_key(dir);
    if let Some(cell) = STATS_CACHE.get() {
        if let Ok(mut m) = cell.lock() {
            m.remove(&key);
        }
    }
    if let Some(cell) = TOP_COUNT_CACHE.get() {
        if let Ok(mut m) = cell.lock() { m.remove(&key); }
    }
}

pub static TOP_COUNT_CACHE: OnceLock<Mutex<HashMap<String, (u64, u32)>>> = OnceLock::new();

/// 目录顶层条目计数：带 5 秒内存缓存，避免列表/卡片每帧每行都同步 read_dir 扫盘
pub fn folder_top_count(dir: &str) -> u32 {
    let key = note_path_key(dir);
    let now = mono_ms();
    const TTL: u64 = 5000;
    let cell = TOP_COUNT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(m) = cell.lock() {
        if let Some((ts, c)) = m.get(&key) {
            if now.saturating_sub(*ts) < TTL { return *c; }
        }
    }
    let cur = std::fs::read_dir(dir).map(|r| r.count() as u32).unwrap_or(0);
    if let Ok(mut m) = cell.lock() {
        if m.len() >= 2048 {
            m.retain(|_, (ts, _)| now.saturating_sub(*ts) < TTL);
            if m.len() >= 2048 { m.clear(); }
        }
        m.insert(key, (now, cur));
    }
    cur
}

pub fn format_bytes_compact(b: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    if b >= (GB as u64) {
        format!("{:.1} GB", b as f64 / GB)
    } else if b >= (MB as u64) {
        format!("{:.1} MB", b as f64 / MB)
    } else if b >= (KB as u64) {
        format!("{:.0} KB", (b as f64 / KB).max(1.0))
    } else {
        format!("{} B", b)
    }
}

