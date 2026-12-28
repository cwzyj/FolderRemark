fn hover_worker() {
    unsafe { CoInitializeEx(ptr::null_mut(), 2); }
    let clsid = GUID { d1: 0xff48dba4, d2: 0x60ef, d3: 0x4201, d4: [0xaa, 0x87, 0x54, 0x10, 0x3e, 0xef, 0x59, 0x4e] };
    let iid_uia = GUID { d1: 0x30cbe57d, d2: 0xd9d0, d3: 0x452a, d4: [0xab, 0x13, 0x7a, 0xc5, 0xac, 0x48, 0x25, 0xee] };
    let mut uia: P = ptr::null_mut();
    unsafe { CoCreateInstance(&clsid, ptr::null_mut(), 1, &iid_uia, &mut uia); }
    if uia.is_null() { return; }

    // CacheRequest: ControlType(30003) + Name(30005) + BoundingRectangle(30001)
    let mut cr_raw: P = ptr::null_mut();
    unsafe {
        let f: extern "system" fn(P, *mut P) -> i32 = std::mem::transmute(com_slot(uia, 20));
        f(uia, &mut cr_raw);
    }
    if cr_raw.is_null() { return; }
    let cr = Com(cr_raw);
    for pid in [30003i32, 30005, 30001] {
        unsafe { let f: extern "system" fn(P, i32) -> i32 = std::mem::transmute(com_slot(cr.p(), 3)); f(cr.p(), pid); }
    }
    let mk_cond = |ctid: i32| -> Option<Com> {
        let v = VARIANT { vt: 3, r1: 0, r2: 0, r3: 0, val: ctid as u64 };
        let mut c: P = ptr::null_mut();
        unsafe {
            let f: extern "system" fn(P, i32, VARIANT, *mut P) -> i32 = std::mem::transmute(com_slot(uia, 23));
            if f(uia, 30003, v, &mut c) >= 0 && !c.is_null() { Some(Com(c)) } else { None }
        }
    };
    let c1 = match mk_cond(50007) { Some(c) => c, None => return };
    let c2 = match mk_cond(50024) { Some(c) => c, None => return };
    let mut cond_raw: P = ptr::null_mut();
    unsafe {
        let f: extern "system" fn(P, P, P, *mut P) -> i32 = std::mem::transmute(com_slot(uia, 28));
        if f(uia, c1.p(), c2.p(), &mut cond_raw) < 0 || cond_raw.is_null() { return; }
    }
    drop(c1); drop(c2);
    let cond = Com(cond_raw);

    let mut walker_raw: P = ptr::null_mut();
    unsafe { let f: extern "system" fn(P, *mut P) -> i32 = std::mem::transmute(com_slot(uia, 14)); f(uia, &mut walker_raw); }
    if walker_raw.is_null() { return; }
    let walker = Com(walker_raw);

    let mut uia_roots: HashMap<usize, Com> = HashMap::new();
    let mut snap_items: Vec<CachedItem> = Vec::new();
    let mut snap_root: usize = 0;
    let mut snap_ts = Instant::now() - Duration::from_secs(60);
    let mut snap_pos: (i32, i32) = (-1, -1);

    let do_snapshot = |root: HWND, uia_roots: &mut HashMap<usize, Com>, uia: P, cond: &Com, cr: &Com| -> Vec<CachedItem> {
        if !uia_roots.contains_key(&(root as usize)) {
            if uia_roots.len() >= 4 { uia_roots.clear(); }
            let mut raw: P = ptr::null_mut();
            let ok = unsafe {
                let f: extern "system" fn(P, HWND, *mut P) -> i32 = std::mem::transmute(com_slot(uia, 6));
                f(uia, root, &mut raw) >= 0 && !raw.is_null()
            };
            if ok { uia_roots.insert(root as usize, Com(raw)); }
        }
        let root_ptr = match uia_roots.get(&(root as usize)) { Some(c) => c.p(), None => return Vec::new() };
        let mut arr_raw: P = ptr::null_mut();
        let ok_arr = unsafe {
            let f: extern "system" fn(P, i32, P, P, *mut P) -> i32 = std::mem::transmute(com_slot(root_ptr, 8));
            f(root_ptr, 4, cond.p(), cr.p(), &mut arr_raw) >= 0 && !arr_raw.is_null()
        };
        if !ok_arr {
            uia_roots.remove(&(root as usize));
            return Vec::new();
        }
        let arr = Com(arr_raw);
        let mut len = 0i32;
        unsafe { let f: extern "system" fn(P, *mut i32) -> i32 = std::mem::transmute(com_slot(arr.p(), 3)); f(arr.p(), &mut len); }
        let mut items = Vec::new();
        for i in 0..len {
            let mut el_raw: P = ptr::null_mut();
            let got = unsafe { let f: extern "system" fn(P, i32, *mut P) -> i32 = std::mem::transmute(com_slot(arr.p(), 4)); f(arr.p(), i, &mut el_raw) >= 0 && !el_raw.is_null() };
            if !got { continue; }
            let el = Com(el_raw);
            let ct = cached_ct(el.p());
            let label = cached_name(el.p());
            if label.is_empty() { continue; }
            let r = cached_rect(el.p());
            let rw = r.right - r.left; let rh = r.bottom - r.top;
            if rw <= 0 || rh <= 0 { continue; }
            let kind = if ct == 50007 { 1u8 } else { 2u8 };
            let names = if kind == 1 { Some(vec![label.clone()]) } else { None };
            items.push(CachedItem { el, kind, label, names, rect: r });
        }
        items
    };

    let side_names = |entry: &mut CachedItem, walker: &Com, cr: &Com| -> Vec<String> {
        if let Some(ref ns) = entry.names { return ns.clone(); }
        let mut parents: Vec<String> = Vec::new();
        let mut held: Vec<Com> = Vec::new();
        let mut cur = entry.el.p();
        let mut in_nav = false;
        for _ in 0..16 {
            let mut p_raw: P = ptr::null_mut();
            let ok = unsafe {
                let f: extern "system" fn(P, P, P, *mut P) -> i32 = std::mem::transmute(com_slot(walker.p(), 9));
                f(walker.p(), cur, cr.p(), &mut p_raw) >= 0 && !p_raw.is_null()
            };
            if !ok { break; }
            let pct = cached_ct(p_raw);
            if pct == 50023 || pct == 50032 {
                if pct == 50023 { in_nav = true; }
                let _guard = Com(p_raw);
                break;
            }
            if pct == 50024 {
                let nm = cached_name(p_raw);
                if !nm.is_empty() { parents.push(nm); }
            }
            cur = p_raw;
            held.push(Com(p_raw)); // 所有权留在 held 直到本轮遍历结束，保证 cur 指针有效
        }
        drop(held);
        let mut names: Vec<String> = Vec::new();
        if in_nav {
            names.extend(parents.into_iter().rev());
            names.push(entry.label.clone());
        }
        entry.names = Some(names.clone());
        names
    };

    let mut cur: Option<HoverItem> = None;
    let mut cur_key: Option<(u8, usize, Vec<String>)> = None;
    let mut enter_t = Instant::now();
    let mut shown_key: Option<(u8, usize, Vec<String>)> = None;
    let mut last_want = Instant::now() - Duration::from_secs(60);
    let mut last_click_q = Instant::now() - Duration::from_secs(60);
    let mut last_no_note_hide = Instant::now() - Duration::from_secs(60);
    let mut prev_lb = false;
    let mut toast_until: Option<Instant> = None;
    let mut last_seq = 0u64;
    let mut last_folder: Option<String> = None;
    let mut last_sel: Vec<String> = Vec::new();
    let mut cone = ConeTrack::new((0, 0), 0);
    cone.reset();
    let mut cone_hold_off = false;
    let mut last_src_pos = (0i32, 0i32);
    let mut prev_cursor = (i32::MIN, i32::MIN);
    let mut prev_nav_keys = [false; 5];
    let mut cone_sent: Option<ConePts> = None;
    let mut bypass_until = Instant::now() - Duration::from_secs(10);
    // 编辑中悬停到别的文件夹：候选条目（位置+标签）与起算时间；达到 REST_DELAY_MS 后保存当前并切换
    let mut edit_cand_key: Option<(u8, i32, i32, i32, i32, String)> = None;
    let mut edit_cand_t = Instant::now();
    let mut edit_cand_checked = false;
    let sync_cone = |target: Option<ConePts>, last: &mut Option<ConePts>| {
        if *last != target {
            post_ui(UiJob::Cone(target));
            *last = target;
        }
    };

    let mut paused_hidden = false;
    loop {
        let now = Instant::now();
        // 37 免打扰共享：主程序托盘暂停悬停（30 分钟/今天）或全屏时同步暂停 Arke 悬停卡
        let cfg_now = shared_cfg();
        if plugin_paused(cfg_now) && !EDIT_ACTIVE.load(Ordering::SeqCst) {
            sync_cone(None, &mut cone_sent);
            if !paused_hidden {
                post_ui(UiJob::Hide(Some("hover")));
                paused_hidden = true;
            }
            thread::sleep(Duration::from_millis(100));
            continue;
        }
        paused_hidden = false;

        // 1) 状态快照：仅在 seq 变化时读取并克隆数据，避免空转复制字符串
        let seq = state_seq_now();
        if seq != last_seq {
            let (info, act_hwnd, _) = state_snapshot();
            last_seq = seq;
            if let Some(c) = RESOLVE_CACHE.get() { c.lock().unwrap_or_else(|e| e.into_inner()).clear(); }
            let act = info.get(&act_hwnd).or_else(|| info.values().next());
            if let Some(act) = act {
                let folder = act.active.clone();
                let sel = act.selection.clone();
                let first = last_folder.is_none() && last_sel.is_empty();
                if !EDIT_ACTIVE.load(Ordering::SeqCst) {
                    if !first && folder != last_folder {
                        if let Some(ref f) = folder {
                            if let Some(n) = folder_note(f) {
                                sync_cone(None, &mut cone_sent);
                                post_ui(UiJob::Toast(format_note_lines(&[(f.clone(), n)]), act_hwnd));
                                toast_until = Some(Instant::now() + Duration::from_secs(TOAST_SECS));
                            }
                        }
                    }
                    if !first && sel != last_sel {
                        let mut items = Vec::new();
                        for p in &sel {
                            if std::path::Path::new(p).is_dir() {
                                if let Some(n) = folder_note(p) { items.push((basename_of(p), n)); }
                            }
                        }
                        if !items.is_empty() {
                            sync_cone(None, &mut cone_sent);
                            post_ui(UiJob::Toast(format_note_lines(&items), act_hwnd));
                            toast_until = Some(Instant::now() + Duration::from_secs(TOAST_SECS));
                        }
                    }
                }
                last_folder = folder;
                last_sel = sel;
            }
        }

        // 2) 热键 Ctrl+Alt+N
        if HOTKEY_FLAG.swap(false, Ordering::SeqCst) {
            let seq0 = state_seq_now();
            request_state();
            let t_wait = Instant::now();
            while t_wait.elapsed() < Duration::from_millis(350) {
                if state_seq_now() != seq0 { break; }
                thread::sleep(Duration::from_millis(20));
            }
            let (info2, act_hwnd2, _) = state_snapshot();
            let act = info2.get(&act_hwnd2).or_else(|| info2.values().next());
            let mut text: Option<String> = None;
            if let Some(a) = act {
                let mut items = Vec::new();
                for p in &a.selection {
                    if std::path::Path::new(p).is_dir() {
                        if let Some(n) = folder_note(p) { items.push((basename_of(p), n)); }
                    }
                }
                if items.is_empty() {
                    if let Some(ref af) = a.active {
                        if let Some(n) = folder_note(af) { items.push(("当前文件夹".to_string(), n)); }
                    }
                }
                if !items.is_empty() { text = Some(format_note_lines(&items)); }
            }
            let text = text.unwrap_or_else(|| "（没有备注）".to_string());
            if !EDIT_ACTIVE.load(Ordering::SeqCst) {
                sync_cone(None, &mut cone_sent);
                post_ui(UiJob::Toast(text, act_hwnd2));
                toast_until = Some(Instant::now() + Duration::from_secs(HOTKEY_SECS));
            }
        }

        // 3) 悬停检测（快照内存命中 + 预测锥走廊 + 点击内嵌编辑保持）
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt); }
        let (cx, cy) = (pt.x, pt.y);

        // 触控点按（瞬移）或键盘方向键/Tab：绕开鼠标预测锥，保持原有行为
        if prev_cursor.0 != i32::MIN && ((cx - prev_cursor.0).abs() > 110 || (cy - prev_cursor.1).abs() > 110) {
            bypass_until = now + Duration::from_millis(1200);
        }
        prev_cursor = (cx, cy);

        // 内嵌编辑进行中：鼠标留在卡片内继续编辑；点击卡片外保存并关闭；
        // 若鼠标在其他文件夹上停留达到悬停延迟，直接保存当前编辑并由新文件夹的悬停卡顶掉旧卡
        if EDIT_ACTIVE.load(Ordering::SeqCst) {
            sync_cone(None, &mut cone_sent);
            cone.reset();
            let ov_ed = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
            let mut o_rect = RECT::default();
            if !ov_ed.is_null() { unsafe { GetWindowRect(ov_ed, &mut o_rect); } }
            let inside_card = o_rect.left <= cx && cx < o_rect.right && o_rect.top <= cy && cy < o_rect.bottom;
            let lb = unsafe { GetAsyncKeyState(0x01) } as u16 & 0x8000 != 0;
            if inside_card {
                prev_lb = lb;
                edit_cand_key = None; edit_cand_checked = false;
                thread::sleep(Duration::from_millis(25));
                continue;
            }
            if lb && !prev_lb {
                let elapsed_ok = tick_ms().saturating_sub(EDIT_STARTED_MS.load(Ordering::SeqCst)) >= 220;
                if elapsed_ok {
                    if !ov_ed.is_null() { unsafe { PostMessageW(ov_ed, WM_PLUG_SAVE, 0, 0); } }
                    edit_cand_key = None; edit_cand_checked = false;
                }
            }
            prev_lb = lb;
            if let Some(root) = root_arke_at(cx, cy) {
                let moved = cx != snap_pos.0 || cy != snap_pos.1;
                let age = now.duration_since(snap_ts).as_millis();
                if root as usize != snap_root || (snap_items.is_empty() && age >= 250) || (moved && age >= 100) || age >= 450 {
                    snap_items = do_snapshot(root, &mut uia_roots, uia, &cond, &cr);
                    snap_root = root as usize;
                    snap_ts = now;
                    snap_pos = (cx, cy);
                }
                let mut best_idx: Option<usize> = None;
                let mut best_area: i64 = i64::MAX;
                for (i, it) in snap_items.iter().enumerate() {
                    let r = it.rect;
                    if r.left <= cx && cx < r.right && r.top <= cy && cy < r.bottom {
                        let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
                        if area < best_area { best_area = area; best_idx = Some(i); }
                    }
                }
                if let Some(idx) = best_idx {
                    let e = &mut snap_items[idx];
                    let same = match &edit_cand_key {
                        Some((k, l, t, r, b, lab)) => *k == e.kind && (*l, *t, *r, *b) == (e.rect.left, e.rect.top, e.rect.right, e.rect.bottom) && lab == &e.label,
                        None => false,
                    };
                    if !same {
                        edit_cand_key = Some((e.kind, e.rect.left, e.rect.top, e.rect.right, e.rect.bottom, e.label.clone()));
                        edit_cand_t = Instant::now();
                        edit_cand_checked = false;
                    } else if !edit_cand_checked && edit_cand_t.elapsed().as_millis() >= shared_cfg().delay_ms as u128 {
                        edit_cand_checked = true;
                        let item = if e.kind == 2 {
                            let names = side_names(e, &walker, &cr);
                            if names.is_empty() { None } else { Some(HoverItem { kind: 2, hwnd: root as usize, names, rect: e.rect }) }
                        } else {
                            Some(HoverItem { kind: 1, hwnd: root as usize, names: vec![e.label.clone()], rect: e.rect })
                        };
                        if let Some(item) = item {
                            let folder = if item.kind == 2 { resolve_sidebar(&item.names) } else { resolve_folder(item.names.first().map(|s| s.as_str()).unwrap_or(""), item.hwnd) };
                            let editing_folder = edit_folder_now();
                            if let Some(f) = folder {
                                if editing_folder.as_deref() != Some(f.as_str()) && folder_note(&f).is_some() {
                                    // 保存/停编辑/隐藏卡片都在 UI 线程执行（worker 不能直接碰 thread_local OV）
                                    unsafe { SendMessageW(ov_ed, WM_PLUG_SAVE, 0, 0); }
                                    cur = Some(item);
                                    cur_key = cur.as_ref().map(|i| i.make_key());
                                    enter_t = Instant::now() - Duration::from_millis(shared_cfg().delay_ms as u64 + 50);
                                    shown_key = None;
                                    toast_until = None;
                                    cone_hold_off = false;
                                    cone.reset();
                                    sync_cone(None, &mut cone_sent);
                                    last_src_pos = (cx, cy);
                                    edit_cand_key = None; edit_cand_checked = false;
                                    prev_lb = unsafe { GetAsyncKeyState(0x01) } as u16 & 0x8000 != 0;
                                    thread::sleep(Duration::from_millis(15));
                                    continue;
                                }
                            }
                        }
                    }
                } else {
                    edit_cand_key = None; edit_cand_checked = false;
                }
            } else {
                edit_cand_key = None; edit_cand_checked = false;
            }
            thread::sleep(Duration::from_millis(30));
            continue;
        }
        edit_cand_key = None; edit_cand_checked = false;

        let ov_hwnd = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
        let mut crc = RECT::default();
        let card_visible = !ov_hwnd.is_null() && unsafe { IsWindowVisible(ov_hwnd) } != 0 && unsafe { GetWindowRect(ov_hwnd, &mut crc) } != 0;
        // 键盘导航旁路只在卡片可见时查询，隐藏态不空跑 5 次 GetAsyncKeyState
        if card_visible {
            let nav_vks = [0x26i32, 0x28, 0x25, 0x27, 0x09];
            for (i, &vk) in nav_vks.iter().enumerate() {
                let down = unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0;
                if down && !prev_nav_keys[i] { bypass_until = now + Duration::from_millis(1200); }
                prev_nav_keys[i] = down;
            }
        }
        let is_hover_card = card_visible && toast_until.is_none();
        if !is_hover_card {
            sync_cone(None, &mut cone_sent);
            cone.reset();
        }

        // 鼠标进入悬停卡内部：保持卡片，不触发背后文件夹的切换或隐藏
        if is_hover_card && crc.left <= cx && cx < crc.right && crc.top <= cy && cy < crc.bottom {
            sync_cone(None, &mut cone_sent);
            cone.reset();
            thread::sleep(Duration::from_millis(25));
            continue;
        }

        // 预测锥：顶点=鼠标刚才在源条目的位置，底边=预测锥缓存的近侧两角
        let mut force_now = false;
        if is_hover_card {
            if let Some(ref c) = cur {
                let r = c.rect;
                if r.left <= cx && cx < r.right && r.top <= cy && cy < r.bottom {
                    last_src_pos = (cx, cy);
                    cone_hold_off = false;
                }
            }
            if !cone_hold_off && now >= bypass_until {
                let now_ms = tick_ms();
                if !cone.active {
                    if last_src_pos == (0, 0) { last_src_pos = (cx, cy); }
                    cone = ConeTrack::new(last_src_pos, now_ms);
                }
                let card_rect = (crc.left, crc.top, crc.right, crc.bottom);
                match cone.update((cx, cy), card_rect, now_ms) {
                    ConeAct::Keep => {
                        let (b, c2) = cone.corners();
                        sync_cone(Some((cone.origin, b, c2)), &mut cone_sent);
                        thread::sleep(Duration::from_millis(12));
                        continue;
                    }
                    ConeAct::SwitchNow | ConeAct::DwellSwitch => {
                        cone_hold_off = true;
                        sync_cone(None, &mut cone_sent);
                        force_now = true;
                    }
                    ConeAct::Inactive => sync_cone(None, &mut cone_sent),
                }
            } else {
                cone.reset();
                sync_cone(None, &mut cone_sent);
            }
        }

        let root = match root_arke_at(cx, cy) {
            Some(r) => r,
            None => {
                sync_cone(None, &mut cone_sent);
                cone.reset();
                cone_hold_off = false;
                if cur.is_some() || shown_key.is_some() {
                    cur = None; cur_key = None; shown_key = None;
                    req_hide(Some("hover"));
                }
                if let Some(tu) = toast_until {
                    if now >= tu { req_hide(Some("toast")); toast_until = None; }
                }
                thread::sleep(Duration::from_millis(40));
                continue;
            }
        };

        let lb = unsafe { GetAsyncKeyState(0x01) } as u16 & 0x8000 != 0;
        if lb && !prev_lb {
            snap_ts = now - Duration::from_secs(60);
            if now.duration_since(last_click_q).as_secs_f64() > 0.6 {
                request_state();
                last_click_q = now;
            }
        }
        prev_lb = lb;

        let cur_rect_ok = match cur {
            Some(ref c) => { let r = c.rect; r.left <= cx && cx < r.right && r.top <= cy && cy < r.bottom }
            None => false,
        };
        // 快照节流：鼠标移动时保持 120ms 刷新；静止时从每 120ms 全量遍历 UIA 降为 450ms（非条目区）/ 1200ms（已知条目内）兜底
        let moved_since_snap = cx != snap_pos.0 || cy != snap_pos.1;
        let snap_age_ms = now.duration_since(snap_ts).as_millis();
        let snap_interval_ms = if cur_rect_ok { 1200 } else { 450 };
        if root as usize != snap_root || (snap_items.is_empty() && snap_age_ms >= 250) || (moved_since_snap && snap_age_ms >= 120) || (snap_age_ms >= snap_interval_ms) {
            snap_items = do_snapshot(root, &mut uia_roots, uia, &cond, &cr);
            snap_root = root as usize;
            snap_ts = now;
            snap_pos = (cx, cy);
        }

        let mut best_idx: Option<usize> = None;
        let mut best_area: i64 = i64::MAX;
        for (i, it) in snap_items.iter().enumerate() {
            let r = it.rect;
            if r.left <= cx && cx < r.right && r.top <= cy && cy < r.bottom {
                let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
                if area < best_area { best_area = area; best_idx = Some(i); }
            }
        }

        // 同一行且位置/标签未变时直接复用 cur（含已解析的侧栏路径名）：不重复 UIA 父链遍历、不每帧克隆 Vec<String>
        let unchanged = match (best_idx, cur.as_ref()) {
            (Some(idx), Some(c)) => {
                let e = &snap_items[idx];
                let (a, b) = (c.rect, e.rect);
                c.kind == e.kind
                    && a.left == b.left && a.top == b.top && a.right == b.right && a.bottom == b.bottom
                    && (if e.kind == 1 { c.names.first() == Some(&e.label) } else { c.names.last() == Some(&e.label) })
            }
            (None, None) => true,
            _ => false,
        };
        if !unchanged {
            let item: Option<HoverItem> = if let Some(idx) = best_idx {
                let entry = &mut snap_items[idx];
                if entry.kind == 2 {
                    let names = side_names(entry, &walker, &cr);
                    if names.is_empty() { None }
                    else { Some(HoverItem { kind: 2, hwnd: root as usize, names, rect: entry.rect }) }
                } else {
                    Some(HoverItem { kind: 1, hwnd: root as usize, names: vec![entry.label.clone()], rect: entry.rect })
                }
            } else { None };
            cur = item;
            cur_key = cur.as_ref().map(|i| i.make_key());
            enter_t = now;
            cone.reset();
            cone_hold_off = false;
            sync_cone(None, &mut cone_sent);
            if shown_key.is_some() { req_hide(Some("hover")); }
            shown_key = None;
            if cur.is_some() && !has_paths(root as usize) && now.duration_since(last_want).as_secs_f64() > 1.2 {
                request_state();
                last_want = now;
            }
        }

        let c_ref = match cur.as_ref() {
            Some(c) => c,
            None => {
                if let Some(tu) = toast_until {
                    if now >= tu { req_hide(Some("toast")); toast_until = None; }
                }
                thread::sleep(Duration::from_millis(15));
                continue;
            }
        };
        let cur_k = match cur_key.as_ref() { Some(k) => k, None => continue };
        if shown_key.as_ref().map_or(false, |sk| sk.0 == cur_k.0 && sk.1 == cur_k.1 && sk.2 == cur_k.2) {
            thread::sleep(Duration::from_millis(20));
            continue;
        }
        // 悬停延迟未到时提前短路：不在延迟期内每 5ms 白跑 resolve_folder / 读备注（条目切换时旧卡已立即隐藏）
        if !force_now && now.duration_since(enter_t).as_millis() < shared_cfg().delay_ms as u128 {
            thread::sleep(Duration::from_millis(8));
            continue;
        }
        let folder = if c_ref.kind == 2 { resolve_sidebar(&c_ref.names) } else { resolve_folder(c_ref.names.first().map(|s| s.as_str()).unwrap_or(""), c_ref.hwnd) };
        if c_ref.kind == 1 && folder.is_none() && now.duration_since(last_want).as_secs_f64() > 1.2 && (!has_paths(c_ref.hwnd) || state_age_secs() > 5.0) {
            request_state();
            last_want = now;
        }
        let note = match &folder { Some(f) => folder_note(f), None => None };
        let note = match note {
            Some(n) => n,
            None => {
                if now.duration_since(last_no_note_hide).as_secs_f64() >= 0.3 {
                    req_hide(Some("hover"));
                    last_no_note_hide = now;
                }
                thread::sleep(Duration::from_millis(20));
                continue;
            }
        };
        let text: String = if note.chars().count() > MAX_NOTE_CHARS {
            let mut t: String = note.chars().take(MAX_NOTE_CHARS).collect();
            t.push('…'); t
        } else { note };
        let fpath = folder.clone().unwrap_or_default();
        // 显示前重新读取光标，并确认光标仍停在同一悬停条目上：
        // 快照/磁盘查询可能耗时，若鼠标已滑到别的条目/空白处/别的窗口，不能把旧条目的卡弹到新光标处
        let mut tp = POINT::default();
        unsafe { GetCursorPos(&mut tp); }
        let still_on_item = c_ref.rect.left <= tp.x && tp.x < c_ref.rect.right && c_ref.rect.top <= tp.y && tp.y < c_ref.rect.bottom;
        let still_same_root = root_arke_at(tp.x, tp.y).map(|h| h as usize) == Some(root as usize);
        if !still_on_item || !still_same_root {
            snap_ts = now - Duration::from_secs(60);
            snap_pos = (i32::MIN, i32::MIN);
            thread::sleep(Duration::from_millis(5));
            continue;
        }
        post_ui(UiJob::Tip(text, fpath, tp.x, tp.y));
        shown_key = Some(cur_k.clone());
        last_src_pos = (tp.x, tp.y);
        cone_hold_off = false;
        toast_until = None;
        thread::sleep(Duration::from_millis(20));
    }
}
