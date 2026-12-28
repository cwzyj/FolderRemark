use std::{collections::{HashMap, HashSet}, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering}, Arc, Mutex, OnceLock}, time::Duration};
use crate::{config::{cfg_bin_get, cfg_bin_set}, consts::WM_APP_INDEX_DONE};
use crate::ini::{dir_is_valid, get_folder_note};
use crate::noteindex::{BinReader, epoch_secs_now, note_norm_path, note_path_key, undo_log_snapshot};
use crate::win32::{GetDriveTypeW, GetLogicalDrives, HWND, PostMessageW, wide};

// =========================================================================
// 6. 已知备注目录登记 + 全局内存索引（后台线程扫描，UI 只读内存快照）
// =========================================================================

pub fn encode_paths(paths: &[String]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + paths.len() * 32);
    out.extend_from_slice(b"FRK1");
    out.extend_from_slice(&(paths.len() as u32).to_le_bytes());
    for p in paths {
        let b = p.as_bytes();
        let n = b.len().min(2048);
        out.extend_from_slice(&(n as u32).to_le_bytes());
        out.extend_from_slice(&b[..n]);
    }
    out
}

pub fn decode_paths(data: &[u8]) -> Vec<String> {
    let mut r = BinReader::new(data);
    if r.take(4) != Some(&b"FRK1"[..]) { return Vec::new(); }
    let n = match r.u32() { Some(n) if n <= 20_000 => n as usize, _ => return Vec::new() };
    let mut out = Vec::new();
    for _ in 0..n {
        match r.str(2048) {
            Some(s) if !s.trim().is_empty() => out.push(s),
            _ => break,
        }
    }
    out
}

pub static KNOWN_CACHE: OnceLock<Mutex<Option<Vec<String>>>> = OnceLock::new();
pub static KNOWN_GEN: AtomicU64 = AtomicU64::new(1);
pub fn known_generation() -> u64 { KNOWN_GEN.load(Ordering::Relaxed) }

pub fn known_paths_snapshot() -> Vec<String> {
    let cell = KNOWN_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = cell.lock() {
        if g.is_none() {
            *g = Some(decode_paths(&cfg_bin_get("KnownPathsBin").unwrap_or_default()));
        }
        return g.clone().unwrap_or_default();
    }
    Vec::new()
}

pub fn add_known_paths_batch(paths: &[String]) {
    let existing = known_paths_snapshot();
    let mut seen: HashSet<String> = existing.iter().map(|p| note_path_key(p)).collect();
    let mut merged = existing;
    for p in paths {
        let np = note_norm_path(p);
        if np.is_empty() { continue; }
        let k = note_path_key(&np);
        if seen.insert(k) {
            merged.push(np);
        }
    }
    if merged.len() > 4000 {
        merged = merged.split_off(merged.len() - 4000);
    }
    let _ = cfg_bin_set("KnownPathsBin", &encode_paths(&merged));
    if let Some(cell) = KNOWN_CACHE.get() {
        if let Ok(mut g) = cell.lock() { *g = Some(merged); }
    }
    KNOWN_GEN.fetch_add(1, Ordering::Relaxed);
}

#[derive(Clone, Debug, PartialEq)]
pub struct NoteItem {
    pub path: String,
    pub note: String,
}

pub static NOTE_INDEX: OnceLock<Mutex<std::sync::Arc<Vec<NoteItem>>>> = OnceLock::new();
pub static INDEX_SCANNING: AtomicBool = AtomicBool::new(false);
pub static INDEX_GEN: AtomicU64 = AtomicU64::new(0);
pub fn index_generation() -> u64 { INDEX_GEN.load(Ordering::Relaxed) }
pub static INDEX_LAST_MS: AtomicU64 = AtomicU64::new(0);
pub static INDEX_LAST_COUNT: AtomicUsize = AtomicUsize::new(0);

pub fn index_cell() -> &'static Mutex<std::sync::Arc<Vec<NoteItem>>> {
    NOTE_INDEX.get_or_init(|| Mutex::new(std::sync::Arc::new(Vec::new())))
}

/// 返回只读索引快照 Arc：未修改索引期间重复获取成本接近 0，不再每次深拷贝上万条 String
pub fn index_notes_snapshot() -> std::sync::Arc<Vec<NoteItem>> {
    index_cell().lock().map(|v| v.clone()).unwrap_or_else(|_| std::sync::Arc::new(Vec::new()))
}

pub fn index_upsert_note(path: &str, note: &str) {
    let p = note_norm_path(path);
    let k = note_path_key(&p);
    if let Ok(mut v) = index_cell().lock() {
        INDEX_GEN.fetch_add(1, Ordering::Relaxed);
        let list = std::sync::Arc::make_mut(&mut *v);
        if note.trim().is_empty() {
            list.retain(|it| note_path_key(&it.path) != k);
        } else if let Some(it) = list.iter_mut().find(|it| note_path_key(&it.path) == k) {
            it.note = note.to_string();
        } else {
            list.push(NoteItem { path: p, note: note.to_string() });
            list.sort_by_key(|it| note_path_key(&it.path));
        }
    }
}

pub fn should_skip_scan_dir(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    matches!(low.as_str(),
        "windows" | "program files" | "program files (x86)" | "programdata" | "$recycle.bin"
        | "system volume information" | "recovery" | "boot" | "appdata" | "node_modules"
        | ".git" | "target" | "documents and settings" | "perflogs")
        || name.starts_with('.')
        || name.starts_with('$')
}

pub fn collect_subdirs_bounded(root: &str, max_depth: u32, budget: &mut usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack: Vec<(String, u32)> = vec![(root.to_string(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if *budget == 0 { break; }
        *budget -= 1;
        let rd = match std::fs::read_dir(&dir) { Ok(r) => r, Err(_) => continue };
        for ent in rd {
            let ent = match ent { Ok(e) => e, Err(_) => continue };
            let ft = match ent.file_type() { Ok(t) => t, Err(_) => continue };
            if !ft.is_dir() || ft.is_symlink() { continue; }
            let name = ent.file_name().to_string_lossy().into_owned();
            if should_skip_scan_dir(&name) { continue; }
            let sub = ent.path().to_string_lossy().into_owned();
            out.push(sub.clone());
            if depth + 1 < max_depth {
                stack.push((sub, depth + 1));
            }
            if *budget == 0 { break; }
        }
    }
    out
}

pub fn build_scan_candidates(include_common_roots: bool) -> Vec<String> {
    let mut map: HashMap<String, String> = HashMap::new();
    let mut push = |p: &str| {
        let np = note_norm_path(p);
        if !np.is_empty() { map.entry(note_path_key(&np)).or_insert(np); }
    };
    for p in known_paths_snapshot() { push(&p); }
    for e in undo_log_snapshot() { push(&e.dir); }
    if include_common_roots {
        let mut roots: Vec<String> = Vec::new();
        if let Ok(up) = std::env::var("USERPROFILE") {
            roots.push(format!("{}\\Desktop", up));
            roots.push(format!("{}\\OneDrive\\Desktop", up));
            roots.push(format!("{}\\Documents", up));
        }
        let mask = unsafe { GetLogicalDrives() };
        for i in 2..26u32 { // 跳过 A:/B: 软盘位
            if (mask & (1 << i)) != 0 {
                let drive = format!("{}:\\", (b'A' + i as u8) as char);
                let w = wide(&drive);
                let dt = unsafe { GetDriveTypeW(w.as_ptr()) };
                if dt == 3 { // DRIVE_FIXED 本地固定盘
                    roots.push(drive);
                }
            }
        }
        let mut budget = 6000usize;
        for r in roots {
            if budget == 0 { break; }
            if dir_is_valid(&r) {
                for d in collect_subdirs_bounded(&r, 2, &mut budget) {
                    push(&d);
                }
            }
        }
    }
    let mut v: Vec<String> = map.into_values().collect();
    v.sort();
    v
}

pub fn run_index_scan(include_common_roots: bool) -> usize {
    let candidates = build_scan_candidates(include_common_roots);
    let total = candidates.len();
    INDEX_LAST_COUNT.store(total, Ordering::Relaxed);
    if total == 0 {
        if let Ok(mut v) = index_cell().lock() {
        INDEX_GEN.fetch_add(1, Ordering::Relaxed); std::sync::Arc::make_mut(&mut *v).clear(); }
        return 0;
    }
    let paths = Arc::new(candidates);
    let next = Arc::new(AtomicUsize::new(0));
    let found = Arc::new(Mutex::new(Vec::<NoteItem>::new()));
    std::thread::scope(|s| {
        for _ in 0..8 {
            let paths = Arc::clone(&paths);
            let next = Arc::clone(&next);
            let found = Arc::clone(&found);
            s.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= paths.len() { break; }
                let d = &paths[i];
                let n = get_folder_note(d);
                if !n.trim().is_empty() {
                    if let Ok(mut f) = found.lock() {
                        f.push(NoteItem { path: d.clone(), note: n });
                    }
                }
            });
        }
    });
    let mut items = found.lock().map(|v| v.clone()).unwrap_or_default();
    items.sort_by_key(|it| note_path_key(&it.path));
    let n = items.len();
    // 把新发现带备注的路径也记入 KnownPaths，下次启动索引更快更全
    let all_found_paths: Vec<String> = items.iter().map(|it| it.path.clone()).collect();
    add_known_paths_batch(&all_found_paths);
    if let Ok(mut v) = index_cell().lock() {
        INDEX_GEN.fetch_add(1, Ordering::Relaxed);
        *v = std::sync::Arc::new(items);
    }
    INDEX_LAST_MS.store(epoch_secs_now(), Ordering::Relaxed);
    n
}

/// 后台异步刷新索引；main_hwnd_addr 为 0 表示不发送完成通知（如 CLI/MCP 子进程同步等待）
pub fn refresh_note_index_async(main_hwnd_addr: usize, include_common_roots: bool) -> bool {
    if INDEX_SCANNING.swap(true, Ordering::SeqCst) {
        return false;
    }
    std::thread::spawn(move || {
        let _ = run_index_scan(include_common_roots);
        INDEX_SCANNING.store(false, Ordering::SeqCst);
        if main_hwnd_addr != 0 {
            unsafe { PostMessageW(main_hwnd_addr as HWND, WM_APP_INDEX_DONE, 0, 0); }
        }
    });
    true
}

/// 同步刷新索引（供 MCP 无 UI 子进程调用），返回耗时与条数
pub fn refresh_note_index_sync(include_common_roots: bool) -> usize {
    if INDEX_SCANNING.swap(true, Ordering::SeqCst) {
        // 已有后台扫描在跑：简单等待最多 5 秒结束
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if !INDEX_SCANNING.load(Ordering::SeqCst) { break; }
        }
        return index_notes_snapshot().len();
    }
    let n = run_index_scan(include_common_roots);
    INDEX_SCANNING.store(false, Ordering::SeqCst);
    n
}

/// 零堆分配的大小写无关子串匹配：与 hay.to_lowercase().contains(needle_lower) 语义等价
pub fn contains_ci(hay: &str, needle_lower: &str, needle_chars: &[char]) -> bool {
    if needle_chars.is_empty() { return true; }
    if needle_lower.len() > hay.len() { return false; }
    if hay.is_ascii() {
        if !needle_lower.is_ascii() { return false; }
        let nb = needle_lower.as_bytes();
        return hay.as_bytes().windows(nb.len()).any(|w| w.eq_ignore_ascii_case(nb));
    }
    // 含中文/非 ASCII：逐起始字符位置做流式 lowercase 字符比对（char::to_lowercase 逐字符无上下文，与整串小写化等价），零分配
    for (idx, _) in hay.char_indices() {
        let mut stream = hay[idx..].chars().flat_map(|ch| ch.to_lowercase());
        let mut ok = true;
        for &nc in needle_chars {
            if stream.next() != Some(nc) { ok = false; break; }
        }
        if ok { return true; }
    }
    false
}

