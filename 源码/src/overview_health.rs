//! 备注体检后台快照：所有磁盘/网络路径探测都在 worker 线程完成，UI 线程只读不可变 Arc 快照。
//! 远程盘符/UNC 路径跳过磁盘 stat，避免离线网络共享阻塞界面。

use crate::consts::WM_APP_HEALTH_DONE;
use crate::ini::dir_is_valid;
use crate::noteindex::{
    extract_links, extract_tags, index_generation, index_notes_snapshot, note_core_key, note_expand_env,
    note_is_shell_empty, note_path_key, notes_duplicate_or_similar, snapshot_generation, stale_info_for, NoteItem,
};
use crate::win32::{GetDriveTypeW, HWND, PostMessageW, wide};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

pub type HealthMap = Arc<HashMap<String, String>>;

struct HealthCell {
    map_key: (u64, u64),
    map: HealthMap,
    running: Option<(u64, u64)>,
    generation: u64,
    epoch: u64,
    hwnd: usize,
}

static HEALTH: OnceLock<Mutex<HealthCell>> = OnceLock::new();

fn cell() -> &'static Mutex<HealthCell> {
    HEALTH.get_or_init(|| Mutex::new(HealthCell {
        map_key: (u64::MAX, u64::MAX),
        map: Arc::new(HashMap::new()),
        running: None,
        generation: 0,
        epoch: 0,
        hwnd: 0,
    }))
}

fn current_key() -> (u64, u64) { (index_generation(), snapshot_generation()) }

/// UI 线程快速读取：缓存命中直接返回；缺失时只投递后台任务并返回上一份快照（不阻塞、不做任何磁盘 I/O）。
pub fn overview_health_map(hwnd: HWND) -> HealthMap {
    let key = current_key();
    let Ok(mut g) = cell().lock() else { return Arc::new(HashMap::new()); };
    if !hwnd.is_null() { g.hwnd = hwnd as usize; }
    if g.map_key == key { return g.map.clone(); }
    let prev = g.map.clone();
    if g.running.is_none() {
        g.running = Some(key);
        let epoch = g.epoch;
        let spawned = std::thread::Builder::new()
            .name("fr-health".to_string())
            .spawn(move || run_health_job(key, epoch));
        if spawned.is_err() { g.running = None; }
    }
    prev
}

/// 当前索引代次的体检快照是否已就绪。
pub fn overview_health_ready() -> bool {
    let key = current_key();
    cell().lock().map(|g| g.map_key == key).unwrap_or(false)
}

/// 体检快照完成次数（用于总览筛选缓存失效）。
pub fn overview_health_generation() -> u64 {
    cell().lock().map(|g| g.generation).unwrap_or(0)
}

/// 隐藏到托盘时释放体检快照并作废仍在运行的旧任务结果。
pub fn trim_health_cache() {
    if let Ok(mut g) = cell().lock() {
        g.map_key = (u64::MAX, u64::MAX);
        g.map = Arc::new(HashMap::new());
        g.running = None;
        g.epoch = g.epoch.wrapping_add(1);
    }
}

fn run_health_job(key: (u64, u64), epoch: u64) {
    let all = index_notes_snapshot();
    let out = compute_health_map(&all);
    let mut notify_hwnd: HWND = std::ptr::null_mut();
    if let Ok(mut g) = cell().lock() {
        if g.epoch == epoch {
            g.map_key = key;
            g.map = Arc::new(out);
            g.generation = g.generation.wrapping_add(1);
            if g.running == Some(key) { g.running = None; }
            notify_hwnd = g.hwnd as HWND;
        } else if g.running == Some(key) {
            g.running = None;
        }
    }
    if !notify_hwnd.is_null() {
        unsafe { PostMessageW(notify_hwnd, WM_APP_HEALTH_DONE, 0, 0); }
    }
}

/// UNC 或映射的远程盘符属于慢路径，体检时跳过磁盘 stat，防止离线共享拖慢后台线程。
pub fn is_slow_path(path: &str) -> bool {
    if path.starts_with("\\\\") || path.starts_with("//") { return true; }
    let b = path.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        let root = format!("{}:\\", b[0] as char);
        let w = wide(&root);
        return unsafe { GetDriveTypeW(w.as_ptr()) == 4 /*DRIVE_REMOTE*/ };
    }
    false
}

fn compute_health_map(all: &[NoteItem]) -> HashMap<String, String> {
    let mut tag_counts: HashMap<String, usize> = HashMap::new();
    let mut cores: Vec<String> = Vec::with_capacity(all.len());
    let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, it) in all.iter().enumerate() {
        for t in extract_tags(&it.note) { *tag_counts.entry(t.to_lowercase()).or_insert(0) += 1; }
        let ck = note_core_key(&it.note);
        let bk: String = if ck.len() >= 2 { ck.chars().take(2).collect() } else { ck.clone() };
        if !ck.is_empty() { buckets.entry(bk).or_default().push(i); }
        cores.push(ck);
    }
    let mut dup_flags: HashSet<usize> = HashSet::new();
    for idxs in buckets.values() {
        if idxs.len() > 120 { continue; }
        let mut pairs = 0usize;
        'outer: for a in 0..idxs.len() {
            for b in (a + 1)..idxs.len() {
                let (ia, ib) = (idxs[a], idxs[b]);
                if cores[ia] == cores[ib] || notes_duplicate_or_similar(&all[ia].note, &all[ib].note) {
                    dup_flags.insert(ia);
                    dup_flags.insert(ib);
                }
                pairs += 1;
                if pairs >= 2500 { break 'outer; }
            }
        }
    }
    let mut out: HashMap<String, String> = HashMap::new();
    for (i, it) in all.iter().enumerate() {
        let slow = is_slow_path(&it.path);
        let mut issues: Vec<&'static str> = Vec::new();
        if !slow && stale_info_for(&it.path).is_some() { issues.push("可能过时"); }
        let dead_link = !slow && extract_links(&it.note).iter().any(|raw| {
            let ex = note_expand_env(raw);
            !ex.trim().is_empty() && !dir_is_valid(&ex)
        });
        if dead_link { issues.push("失效链接"); }
        if note_is_shell_empty(&it.note) { issues.push("空壳备注"); }
        if dup_flags.contains(&i) { issues.push("重复/相似"); }
        let has_orphan = extract_tags(&it.note).iter().any(|t| tag_counts.get(&t.to_lowercase()).copied().unwrap_or(0) <= 1);
        if has_orphan { issues.push("孤立标签"); }
        if !issues.is_empty() {
            let msg = issues.iter().take(2).cloned().collect::<Vec<_>>().join(" · ");
            out.insert(note_path_key(&it.path), msg);
        }
    }
    out
}