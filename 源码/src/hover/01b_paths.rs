pub fn resolve_tree(names: &[String], cache: &mut HoverCache) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    refresh_known(cache);
    let mut path: Option<String> = None;
    for raw in names {
        let mut label = raw.trim().to_string();
        if label.is_empty() {
            continue;
        }
        if path.is_none() && matches!(label.as_str(), "此电脑" | "This PC" | "桌面" | "Desktop" | "主文件夹" | "Home" | "图库" | "Gallery" | "网络" | "Network" | "OneDrive") {
            continue;
        }
        label = strip_pin_label(&label);
        if label.is_empty() {
            continue;
        }
        if path.is_none() {
            if let Some(d) = drive_root_of(&label) {
                path = Some(d);
                continue;
            }
            let key = label.to_lowercase();
            if let Some(kp) = cache.known.get(&key).cloned() {
                if std::path::Path::new(&kp).is_dir() {
                    path = Some(kp);
                    continue;
                }
            }
            refresh_quick(cache);
            if let Some(qp) = cache.quick.get(&key).cloned() {
                if std::path::Path::new(&qp).is_dir() {
                    path = Some(qp);
                    continue;
                }
            }
            return None;
        } else {
            let base = path.clone().unwrap_or_default();
            let nxt = std::path::Path::new(&base).join(&label);
            if nxt.is_dir() {
                path = Some(nxt.to_string_lossy().into_owned());
            } else {
                return None;
            }
        }
    }
    match path {
        Some(p) if std::path::Path::new(&p).is_dir() => Some(p),
        _ => None,
    }
}

/// Win11 多标签资源管理器中，Shell.Application.Windows() 会把同一窗口的多个标签页都报告成同一个顶层 HWND。
/// 用窗口标题中的激活标签名优先匹配 LocationName，避免把第一个标签页的目录错当成当前目录。
pub fn pick_active_tab_candidate(cands: &[(String, String)], title: &str) -> Option<String> {
    if cands.is_empty() {
        return None;
    }
    if cands.len() == 1 {
        return Some(cands[0].0.clone());
    }
    let prefix = title
        .split(" 和 ")
        .next()
        .unwrap_or(title)
        .split(" and ")
        .next()
        .unwrap_or("")
        .split(" - ")
        .next()
        .unwrap_or("")
        .trim();
    if !prefix.is_empty() {
        for (p, name) in cands {
            if name.trim() == prefix && std::path::Path::new(p).is_dir() {
                return Some(p.clone());
            }
        }
    }
    cands.iter().map(|c| c.0.clone()).find(|p| std::path::Path::new(p).is_dir())
}

pub fn window_folder_path(hwnd: usize, cache: &mut HoverCache) -> Option<String> {
    if let Some((t, p)) = cache.win_cache.get(&hwnd) {
        if t.elapsed() < Duration::from_millis(1500) {
            return p.clone();
        }
    }
    let mut cands: Vec<(String, String)> = Vec::new();
    let mut title = String::new();
    unsafe {
        let mut tbuf = [0u16; 512];
        let tn = GetWindowTextW(hwnd as HWND, tbuf.as_mut_ptr(), tbuf.len() as i32);
        if tn > 0 {
            title = String::from_utf16_lossy(&tbuf[..tn as usize]);
        }
        if cache.shell.is_null() {
            let mut p: *mut c_void = null_mut();
            let hr = CoCreateInstance(&CLSID_SHELL_APP, null_mut(), 0x17, &IID_IDISPATCH, &mut p);
            if hr >= 0 {
                cache.shell = p;
            }
        }
        if !cache.shell.is_null() {
            if let Some(mut wv) = disp_invoke(cache.shell, "Windows", &[], 3) {
                let wptr = if wv.vt == 9 { wv.data[0] as *mut c_void } else { null_mut() };
                if !wptr.is_null() {
                    let mut cnt = 0i64;
                    if let Some(mut cv) = disp_invoke(wptr, "Count", &[], 3) {
                        cnt = variant_int(&cv).unwrap_or(0);
                        VariantClear(&mut cv);
                    }
                    for i in 0..cnt {
                        let arg = variant_i4(i as i32);
                        if let Some(mut item) = disp_invoke(wptr, "Item", &[arg], 3) {
                            let iptr = if item.vt == 9 { item.data[0] as *mut c_void } else { null_mut() };
                            if !iptr.is_null() {
                                let mut wh: i64 = 0;
                                if let Some(mut hv) = disp_invoke(iptr, "HWND", &[], 3) {
                                    wh = variant_int(&hv).unwrap_or(0);
                                    VariantClear(&mut hv);
                                }
                                if wh != 0 && (wh as u64 & 0xFFFF_FFFF) == (hwnd as u64 & 0xFFFF_FFFF) {
                                    let mut nm = String::new();
                                    if let Some(mut nv) = disp_invoke(iptr, "LocationName", &[], 3) {
                                        nm = variant_bstr_value(&nv).unwrap_or_default();
                                        VariantClear(&mut nv);
                                    }
                                    if let Some(mut uv) = disp_invoke(iptr, "LocationURL", &[], 3) {
                                        if let Some(u) = variant_bstr_value(&uv) {
                                            if let Some(p) = url_to_path(&u) {
                                                if !cands.iter().any(|c| c.0 == p) {
                                                    cands.push((p, nm));
                                                }
                                            }
                                        }
                                        VariantClear(&mut uv);
                                    }
                                }
                            }
                            VariantClear(&mut item);
                        }
                        if cands.len() >= 32 {
                            break;
                        }
                    }
                }
                VariantClear(&mut wv);
            }
        }
    }
    let path = pick_active_tab_candidate(&cands, &title);
    cache.win_cache.insert(hwnd, (Instant::now(), path.clone()));
    if cache.win_cache.len() > 64 {
        cache.win_cache.clear();
    }
    path
}
pub fn resolve_list(name: &str, hwnd: usize, cache: &mut HoverCache) -> Option<String> {
    let nm = name.trim();
    if nm.is_empty() {
        return None;
    }
    let base = window_folder_path(hwnd, cache)?;
    let mut cands: Vec<String> = vec![nm.to_string()];
    if let Some(pos) = nm.find(',') {
        cands.push(nm[..pos].trim().to_string());
    }
    for c in cands {
        if c.is_empty() {
            continue;
        }
        let p = std::path::Path::new(&base).join(&c);
        if p.is_dir() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    None
}

