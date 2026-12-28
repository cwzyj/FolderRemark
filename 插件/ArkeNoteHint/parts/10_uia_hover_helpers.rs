// ---------------- UIA 原生 COM（vtable 槽位经 comtypes 接口核对并原型实测） ----------------
struct Com(P);
impl Com { fn p(&self) -> P { self.0 } }
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                let f: extern "system" fn(P) -> u32 = std::mem::transmute(*(*(self.0 as *const *const usize)).add(2));
                f(self.0);
            }
        }
    }
}

unsafe fn com_slot(obj: P, slot: usize) -> usize { *(*(obj as *const *const usize)).add(slot) }

fn bstr_to_string(b: *mut u16) -> String {
    if b.is_null() { return String::new(); }
    unsafe {
        let mut len = 0usize;
        while len < 8192 && *b.add(len) != 0 { len += 1; }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(b, len));
        SysFreeString(b);
        s
    }
}

fn cached_ct(el: P) -> i32 {
    let mut ct = 0i32;
    unsafe {
        let f: extern "system" fn(P, *mut i32) -> i32 = std::mem::transmute(com_slot(el, 53));
        f(el, &mut ct);
    }
    ct
}

fn cached_name(el: P) -> String {
    let mut b: *mut u16 = ptr::null_mut();
    unsafe {
        let f: extern "system" fn(P, *mut *mut u16) -> i32 = std::mem::transmute(com_slot(el, 55));
        if f(el, &mut b) >= 0 { return bstr_to_string(b); }
    }
    String::new()
}

fn cached_rect(el: P) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let f: extern "system" fn(P, *mut RECT) -> i32 = std::mem::transmute(com_slot(el, 75));
        f(el, &mut r);
    }
    r
}

struct CachedItem { el: Com, kind: u8, label: String, names: Option<Vec<String>>, rect: RECT } // kind 1=list, 2=side

#[derive(Clone, PartialEq)]
struct HoverItem { kind: u8, hwnd: usize, names: Vec<String>, rect: RECT }
impl HoverItem { fn make_key(&self) -> (u8, usize, Vec<String>) { (self.kind, self.hwnd, self.names.clone()) } }

fn root_arke_at(x: i32, y: i32) -> Option<HWND> {
    let h = unsafe { WindowFromPoint(POINT { x, y }) };
    if h.is_null() { return None; }
    let root = unsafe { GetAncestor(h, 2) };
    if root.is_null() { return None; }
    if class_of(root) == "ArkeWindow" && unsafe { IsIconic(root) } == 0 { Some(root) } else { None }
}

fn format_note_lines(items: &[(String, String)]) -> String {
    if items.len() == 1 { return items[0].1.clone(); }
    let mut lines: Vec<String> = items.iter().take(6).map(|(n, t)| format!("{}：{}", n, t)).collect();
    if items.len() > 6 { lines.push(format!("…… 另有 {} 个", items.len() - 6)); }
    lines.join("\n")
}

fn basename_of(p: &str) -> String {
    let t = p.trim_end_matches(|c| c == '\\' || c == '/');
    t.rsplit(|c| c == '\\' || c == '/').next().unwrap_or(t).to_string()
}
