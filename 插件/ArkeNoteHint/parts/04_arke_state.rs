#[derive(Debug, Clone)]
enum Json {
    Null, Bool(bool), Num(f64), Str(String), Arr(Vec<Json>), Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, k: &str) -> Option<&Json> {
        if let Json::Obj(pairs) = self { pairs.iter().find(|(kk, _)| kk == k).map(|(_, v)| v) } else { None }
    }
    fn as_str(&self) -> Option<&str> { if let Json::Str(s) = self { Some(s) } else { None } }
    fn as_arr(&self) -> Option<&[Json]> { if let Json::Arr(a) = self { Some(a) } else { None } }
    fn as_bool(&self) -> bool { matches!(self, Json::Bool(true)) }
    fn as_usize(&self) -> Option<usize> {
        match self {
            Json::Num(n) => Some(*n as usize),
            Json::Str(s) => {
                let t = s.trim();
                if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                    usize::from_str_radix(hex, 16).ok()
                } else { t.parse().ok() }
            }
            _ => None,
        }
    }
}

struct JParser<'a> { b: &'a [u8], i: usize }

impl<'a> JParser<'a> {
    fn ws(&mut self) { while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() { self.i += 1; } }
    fn val(&mut self) -> Option<Json> {
        self.ws();
        if self.i >= self.b.len() { return None; }
        match self.b[self.i] {
            b'"' => self.string().map(Json::Str),
            b'{' => self.obj(),
            b'[' => self.arr(),
            b't' => { if self.b[self.i..].starts_with(b"true") { self.i += 4; Some(Json::Bool(true)) } else { None } }
            b'f' => { if self.b[self.i..].starts_with(b"false") { self.i += 5; Some(Json::Bool(false)) } else { None } }
            b'n' => { if self.b[self.i..].starts_with(b"null") { self.i += 4; Some(Json::Null) } else { None } }
            _ => self.num(),
        }
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') { return None; }
        self.i += 1;
        let mut out = String::new();
        while self.i < self.b.len() {
            let c = self.b[self.i];
            self.i += 1;
            match c {
                b'"' => return Some(out),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'), b'\\' => out.push('\\'), b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'), b'f' => out.push('\u{c}'), b'n' => out.push('\n'),
                        b'r' => out.push('\r'), b't' => out.push('\t'),
                        b'u' => {
                            if self.i + 4 > self.b.len() { return None; }
                            let hex = std::str::from_utf8(&self.b[self.i..self.i + 4]).ok()?;
                            let code = u32::from_str_radix(hex, 16).ok()?;
                            self.i += 4;
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // 回退到 UTF-8 字符边界解码多字节字符
                    let start = self.i - 1;
                    let mut end = self.i;
                    while end < self.b.len() && (self.b[end] & 0xC0) == 0x80 { end += 1; }
                    if end > self.i { out.push_str(&String::from_utf8_lossy(&self.b[start..end])); self.i = end; }
                    else { out.push(c as char); }
                }
            }
        }
        None
    }
    fn num(&mut self) -> Option<Json> {
        let start = self.i;
        while self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') { self.i += 1; }
        if start == self.i { return None; }
        std::str::from_utf8(&self.b[start..self.i]).ok()?.parse().ok().map(Json::Num)
    }
    fn arr(&mut self) -> Option<Json> {
        self.i += 1;
        let mut v = Vec::new();
        loop {
            self.ws();
            if self.b.get(self.i) == Some(&b']') { self.i += 1; return Some(Json::Arr(v)); }
            v.push(self.val()?);
            self.ws();
            if self.b.get(self.i) == Some(&b',') { self.i += 1; continue; }
            if self.b.get(self.i) == Some(&b']') { self.i += 1; return Some(Json::Arr(v)); }
            return None;
        }
    }
    fn obj(&mut self) -> Option<Json> {
        self.i += 1;
        let mut v = Vec::new();
        loop {
            self.ws();
            if self.b.get(self.i) == Some(&b'}') { self.i += 1; return Some(Json::Obj(v)); }
            let k = self.string()?;
            self.ws();
            if self.b.get(self.i) != Some(&b':') { return None; }
            self.i += 1;
            let val = self.val()?;
            v.push((k, val));
            self.ws();
            if self.b.get(self.i) == Some(&b',') { self.i += 1; continue; }
            if self.b.get(self.i) == Some(&b'}') { self.i += 1; return Some(Json::Obj(v)); }
            return None;
        }
    }
}

fn parse_json(bytes: &[u8]) -> Option<Json> {
    let mut p = JParser { b: bytes, i: 0 };
    p.val()
}

// ---------------- Arke 状态（集成 API） ----------------
#[derive(Clone, Default)]
struct WinState { paths: Vec<String>, selection: Vec<String>, active: Option<String> }

struct SharedState { info: HashMap<usize, WinState>, active_hwnd: usize, seq: u64, last_ok: Instant }
static STATE_SHARED: OnceLock<Mutex<SharedState>> = OnceLock::new();

fn shared_state() -> &'static Mutex<SharedState> {
    STATE_SHARED.get_or_init(|| Mutex::new(SharedState { info: HashMap::new(), active_hwnd: 0, seq: 0, last_ok: Instant::now() }))
}

fn state_snapshot() -> (HashMap<usize, WinState>, usize, u64) {
    let s = shared_state().lock().unwrap_or_else(|e| e.into_inner());
    (s.info.clone(), s.active_hwnd, s.seq)
}

fn get_paths(hwnd: usize) -> Vec<String> {
    let s = shared_state().lock().unwrap_or_else(|e| e.into_inner());
    s.info.get(&hwnd).map(|w| w.paths.clone()).unwrap_or_default()
}

fn has_paths(hwnd: usize) -> bool {
    let s = shared_state().lock().unwrap_or_else(|e| e.into_inner());
    s.info.get(&hwnd).map(|w| !w.paths.is_empty()).unwrap_or(false)
}

fn state_seq_now() -> u64 {
    shared_state().lock().unwrap_or_else(|e| e.into_inner()).seq
}

fn state_age_secs() -> f64 {
    let s = shared_state().lock().unwrap_or_else(|e| e.into_inner());
    s.last_ok.elapsed().as_secs_f64()
}

fn query_state() -> Option<HashMap<usize, WinState>> {
    let mut child = Command::new(ARKE_EXE)
        .args(["--api", "{\"v\":1,\"cmd\":\"state\"}"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .creation_flags(0x0800_0000)
        .spawn().ok()?;
    let handle = child.as_raw_handle() as P;
    // 等待子进程退出，最多 2.5s；超时强制结束防挂死
    let wr = unsafe { WaitForSingleObject(handle, 2500) };
    if wr != 0 {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    let mut buf = Vec::new();
    if let Some(mut so) = child.stdout.take() { let _ = so.read_to_end(&mut buf); }
    let status = child.wait().ok()?;
    if !status.success() { return None; }
    let root = parse_json(&buf)?;
    let mut out: HashMap<usize, WinState> = HashMap::new();
    let mut act_hwnd = 0usize;
    if let Some(wins) = root.get("windows").and_then(|j| j.as_arr()) {
        for w in wins {
            let hwnd = w.get("hwnd").and_then(|h| h.as_usize()).unwrap_or(0);
            if hwnd == 0 { continue; }
            let mut pane_paths: Vec<(i32, String)> = Vec::new();
            let mut selection: Vec<String> = Vec::new();
            let mut active_path: Option<String> = None;
            if let Some(tabs) = w.get("tabs").and_then(|t| t.as_arr()) {
                for tab in tabs {
                    if !tab.get("active").map(|a| a.as_bool()).unwrap_or(false) { continue; }
                    if let Some(panes) = tab.get("panes").and_then(|p| p.as_arr()) {
                        for pane in panes {
                            let is_act = pane.get("active").map(|a| a.as_bool()).unwrap_or(false);
                            if let Some(loc) = pane.get("location") {
                                if loc.get("kind").and_then(|k| k.as_str()) == Some("folder") {
                                    if let Some(p) = loc.get("path").and_then(|s| s.as_str()) {
                                        pane_paths.push((if is_act { 1 } else { 0 }, p.to_string()));
                                        if is_act { active_path = Some(p.to_string()); }
                                    }
                                }
                            }
                            if is_act {
                                if let Some(sel) = pane.get("selection").and_then(|s| s.as_arr()) {
                                    selection = sel.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
                                }
                            }
                        }
                    }
                }
            }
            pane_paths.sort_by_key(|(act, _)| -*act);
            if w.get("active").map(|a| a.as_bool()).unwrap_or(false) { act_hwnd = hwnd; }
            out.insert(hwnd, WinState { paths: pane_paths.into_iter().map(|(_, p)| p).collect(), selection, active: active_path });
        }
    }
    let mut s = shared_state().lock().unwrap_or_else(|e| e.into_inner());
    s.info = out.clone();
    if act_hwnd != 0 { s.active_hwnd = act_hwnd; }
    s.seq += 1;
    s.last_ok = Instant::now();
    Some(out)
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), 64) };
    if n <= 0 { String::new() } else { String::from_utf16_lossy(&buf[..n as usize]) }
}

fn foreground_arke_hwnd() -> Option<HWND> {
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_null() { return None; }
    if class_of(fg) == "ArkeWindow" && unsafe { IsIconic(fg) } == 0 { Some(fg) } else { None }
}

fn state_poller() {
    let mut last = Instant::now() - Duration::from_secs(60);
    let mut last_gen = WANT_GEN.load(Ordering::Relaxed);
    loop {
        let now = Instant::now();
        let gen = WANT_GEN.load(Ordering::Relaxed);
        let warm = now.duration_since(last).as_millis() >= 2500 && foreground_arke_hwnd().is_some();
        if gen != last_gen || warm {
            last_gen = gen;
            let _ = query_state();
            last = Instant::now();
        }
        thread::sleep(Duration::from_millis(80));
    }
}

// ---------------- 备注读取 ----------------
type NoteEntry = (Instant, Option<(u64, u64)>, Option<String>);
