static NOTE_CACHE: OnceLock<Mutex<HashMap<String, NoteEntry>>> = OnceLock::new();

fn parse_note(text: &str) -> Option<String> {
    let mut in_sec = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_sec = line[1..line.len() - 1].trim().eq_ignore_ascii_case(".shellclassinfo");
            continue;
        }
        if !in_sec || line.starts_with(';') { continue; }
        if let Some(eq) = line.find('=') {
            if line[..eq].trim().eq_ignore_ascii_case("infotip") {
                let note = line[eq + 1..].split_whitespace().collect::<Vec<_>>().join(" ");
                if note.is_empty() || note.starts_with('@') { return None; }
                return Some(note);
            }
        }
    }
    None
}

fn decode_ini(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    if b.len() >= 3 && b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&b[3..]).into_owned();
    }
    if let Ok(s) = std::str::from_utf8(b) { return s.to_string(); }
    // GBK (CP936) 兜底，调用系统 MultiByteToWideChar
    unsafe {
        let n = MultiByteToWideChar(936, 0, b.as_ptr(), b.len() as i32, ptr::null_mut(), 0);
        if n > 0 {
            let mut buf = vec![0u16; n as usize];
            let m = MultiByteToWideChar(936, 0, b.as_ptr(), b.len() as i32, buf.as_mut_ptr(), n);
            if m > 0 { return String::from_utf16_lossy(&buf[..m as usize]); }
        }
    }
    String::from_utf8_lossy(b).into_owned()
}

fn folder_note(folder: &str) -> Option<String> {
    if folder.is_empty() { return None; }
    let ini = format!("{}\\desktop.ini", folder.trim_end_matches('\\'));
    let now = Instant::now();
    let cache = NOTE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    {
        let c = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ent) = c.get(folder) {
            if ent.0.elapsed().as_secs() < NOTE_TTL_SECS {
                return ent.2.clone();
            }
        }
    }
    let meta = std::fs::metadata(&ini).ok();
    let stamp: Option<(u64, u64)> = match &meta {
        Some(m) if m.is_file() => {
            let mt = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0);
            Some((mt, m.len()))
        }
        _ => None,
    };
    if stamp.is_some() {
        let c = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ent) = c.get(folder) {
            if ent.1 == stamp { return ent.2.clone(); }
        }
    }
    let mut note: Option<String> = None;
    if let Some((_, sz)) = stamp {
        if sz <= 65536 {
            if let Ok(bytes) = std::fs::read(&ini) {
                note = parse_note(&decode_ini(&bytes));
            }
        }
    }
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    if c.len() > 2048 { c.clear(); }
    c.insert(folder.to_string(), (now, stamp, note.clone()));
    note
}

// ---------------- 列表路径解析（目录 mtime 缓存 O(1) 精确匹配） ----------------
static DIR_CACHE: OnceLock<Mutex<HashMap<String, (u64, std::sync::Arc<HashMap<String, String>>)>>> = OnceLock::new();
static RESOLVE_CACHE: OnceLock<Mutex<HashMap<(Vec<String>, String), (Instant, Option<String>)>>> = OnceLock::new();

fn dir_entries_map(base: &str) -> std::sync::Arc<HashMap<String, String>> {
    let stamp = std::fs::metadata(base).ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64).unwrap_or(0);
    let cache = DIR_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    {
        let c = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((st, mp)) = c.get(base) {
            if *st == stamp { return mp.clone(); }
        }
    }
    let mut mp = HashMap::new();
    if let Ok(rd) = std::fs::read_dir(base) {
        for ent in rd.flatten() {
            let is_dir = ent.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if !is_dir { continue; }
            let name = ent.file_name().to_string_lossy().into_owned();
            let path = ent.path().to_string_lossy().into_owned();
            mp.insert(name, path);
        }
    }
    let arc = std::sync::Arc::new(mp);
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    if c.len() > 128 { c.clear(); }
    c.insert(base.to_string(), (stamp, arc.clone()));
    arc
}

fn candidates(label: &str) -> Vec<&str> {
    let mut out = vec![label];
    for sep in [", ", "，", " (", "（"] {
        if let Some(i) = label.find(sep) {
            if i > 0 { out.push(&label[..i]); }
        }
    }
    out
}

fn resolve_folder(name: &str, hwnd: usize) -> Option<String> {
    if name.is_empty() { return None; }
    let paths = get_paths(hwnd);
    if paths.is_empty() { return None; }
    let key = (paths.clone(), name.to_string());
    let cache = RESOLVE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    {
        let c = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((t, r)) = c.get(&key) {
            let ttl = if r.is_some() { Duration::from_secs(5) } else { Duration::from_millis(120) };
            if t.elapsed() < ttl { return r.clone(); }
        }
    }
    let mut result: Option<String> = None;
    let cands = candidates(name);
    for base in &paths {
        let mp = dir_entries_map(base);
        if mp.is_empty() { continue; }
        for c in &cands {
            if let Some(p) = mp.get(*c) { result = Some(p.clone()); break; }
        }
        if result.is_some() { break; }
        let mut best_len = 0usize;
        for (nm, p) in mp.iter() {
            if nm.len() <= best_len { continue; }
            for c in &cands {
                if let Some(rest) = c.strip_prefix(nm.as_str()) {
                    if rest.starts_with(',') || rest.starts_with('，') || rest.starts_with(" (") || rest.starts_with("（") || rest.starts_with(' ') {
                        best_len = nm.len();
                        result = Some(p.clone());
                        break;
                    }
                }
            }
        }
        if result.is_some() { break; }
        for pat in ["…", "..."] {
            if let Some(idx) = name.find(pat) {
                if idx >= 3 {
                    let pref = &name[..idx];
                    let mut found: Option<&String> = None;
                    let mut cnt = 0;
                    for (nm, p) in mp.iter() {
                        if nm.starts_with(pref) { cnt += 1; found = Some(p); }
                    }
                    if cnt == 1 { result = found.cloned(); }
                }
            }
        }
        if result.is_some() { break; }
    }
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    if c.len() > 512 { c.clear(); }
    c.insert(key, (Instant::now(), result.clone()));
    result
}

// ---------------- 侧边栏路径解析 ----------------
fn known_localized(b: &str) -> &'static [&'static str] {
    match b {
        "desktop" => &["桌面"], "downloads" => &["下载"], "documents" => &["文档"],
        "pictures" => &["图片"], "music" => &["音乐"], "videos" => &["视频"],
        "favorites" => &["收藏夹"], "links" => &["链接"],
        "saved games" | "savedgames" => &["保存的游戏"], "contacts" => &["联系人"],
        "searches" => &["搜索"], "3d objects" => &["3D 对象"],
        _ => &[],
    }
}

struct SideCache { stamp: Option<(u64, u64)>, map: HashMap<String, String>, last_check: Instant }
static SIDE_CACHE: OnceLock<Mutex<SideCache>> = OnceLock::new();

fn side_map() -> HashMap<String, String> {
    let p = format!("{}\\Arke\\settings.json", std::env::var("APPDATA").unwrap_or_default());
    let cache = SIDE_CACHE.get_or_init(|| Mutex::new(SideCache { stamp: None, map: HashMap::new(), last_check: Instant::now() - Duration::from_secs(60) }));
    {
        let c = cache.lock().unwrap_or_else(|e| e.into_inner());
        if !c.map.is_empty() && c.last_check.elapsed().as_secs() < 2 {
            return c.map.clone();
        }
    }
    let meta = std::fs::metadata(&p).ok();
    let stamp = meta.as_ref().map(|m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0)));
    {
        let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
        if !c.map.is_empty() && c.stamp == stamp {
            c.last_check = Instant::now();
            return c.map.clone();
        }
    }
    load_side_map(&p, stamp)
}

fn add_side(m: &mut HashMap<String, String>, label: &str, path: &str) {
    if !label.is_empty() && !path.is_empty() { m.entry(label.to_string()).or_insert_with(|| path.to_string()); }
}

fn load_side_map(p: &str, stamp: Option<(u64, u64)>) -> HashMap<String, String> {
    let text = std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let root = parse_json(text.as_bytes()).unwrap_or(Json::Null);
    let mut m: HashMap<String, String> = HashMap::new();
    let add_place = |m: &mut HashMap<String, String>, path: &str, custom: Option<&str>| {
        let trimmed = path.trim_end_matches(|c| c == '\\' || c == '/');
        let bname = trimmed.rsplit(|c| c == '\\' || c == '/').next().unwrap_or("");
        if let Some(cn) = custom { if !cn.is_empty() { m.entry(cn.to_string()).or_insert_with(|| path.to_string()); } }
        if !bname.is_empty() { m.entry(bname.to_string()).or_insert_with(|| path.to_string()); }
        else if path.len() >= 2 {
            let dl = &path[..2];
            m.entry(format!("本地磁盘 ({})", dl)).or_insert_with(|| path.to_string());
            m.entry(format!("Local Disk ({})", dl)).or_insert_with(|| path.to_string());
            m.entry(dl.to_string()).or_insert_with(|| path.to_string());
        }
    };
    let names = root.get("favorite_names");
    let pnames = root.get("place_names");
    if let Some(arr) = root.get("pinned").and_then(|a| a.as_arr()) {
        for v in arr {
            if let Some(s) = v.as_str() {
                let custom = names.and_then(|o| o.get(s)).and_then(|j| j.as_str())
                    .or_else(|| pnames.and_then(|o| o.get(s)).and_then(|j| j.as_str()));
                add_place(&mut m, s, custom);
            }
        }
    }
    if let Some(arr) = root.get("quick_access_seen").and_then(|a| a.as_arr()) {
        for v in arr {
            if let Some(s) = v.as_str() {
                let trimmed = s.trim_end_matches(|c| c == '\\' || c == '/');
                let bname = trimmed.rsplit(|c| c == '\\' || c == '/').next().unwrap_or("").to_ascii_lowercase();
                for lbl in known_localized(&bname) { add_side(&mut m, lbl, s); }
                add_place(&mut m, s, None);
            }
        }
    }
    if let Ok(prof) = std::env::var("USERPROFILE") {
        let trimmed = prof.trim_end_matches(|c| c == '\\' || c == '/');
        let bname = trimmed.rsplit(|c| c == '\\' || c == '/').next().unwrap_or("");
        add_side(&mut m, bname, &prof);
    }
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) != 0 {
            let l = (b'A' + i as u8) as char;
            m.entry(format!("本地磁盘 ({}:)", l)).or_insert_with(|| format!("{}:\\", l));
            m.entry(format!("Local Disk ({}:)", l)).or_insert_with(|| format!("{}:\\", l));
            m.entry(format!("{}:", l)).or_insert_with(|| format!("{}:\\", l));
        }
    }
    let out = m.clone();
    let cache = SIDE_CACHE.get().unwrap();
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    c.stamp = stamp; c.map = out.clone(); c.last_check = Instant::now();
    out
}

fn label_to_root(label: &str) -> Option<String> {
    let s = label.trim();
    if s.is_empty() { return None; }
    if let Some(p) = side_map().get(s) { return Some(p.clone()); }
    let b = s.as_bytes();
    // 形如 xxx (D:) 的盘符标签（含自定义卷标）
    for (i, &ch) in b.iter().enumerate() {
        if ch == b'(' && i + 4 == b.len() && b[i + 1].is_ascii_alphabetic() && b[i + 2] == b':' && b[i + 3] == b')' {
            return Some(format!("{}:\\", (b[i + 1] as char).to_ascii_uppercase()));
        }
    }
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return Some(format!("{}:\\", (b[0] as char).to_ascii_uppercase()));
    }
    if b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
        return Some(format!("{}:\\", (b[0] as char).to_ascii_uppercase()));
    }
    None
}

fn resolve_sidebar(names: &[String]) -> Option<String> {
    let mut path: Option<String> = None;
    for n in names {
        let label = n.trim();
        if label.is_empty() { continue; }
        if path.is_none() {
            if let Some(root) = label_to_root(label) { path = Some(root); }
        } else if let Some(ref mut p) = path {
            if !p.ends_with('\\') { p.push('\\'); }
            p.push_str(label);
        }
    }
    path
}

