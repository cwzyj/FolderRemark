// 01 全局快捷键：解析资源管理器“当前悬停或选中”的文件夹，直接打开备注编辑小窗。
// 解析发生在后台线程，不阻塞主界面消息循环；没有命中文件夹时静默返回。
use core::ffi::c_void;
use core::ptr::null_mut;
use std::collections::HashMap;
use crate::hover;
use crate::consts::{CLSID_CUIAUTOMATION, CLSID_SHELL_APP, HOTKEY_ACTIVE_ID, IID_IDISPATCH, IID_IUIAUTOMATION};
use crate::hover::HoverCache;
use crate::ini::dir_is_valid;
use crate::noteindex::note_norm_path;
use crate::quickpick::sc_key_hotkey_mods;
use crate::shortcuts::ScKey;
use crate::win32::{CoCreateInstance, CoInitializeEx, com_fn, com_release, CoUninitialize, disp_invoke, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow, HWND, IsIconic, POINT, RegisterHotKey, UnregisterHotKey, variant_bstr_value, variant_i4, variant_int, VariantClear};

unsafe fn explorer_window_root(hwnd: HWND) -> Option<HWND> {
    if hwnd.is_null() { return None; }
    let root = GetAncestor(hwnd, 2);
    if root.is_null() { return None; }
    let mut buf = [0u16; 64];
    let n = GetClassNameW(root, buf.as_mut_ptr(), 64);
    if n <= 0 { return None; }
    let cls = String::from_utf16_lossy(&buf[..n as usize]);
    if (cls == "CabinetWClass" || cls == "ExploreWClass") && IsIconic(root) == 0 {
        Some(root)
    } else {
        None
    }
}

unsafe fn ensure_shell(cache: &mut HoverCache) {
    if cache.shell.is_null() {
        let mut p: *mut c_void = null_mut();
        let hr = CoCreateInstance(&CLSID_SHELL_APP, null_mut(), 0x17, &IID_IDISPATCH, &mut p);
        if hr >= 0 { cache.shell = p; }
    }
}

/// 在资源管理器窗口中读取当前选中项；选中文件时返回其所在文件夹。
unsafe fn selected_folder_in_window(root: HWND, cache: &mut HoverCache) -> Option<String> {
    ensure_shell(cache);
    if cache.shell.is_null() { return None; }
    let mut wv = disp_invoke(cache.shell, "Windows", &[], 3)?;
    let wptr = if wv.vt == 9 { wv.data[0] as *mut c_void } else { null_mut() };
    if wptr.is_null() { VariantClear(&mut wv); return None; }
    let mut result: Option<String> = None;
    if let Some(mut cv) = disp_invoke(wptr, "Count", &[], 3) {
        let cnt = variant_int(&cv).unwrap_or(0);
        VariantClear(&mut cv);
        for i in 0..cnt.min(128) {
            let arg = variant_i4(i as i32);
            if let Some(mut item) = disp_invoke(wptr, "Item", &[arg], 3) {
                let iptr = if item.vt == 9 { item.data[0] as *mut c_void } else { null_mut() };
                if !iptr.is_null() {
                    let mut wh: i64 = 0;
                    if let Some(mut hv) = disp_invoke(iptr, "HWND", &[], 3) {
                        wh = variant_int(&hv).unwrap_or(0);
                        VariantClear(&mut hv);
                    }
                    if wh != 0 && (wh as u64 & 0xFFFF_FFFF) == (root as usize as u64 & 0xFFFF_FFFF) {
                        if let Some(mut doc) = disp_invoke(iptr, "Document", &[], 3) {
                            let dptr = if doc.vt == 9 { doc.data[0] as *mut c_void } else { null_mut() };
                            if !dptr.is_null() {
                                if let Some(mut sel) = disp_invoke(dptr, "SelectedItems", &[], 3) {
                                    let sptr = if sel.vt == 9 { sel.data[0] as *mut c_void } else { null_mut() };
                                    if !sptr.is_null() {
                                        let mut scnt = 0i64;
                                        if let Some(mut scv) = disp_invoke(sptr, "Count", &[], 3) {
                                            scnt = variant_int(&scv).unwrap_or(0);
                                            VariantClear(&mut scv);
                                        }
                                        for j in 0..scnt.min(8) {
                                            let jarg = variant_i4(j as i32);
                                            if let Some(mut it) = disp_invoke(sptr, "Item", &[jarg], 3) {
                                                let path_str = if it.vt == 9 {
                                                    let fptr = it.data[0] as *mut c_void;
                                                    if !fptr.is_null() {
                                                        let mut p = None;
                                                        if let Some(mut pv) = disp_invoke(fptr, "Path", &[], 3) {
                                                            p = variant_bstr_value(&pv);
                                                            VariantClear(&mut pv);
                                                        }
                                                        p
                                                    } else { None }
                                                } else { None };
                                                VariantClear(&mut it);
                                                if let Some(raw) = path_str {
                                                    let np = note_norm_path(&raw);
                                                    if dir_is_valid(&np) {
                                                        result = Some(np);
                                                        break;
                                                    } else if let Some(parent) = std::path::Path::new(&np).parent() {
                                                        let ps = parent.to_string_lossy().into_owned();
                                                        if dir_is_valid(&ps) { result = Some(ps); break; }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    VariantClear(&mut sel);
                                }
                            }
                            VariantClear(&mut doc);
                        }
                    }
                }
                VariantClear(&mut item);
            }
            if result.is_some() { break; }
        }
    }
    VariantClear(&mut wv);
    result.filter(|p| dir_is_valid(p))
}

unsafe fn folder_under_cursor() -> Option<String> {
    let mut pt = POINT { x: 0, y: 0 };
    if GetCursorPos(&mut pt) == 0 { return None; }
    let root = hover::explorer_root_at(pt.x, pt.y)?;
    let mut uia: *mut c_void = null_mut();
    if CoCreateInstance(&CLSID_CUIAUTOMATION, null_mut(), 1, &IID_IUIAUTOMATION, &mut uia) < 0 || uia.is_null() {
        return None;
    }
    let mut walker: *mut c_void = null_mut();
    let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = com_fn(uia, 14);
    if f(uia, &mut walker) < 0 || walker.is_null() {
        com_release(uia);
        return None;
    }
    let mut out: Option<String> = None;
    if let Some(it) = hover::hover_item_at(uia, walker, root, pt.x, pt.y) {
        let mut cache = HoverCache {
            known: HashMap::new(), known_t: None, quick: HashMap::new(), quick_t: None,
            win_cache: HashMap::new(), note_cache: HashMap::new(), shell: null_mut(),
        };
        out = match it.kind {
            hover::HoverKind::Side => hover::resolve_tree(&it.names, &mut cache),
            hover::HoverKind::List => hover::resolve_list(it.names.first().map(|s| s.as_str()).unwrap_or(""), it.hwnd, &mut cache),
        };
        if !cache.shell.is_null() { com_release(cache.shell); }
    }
    if !walker.is_null() { com_release(walker); }
    if !uia.is_null() { com_release(uia); }
    out.filter(|p| dir_is_valid(p))
}

/// 解析当前应写备注的文件夹：优先鼠标下的资源管理器项，其次前景资源管理器选中项，最后当前目录。
pub fn resolve_active_folder() -> Option<String> {
    unsafe {
        if let Some(p) = folder_under_cursor() {
            return Some(p);
        }
        let fg = GetForegroundWindow();
        let mut root = explorer_window_root(fg);
        if root.is_none() {
            // 鼠标停在资源管理器窗口空白/标题栏，而前景窗口不是资源管理器时，也允许取该窗口当前目录
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pt) != 0 {
                if let Some(r) = hover::explorer_root_at(pt.x, pt.y) {
                    root = Some(r);
                }
            }
        }
        let root = root?;
        let mut cache = HoverCache {
            known: HashMap::new(), known_t: None, quick: HashMap::new(), quick_t: None,
            win_cache: HashMap::new(), note_cache: HashMap::new(), shell: null_mut(),
        };
        let mut res = selected_folder_in_window(root, &mut cache);
        if res.is_none() {
            res = hover::window_folder_path(root as usize, &mut cache);
        }
        if !cache.shell.is_null() { com_release(cache.shell); }
        res.filter(|p| dir_is_valid(p))
    }
}

/// 注册/重绑全局“写当前文件夹备注”热键（同样要求含 Ctrl 或 Alt）。
pub fn rebind_active_hotkey(hwnd: HWND, key: ScKey) -> bool {
    if hwnd.is_null() { return false; }
    unsafe {
        UnregisterHotKey(hwnd, HOTKEY_ACTIVE_ID);
        if !key.ctrl && !key.alt { return false; }
        RegisterHotKey(hwnd, HOTKEY_ACTIVE_ID, sc_key_hotkey_mods(&key), key.vk) != 0
    }
}

/// 全局快捷键动作：后台解析文件夹并用独立进程打开备注编辑小窗。
pub fn open_active_folder_editor(exe: String) {
    std::thread::spawn(move || unsafe {
        let com_hr = CoInitializeEx(null_mut(), 2);
        if com_hr < 0 {
            return;
        }
        if let Some(dir) = resolve_active_folder() {
            let _ = std::process::Command::new(&exe).arg(&dir).spawn();
        }
        CoUninitialize();
    });
}