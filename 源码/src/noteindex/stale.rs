use crate::config::{cfg_bin_get, cfg_bin_set};
use crate::noteindex::{folder_top_count, note_path_key};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

// =========================================================================
// 4. 备注可能过时提醒（写入时顶层条目数快照 vs 当前条目数）
// =========================================================================

/// 纯判断：与写入基准相比，增删变化 >= 8 项且达到基准规模的约 1/3（小目录则至少变化 >= 12 项）才提醒，避免频繁打扰
pub fn is_stale_counts(base: u32, cur: u32) -> bool {
    let diff = base.abs_diff(cur);
    diff >= 8 && diff.saturating_mul(3) >= base.max(12)
}

pub fn encode_snapshots(map: &[(String, u32)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + map.len() * 24);
    out.extend_from_slice(b"FRS1");
    out.extend_from_slice(&(map.len() as u32).to_le_bytes());
    for (p, c) in map {
        let b = p.as_bytes();
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(b);
        out.extend_from_slice(&c.to_le_bytes());
    }
    out
}

pub struct BinReader<'a> { b: &'a [u8], p: usize }
impl<'a> BinReader<'a> {
    pub(super) fn new(b: &'a [u8]) -> Self { Self { b, p: 0 } }
    pub(super) fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.p.checked_add(n)?;
        if end > self.b.len() { return None; }
        let s = &self.b[self.p..end];
        self.p = end;
        Some(s)
    }
    pub(super) fn u32(&mut self) -> Option<u32> { let s = self.take(4)?; Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]])) }
    pub(super) fn u64(&mut self) -> Option<u64> { let s = self.take(8)?; let mut a = [0u8; 8]; a.copy_from_slice(s); Some(u64::from_le_bytes(a)) }
    pub(super) fn str(&mut self, max: usize) -> Option<String> {
        let n = self.u32()? as usize;
        if n > max { return None; }
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
}

pub fn decode_snapshots(data: &[u8]) -> Vec<(String, u32)> {
    let mut r = BinReader::new(data);
    if r.take(4) != Some(&b"FRS1"[..]) { return Vec::new(); }
    let n = match r.u32() { Some(n) if n <= 10_000 => n as usize, _ => return Vec::new() };
    let mut out = Vec::new();
    for _ in 0..n {
        match (r.str(2048), r.u32()) {
            (Some(p), Some(c)) => out.push((p, c)),
            _ => break,
        }
    }
    out
}

pub static SNAP_CACHE: OnceLock<Mutex<Vec<(String, u32)>>> = OnceLock::new();
pub static SNAP_LOADED: AtomicBool = AtomicBool::new(false);

pub fn snap_vec() -> &'static Mutex<Vec<(String, u32)>> {
    SNAP_LOADED.store(true, Ordering::Relaxed);
    SNAP_CACHE.get_or_init(|| Mutex::new(decode_snapshots(&cfg_bin_get("SnapshotsBin").unwrap_or_default())))
}


pub fn snapshots_save(v: &[(String, u32)]) {
    let clean: Vec<(String, u32)> = v.iter().map(|(k, c)| (note_path_key(k), *c)).collect();
    let _ = cfg_bin_set("SnapshotsBin", &encode_snapshots(&clean));
}

pub fn snapshot_set_dir(dir: &str) {
    let key = note_path_key(dir);
    if key.is_empty() { return; }
    let cur = folder_top_count(dir);
    let cell = snap_vec();
    if let Ok(mut v) = cell.lock() {
        let mut list = v.clone();
        if let Some(e) = list.iter_mut().find(|(k, _)| k == &key) {
            e.1 = cur;
        } else {
            if list.len() >= 3000 { list.remove(0); }
            list.push((key, cur));
        }
        snapshots_save(&list);
        *v = list;
        SNAP_VER.fetch_add(1, Ordering::Relaxed);
    }
}

pub static SNAP_VER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
pub fn snapshot_generation() -> u64 { SNAP_VER.load(Ordering::Relaxed) }
pub type SnapMapCache = OnceLock<Mutex<(u64, std::sync::Arc<HashMap<String, u32>>)>>;
pub static SNAP_MAP_CACHE: SnapMapCache = OnceLock::new();

pub fn snapshot_base_for(key: &str) -> Option<u32> {
    let ver = SNAP_VER.load(Ordering::Relaxed);
    let cell = SNAP_MAP_CACHE.get_or_init(|| Mutex::new((0, std::sync::Arc::new(HashMap::new()))));
    if let Ok(g) = cell.lock() {
        if g.0 == ver { return g.1.get(key).copied(); }
    }
    let map: HashMap<String, u32> = snap_vec().lock().map(|v| v.iter().cloned().collect()).unwrap_or_default();
    let arc = std::sync::Arc::new(map);
    let out = arc.get(key).copied();
    if let Ok(mut g) = cell.lock() { *g = (ver, arc); }
    out
}

/// 返回 (写入时条目数, 当前条目数)；先用 O(1) 哈希判断有无快照基准，有才读（带缓存的）当前目录条目数，避免无快照目录白扫盘
pub fn stale_info_for(dir: &str) -> Option<(u32, u32)> {
    let key = note_path_key(dir);
    let base = snapshot_base_for(&key)?;
    let cur = folder_top_count(dir);
    if is_stale_counts(base, cur) { Some((base, cur)) } else { None }
}


