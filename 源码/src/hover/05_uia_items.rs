pub unsafe fn explorer_root_at(x: i32, y: i32) -> Option<HWND> {
    let h = WindowFromPoint(POINT { x, y });
    if h.is_null() {
        return None;
    }
    let root = GetAncestor(h, 2);
    if root.is_null() {
        return None;
    }
    let mut buf = [0u16; 64];
    let n = GetClassNameW(root, buf.as_mut_ptr(), 64);
    if n <= 0 {
        return None;
    }
    let cls = String::from_utf16_lossy(&buf[..n as usize]);
    if (cls == "CabinetWClass" || cls == "ExploreWClass") && IsIconic(root) == 0 {
        Some(root)
    } else {
        None
    }
}

pub unsafe fn uia_read_type_hwnd(el: *mut c_void) -> (i32, usize) {
    let f_ct: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32 = com_fn(el, 21);
    let mut ctype: i32 = 0;
    f_ct(el, &mut ctype);
    let f_hw: unsafe extern "system" fn(*mut c_void, *mut usize) -> i32 = com_fn(el, 36);
    let mut hwnd: usize = 0;
    f_hw(el, &mut hwnd);
    (ctype, hwnd)
}

pub unsafe fn uia_read_name(el: *mut c_void) -> String {
    let f_nm: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32 = com_fn(el, 23);
    let mut bstr: *mut u16 = null_mut();
    if f_nm(el, &mut bstr) >= 0 && !bstr.is_null() {
        let mut len = 0usize;
        while len < 8192 && *bstr.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(bstr, len));
        SysFreeString(bstr);
        s
    } else {
        String::new()
    }
}

pub unsafe fn uia_rect(el: *mut c_void) -> RECT {
    let f_rc: unsafe extern "system" fn(*mut c_void, *mut RECT) -> i32 = com_fn(el, 43);
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    f_rc(el, &mut rect);
    rect
}

pub fn rect_contains(r: &RECT, x: i32, y: i32) -> bool {
    r.right > r.left && r.left <= x && x < r.right && r.top <= y && y < r.bottom
}

#[derive(Clone, PartialEq)]
pub enum HoverKind {
    Side,
    List,
}

#[derive(Clone, PartialEq)]
pub struct HoverItem {
    pub kind: HoverKind,
    pub hwnd: usize,
    pub names: Vec<String>,
    pub rect: RECT,
}

pub struct ElChain(Vec<(*mut c_void, i32, usize)>);

impl Drop for ElChain {
    fn drop(&mut self) {
        for (p, _, _) in self.0.drain(..) {
            unsafe { com_release(p); }
        }
    }
}

/// Win32 快速预筛：光标在文件列表/侧边栏树容器上才返回 true；未识别出明确容器时兜底交给 UIA。
pub unsafe fn cursor_may_hit_item(root: HWND, cx: i32, cy: i32) -> bool {
    let mut h = WindowFromPoint(POINT { x: cx, y: cy });
    for _ in 0..8 {
        if h.is_null() || h == root {
            return true;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(h, buf.as_mut_ptr(), 64);
        if n > 0 {
            let cls = String::from_utf16_lossy(&buf[..n as usize]);
            if cls == "DirectUIHWND" || cls == "SysTreeView32" || cls == "SHELLDLL_DefView" {
                return true;
            }
        }
        h = GetParent(h);
    }
    true
}

pub unsafe fn hover_item_at(uia: *mut c_void, walker: *mut c_void, root: HWND, cx: i32, cy: i32) -> Option<HoverItem> {
    if uia.is_null() || walker.is_null() {
        return None;
    }
    if !cursor_may_hit_item(root, cx, cy) {
        return None;
    }
    let f_point: unsafe extern "system" fn(*mut c_void, POINT, *mut *mut c_void) -> i32 = com_fn(uia, 7);
    let mut el: *mut c_void = null_mut();
    if f_point(uia, POINT { x: cx, y: cy }, &mut el) < 0 || el.is_null() {
        return None;
    }
    let f_parent: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> i32 = com_fn(walker, 3);
    let root_h = root as usize;
    let mut chain = ElChain(vec![(el, 0, 0)]);
    let mut found_root = false;
    // 轻量爬链：只读 ControlType + NativeWindowHandle，到达 Explorer 根窗口即停（不爬出到桌面）
    for level in 0..12 {
        let (ctype, hwnd) = uia_read_type_hwnd(chain.0[level].0);
        chain.0[level].1 = ctype;
        chain.0[level].2 = hwnd;
        if hwnd == root_h {
            found_root = true;
            break;
        }
        let mut parent: *mut c_void = null_mut();
        let hr = f_parent(walker, chain.0[level].0, &mut parent);
        if hr < 0 || parent.is_null() {
            break;
        }
        chain.0.push((parent, 0, 0));
    }
    if !found_root {
        return None;
    }
    let tree_idx: Vec<usize> = chain.0.iter().enumerate().filter(|(_, e)| e.1 == 50024).map(|(i, _)| i).collect();
    if let Some(&first_idx) = tree_idx.first() {
        let r = uia_rect(chain.0[first_idx].0);
        if rect_contains(&r, cx, cy) {
            let names: Vec<String> = tree_idx.iter().rev().map(|&i| uia_read_name(chain.0[i].0)).collect();
            return Some(HoverItem { kind: HoverKind::Side, hwnd: root_h, names, rect: r });
        }
    }
    for e in chain.0.iter().take(4) {
        if e.1 == 50007 {
            let r = uia_rect(e.0);
            if rect_contains(&r, cx, cy) {
                let name = uia_read_name(e.0);
                return Some(HoverItem { kind: HoverKind::List, hwnd: root_h, names: vec![name], rect: r });
            }
            break;
        }
    }
    None
}

static HOVER_PREVIEW_REQ: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// 请求弹出一次真实悬停卡片预览（15 秒后自动消失，移入卡片不会消失，可点击卡片底部按钮）
pub fn request_hover_card_preview(folder: String) {
    if let Ok(mut g) = HOVER_PREVIEW_REQ.lock() {
        *g = Some(folder);
    }
}

