// 悬停线程的 desktop.ini 变更戳与备注缓存（含无分配同步刷新），从 02_note_state_edit.rs 拆出以保持单文件 <=300 行。
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FileAttrData {
    pub attrs: u32,
    pub ctime: [u32; 2],
    pub atime: [u32; 2],
    pub wtime: [u32; 2],
    pub size_hi: u32,
    pub size_lo: u32,
}

/// desktop.ini 变更戳：0 表示文件不存在，非 0 为修改时间/大小组合哈希。
pub fn folder_note_stamp(folder: &str) -> u64 {
    let p = wide(&ini_path(folder));
    let mut d = FileAttrData { attrs: 0, ctime: [0; 2], atime: [0; 2], wtime: [0; 2], size_hi: 0, size_lo: 0 };
    unsafe {
        if GetFileAttributesExW(p.as_ptr(), 0, &mut d as *mut FileAttrData as *mut c_void) == 0 {
            return 0;
        }
    }
    let mt = ((d.wtime[1] as u64) << 32) | (d.wtime[0] as u64);
    (mt ^ (d.size_lo as u64).rotate_left(23)) | 1
}

/// 与 folder_note_cached 同源，但缓存命中和未变化时不分配/不克隆字符串，直接同步到调用方当前备注。
pub fn folder_note_sync(folder: &str, cache: &mut HoverCache, out: &mut Option<String>) {
    let fresh = matches!(cache.note_cache.get(folder), Some((_, checked, _)) if checked.elapsed() < Duration::from_secs(1));
    if fresh {
        if let Some((_, _, n)) = cache.note_cache.get(folder) {
            let want = if n.is_empty() { None } else { Some(n.as_str()) };
            if out.as_deref() != want { *out = want.map(str::to_owned); }
            return;
        }
    }
    let stamp = folder_note_stamp(folder);
    if let Some((old_stamp, checked, n)) = cache.note_cache.get_mut(folder) {
        if *old_stamp == stamp {
            *checked = Instant::now();
            let want = if n.is_empty() { None } else { Some(n.as_str()) };
            if out.as_deref() != want { *out = want.map(str::to_owned); }
            return;
        }
    }
    let note = if stamp == 0 { String::new() } else { get_folder_note(folder) };
    let want = if note.is_empty() { None } else { Some(note.as_str()) };
    if out.as_deref() != want { *out = want.map(str::to_owned); }
    cache.note_cache.insert(folder.to_string(), (stamp, Instant::now(), note));
    if cache.note_cache.len() > 512 { cache.note_cache.clear(); }
}

pub fn folder_note_cached(folder: &str, cache: &mut HoverCache) -> Option<String> {
    // 1 秒内的纯内存命中：零 syscall、零文件读取
    if let Some((_, checked, n)) = cache.note_cache.get(folder) {
        if checked.elapsed() < Duration::from_secs(1) {
            return if n.is_empty() { None } else { Some(n.clone()) };
        }
    }
    let stamp = folder_note_stamp(folder);
    if let Some((old_stamp, checked, n)) = cache.note_cache.get_mut(folder) {
        if *old_stamp == stamp {
            *checked = Instant::now();
            return if n.is_empty() { None } else { Some(n.clone()) };
        }
    }
    let note = if stamp == 0 { String::new() } else { get_folder_note(folder) };
    cache.note_cache.insert(folder.to_string(), (stamp, Instant::now(), note.clone()));
    if cache.note_cache.len() > 512 {
        cache.note_cache.clear();
    }
    if note.is_empty() { None } else { Some(note) }
}
