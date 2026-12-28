fn start_inline_edit_ui(click: Option<(i32, i32)>) {
    let ov = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
    if ov.is_null() { return; }
    // 单次借用完成守卫判断与状态更新：编辑态不改变卡片尺寸/位置（避免跳变），输入框原地覆盖正文区
    enum EditPrep { AlreadyEditing(P), Ignore, Begin { w: i32, h: i32, er: RECT, raw: String, multiline: bool, folder: String } }
    let prep = OV.with(|o| {
        let mut r = o.borrow_mut();
        if r.editing { return EditPrep::AlreadyEditing(r.edit); }
        if r.folder.is_empty() || r.mode != "hover" { return EditPrep::Ignore; }
        r.pre_edit_h = r.h;
        r.pre_edit_w = r.w;
        let er = edit_box_rect(&r);
        let sc = if r.scale > 0.2 { r.scale } else { 1.0 };
        let line_h = (((BASE_FONT_PX * sc) * LINE_H_K).ceil()) as i32;
        let multiline = (er.bottom - er.top) > line_h + line_h / 2;
        r.edit_started_ms = tick_ms();
        EditPrep::Begin { w: r.w, h: r.h, er, raw: r.text.clone(), multiline, folder: r.folder.clone() }
    });
    let (w, h, er, raw, multiline, folder) = match prep {
        EditPrep::AlreadyEditing(edit) => { if !edit.is_null() { unsafe { SetFocus(edit); } } return; }
        EditPrep::Ignore => return,
        EditPrep::Begin { w, h, er, raw, multiline, folder } => (w, h, er, raw, multiline, folder),
    };
    resize_overlay(w, h);

    unsafe {
        // 临时允许卡片获得焦点以便键盘输入；退出编辑时恢复 NOACTIVATE
        let ex = GetWindowLongPtrW(ov, GWL_EXSTYLE_PLUG) as u32;
        SetWindowLongPtrW(ov, GWL_EXSTYLE_PLUG, (ex & !0x0800_0000) as isize);

        let cls = wide("EDIT");
        let raw_one = raw.replace(['\r', '\n'], " ");
        let t = wide(if multiline { &raw } else { &raw_one });
        // 无边框、同字体同底色：单行横向滚动 / 多行自动换行（Enter 已在子类过程拦截保存）
        let style: u32 = 0x5000_0000 | if multiline { 0x0004 } else { 0x0080 };
        let edit = CreateWindowExW(
            0, cls.as_ptr(), t.as_ptr(), style,
            er.left, er.top, (er.right - er.left).max(40), (er.bottom - er.top).max(20),
            ov, ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null_mut(),
        );
        if edit.is_null() {
            SetWindowLongPtrW(ov, GWL_EXSTYLE_PLUG, ex as isize);
            resize_overlay(w, h);
            return;
        }
        SendMessageW(edit, 0x0030, shared_font(card_scale()) as usize, 1);
        SendMessageW(edit, 0x00D3, 3, 0); // EM_SETMARGINS 0：文字起点与卡片正文对齐
        let old = SetWindowLongPtrW(edit, GWLP_WNDPROC_PLUG, plug_edit_proc as *const () as isize);
        EDIT_OLD_PROC.store(old, Ordering::Relaxed);
        let cfg_e = shared_cfg();
        let dark_e = plugin_is_dark(cfg_e);
        let bg_hex = if dark_e { 0x1F2025u32 } else { 0xFFFFFFu32 };
        let brush = CreateSolidBrush(rgb_hex(bg_hex));
        let started_ms = tick_ms();
        OV.with(|o| {
            let mut r = o.borrow_mut();
            r.editing = true; r.edit = edit; r.edit_brush = brush; r.flash.clear(); r.edit_started_ms = started_ms;
        });
        EDIT_STARTED_MS.store(started_ms, Ordering::SeqCst);
        set_edit_folder(Some(folder));
        EDIT_ACTIVE.store(true, Ordering::SeqCst);
        let cur_tid = edit_focus_gdi::GetCurrentThreadId();
        let fg_tid = edit_focus_gdi::GetWindowThreadProcessId(GetForegroundWindow(), ptr::null_mut());
        if fg_tid != 0 && fg_tid != cur_tid { edit_focus_gdi::AttachThreadInput(cur_tid, fg_tid, 1); }
        SetForegroundWindow(ov);
        SetFocus(edit);
        if fg_tid != 0 && fg_tid != cur_tid { edit_focus_gdi::AttachThreadInput(cur_tid, fg_tid, 0); }
        // 点击正文哪一处，光标就落在哪一处（转发原生左键按下/抬起）；点击框外则落到末尾
        let lp_opt = click.and_then(|(cx, cy)| edit_click_lparam(er, cx, cy));
        if let Some(lp) = lp_opt {
            SendMessageW(edit, 0x0201 /*WM_LBUTTONDOWN*/, 1, lp);
            SendMessageW(edit, 0x0202 /*WM_LBUTTONUP*/, 0, lp);
        } else {
            SendMessageW(edit, 0x00B1, (-1isize) as usize, -1);
        }
        InvalidateRect(ov, ptr::null(), 0);
    }
}

fn stop_inline_edit_ui() {
    let ov = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
    let (was_editing, edit, brush, pre_h, w) = OV.with(|o| {
        let mut r = o.borrow_mut();
        if !r.editing { return (false, r.edit, r.edit_brush, r.pre_edit_h, r.w); }
        let pw = if r.pre_edit_w >= 20 { r.pre_edit_w } else { r.w };
        r.w = pw;
        (true, r.edit, r.edit_brush, r.pre_edit_h, pw)
    });
    if !was_editing { return; }
    EDIT_ACTIVE.store(false, Ordering::SeqCst);
    EDIT_STARTED_MS.store(0, Ordering::SeqCst);
    set_edit_folder(None);
    OV.with(|o| {
        let mut r = o.borrow_mut();
        r.editing = false; r.edit = ptr::null_mut(); r.edit_brush = ptr::null_mut();
    });
    unsafe {
        if !edit.is_null() { DestroyWindow(edit); }
        EDIT_OLD_PROC.store(0, Ordering::Relaxed);
        if !brush.is_null() { DeleteObject(brush); }
        if !ov.is_null() {
            let ex = GetWindowLongPtrW(ov, GWL_EXSTYLE_PLUG) as u32;
            SetWindowLongPtrW(ov, GWL_EXSTYLE_PLUG, (ex | 0x0800_0000) as isize);
            resize_overlay(w, pre_h);
        }
    }
}

static SAVE_TX: OnceLock<mpsc::Sender<(String, String)>> = OnceLock::new();

/// 串行化后台写盘队列：单个常驻工作线程顺序调用主程序 --set，避免每次保存新建线程与进程洪峰；
/// 同一批排队里同一目录只保留最后一次文本（合并），从根上杜绝同目录并发写的乱序覆盖。
fn enqueue_save_note(folder: String, clean: String) {
    let tx = SAVE_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, String)>();
        thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut batch: Vec<(String, String)> = vec![first];
                while let Ok((f, n)) = rx.try_recv() {
                    if let Some(slot) = batch.iter_mut().find(|(bf, _)| bf == &f) {
                        slot.1 = n;
                    } else {
                        batch.push((f, n));
                    }
                }
                for (f, n) in batch {
                    if let Some(cache) = NOTE_CACHE.get() {
                        cache.lock().unwrap_or_else(|e| e.into_inner()).remove(&f);
                    }
                    let mut ok = false;
                    if let Some(exe_path) = locate_main_exe() {
                        let st = Command::new(exe_path)
                            .arg("--set").arg(&f).arg(&n)
                            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
                            .status();
                        ok = st.map(|s| s.success()).unwrap_or(false);
                    }
                    if let Some(cache) = NOTE_CACHE.get() {
                        cache.lock().unwrap_or_else(|e| e.into_inner()).remove(&f);
                    }
                    let fresh = folder_note(&f);
                    post_ui(UiJob::SavedDone(f, fresh, ok));
                }
            }
        });
        tx
    });
    let _ = tx.send((folder, clean));
}

fn copy_text_plug(text: &str) -> bool {
    let mut u16s: Vec<u16> = text.encode_utf16().collect();
    u16s.push(0);
    unsafe {
        if OpenClipboard(ptr::null_mut()) == 0 { return false; }
        EmptyClipboard();
        let bytes = u16s.len() * 2;
        let mem = GlobalAlloc(0x0002 /*GMEM_MOVEABLE*/, bytes);
        if mem.is_null() { CloseClipboard(); return false; }
        let p = GlobalLock(mem);
        if p.is_null() { CloseClipboard(); return false; }
        ptr::copy_nonoverlapping(u16s.as_ptr(), p as *mut u16, u16s.len());
        GlobalUnlock(mem);
        let ok = !SetClipboardData(13 /*CF_UNICODETEXT*/, mem).is_null();
        CloseClipboard();
        ok
    }
}

fn card_context_menu_plug(ov: HWND) {
    let (folder, note) = OV.with(|o| { let r = o.borrow(); (r.folder.clone(), r.text.clone()) });
    if folder.is_empty() { return; }
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() { return; }
        for (label, id) in [("编辑备注", 1usize), ("复制备注", 2), ("复制路径", 3)] {
            let w = wide(label);
            AppendMenuW(menu, 0, id, w.as_ptr());
        }
        AppendMenuW(menu, 0x0800, 0, ptr::null());
        let wd = wide("删除备注");
        AppendMenuW(menu, 0, 4usize, wd.as_ptr());
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(ov);
        let cmd = TrackPopupMenu(menu, 0x0100 | 0x0002, pt.x, pt.y, 0, ov, ptr::null());
        DestroyMenu(menu);
        PostMessageW(ov, 0, 0, 0);
        match cmd {
            1 => start_inline_edit_ui(None),
            2 => { let _ = copy_text_plug(&note); }
            3 => { let _ = copy_text_plug(&folder); }
            4 => {
                let f = folder.clone();
                thread::spawn(move || {
                    if let Some(cache) = NOTE_CACHE.get() { cache.lock().unwrap_or_else(|e| e.into_inner()).remove(&f); }
                    if let Some(exe) = locate_main_exe() {
                        let _ = Command::new(exe).arg("--delete").arg(&f)
                            .creation_flags(0x0800_0000)
                            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                    }
                    if let Some(cache) = NOTE_CACHE.get() { cache.lock().unwrap_or_else(|e| e.into_inner()).remove(&f); }
                });
                hide_card(Some("hover"));
            }
            _ => {}
        }
    }
}

fn do_save_edit_ui() {
    let ov = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
    let (folder, edit) = match OV.with(|o| {
        let r = o.borrow();
        if !r.editing || r.edit.is_null() { None } else { Some((r.folder.clone(), r.edit)) }
    }) {
        Some(v) => v,
        None => return,
    };
    let raw = read_edit_text(edit);
    let clean = sanitize_note_local(&raw);
    stop_inline_edit_ui();

    if let Some(cache) = NOTE_CACHE.get() {
        cache.lock().unwrap_or_else(|e| e.into_inner()).remove(&folder);
    }
    // 保存即关闭卡片（不在屏幕上残留提示条），后台串行队列调用主程序官方 CLI 完成无损写入与撤销记录
    unsafe { KillTimer(ov, 1); }
    hide_card(Some("hover"));
    enqueue_save_note(folder, clean);
}

fn on_saved_done(folder: &str, fresh: Option<String>, ok: bool) {
    let ov = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
    let update = OV.with(|o| {
        let r = o.borrow();
        r.visible && r.mode == "hover" && r.folder == folder && !r.editing
    });
    if !update { return; }
    let mut rc = RECT::default();
    unsafe { GetWindowRect(ov, &mut rc); }
    let center_x = rc.left + (rc.right - rc.left).max(1) / 2;
    let center_y = rc.top + (rc.bottom - rc.top).max(1) / 2;
    let s = scale_for_point(center_x, center_y);
    let (_, _, sw, _) = work_area_for_point(center_x, center_y);
    if !ok {
        OV.with(|o| { let mut r = o.borrow_mut(); r.flash = "未写入成功，再点卡片可重试".to_string(); r.flash_ok = false; });
        let old_txt = fresh.unwrap_or_default();
        place_card(&old_txt, measure_tip(&old_txt, true, s, sw), rc.left, rc.top, "hover", folder, s);
        unsafe { KillTimer(ov, 1); SetTimer(ov, 1, 3000, ptr::null_mut()); }
        return;
    }
    let new_txt = fresh.unwrap_or_default();
    if new_txt.is_empty() {
        OV.with(|o| { o.borrow_mut().text = "（备注已清空，点击可重新填写）".to_string(); });
        let t = OV.with(|o| o.borrow().text.clone());
        OV.with(|o| { let mut r = o.borrow_mut(); r.flash = "✓ 已保存（空备注）".to_string(); r.flash_ok = true; });
        place_card(&t, measure_tip(&t, true, s, sw), rc.left, rc.top, "hover", folder, s);
        OV.with(|o| { let mut r = o.borrow_mut(); r.flash = "✓ 已保存".to_string(); r.flash_ok = true; });
    } else {
        place_card(&new_txt, measure_tip(&new_txt, true, s, sw), rc.left, rc.top, "hover", folder, s);
        OV.with(|o| { let mut r = o.borrow_mut(); r.flash = "✓ 已保存".to_string(); r.flash_ok = true; });
        unsafe { KillTimer(ov, 1); SetTimer(ov, 1, 1700, ptr::null_mut()); }
    }
    unsafe { InvalidateRect(ov, ptr::null(), 0); }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: usize, _lp: isize) -> isize {
    unsafe {
        match msg {
            WM_UI => {
                if let Some(rx) = UI_RX.get() {
                    loop {
                        let job = { rx.lock().unwrap_or_else(|e| e.into_inner()).try_recv() };
                        match job {
                            Ok(UiJob::Tip(t, f, x, y)) => show_tip(&t, &f, x, y),
                            Ok(UiJob::Toast(t, h)) => show_toast(&t, h as HWND),
                            Ok(UiJob::Hide(m)) => hide_card(m),
                            Ok(UiJob::Cone(pts)) => match pts {
                                Some((a, b, c)) => draw_cone_layer(a, b, c),
                                None => hide_cone_layer(),
                            },
                            Ok(UiJob::SavedDone(f, n, ok)) => on_saved_done(&f, n, ok),
                            Err(_) => break,
                        }
                    }
                }
                0
            }
            WM_PAINT => {
                let mut ps = [0u8; 80];
                let hdc = BeginPaint(hwnd, ps.as_mut_ptr() as *mut c_void);
                let (ov_now, vis) = { let ov_h = OVERLAY_HWND.load(Ordering::SeqCst); (ov_h == hwnd as isize, OV.with(|o| o.borrow().visible)) };
                if ov_now && vis { draw_card(hdc); }
                EndPaint(hwnd, ps.as_ptr() as *const c_void);
                0
            }
            WM_NCHITTEST => {
                // 悬停备注卡本体可接收鼠标点击；隐藏控制窗口保持穿透
                if hwnd as isize == OVERLAY_HWND.load(Ordering::SeqCst) { 1 } else { -1 }
            }
            WM_MOUSEACTIVATE => {
                if EDIT_ACTIVE.load(Ordering::SeqCst) { DefWindowProcW(hwnd, msg, wp, _lp) } else { 3 }
            }
            WM_MOUSEMOVE_MSG => {
                if hwnd as isize == OVERLAY_HWND.load(Ordering::SeqCst) {
                    static HAND_CUR: OnceLock<usize> = OnceLock::new();
                    let hc = *HAND_CUR.get_or_init(|| LoadCursorW(ptr::null_mut(), 32649usize as *const u16) as usize);
                    SetCursor(hc as P);
                    return 0;
                }
                DefWindowProcW(hwnd, msg, wp, _lp)
            }
            WM_LBUTTONUP_MSG => {
                if hwnd as isize == OVERLAY_HWND.load(Ordering::SeqCst) {
                    let x = (_lp & 0xFFFF) as i16 as i32;
                    let y = ((_lp >> 16) & 0xFFFF) as i16 as i32;
                    if EDIT_ACTIVE.load(Ordering::SeqCst) {
                        let edit_hwnd = OV.with(|o| o.borrow().edit);
                        if !edit_hwnd.is_null() { SetFocus(edit_hwnd); }
                    } else {
                        start_inline_edit_ui(Some((x, y)));
                    }
                    return 0;
                }
                DefWindowProcW(hwnd, msg, wp, _lp)
            }
            0x0205 => { // WM_RBUTTONUP：卡片右键小菜单（编辑 / 复制备注 / 复制路径 / 删除备注）
                if hwnd as isize == OVERLAY_HWND.load(Ordering::SeqCst) && !EDIT_ACTIVE.load(Ordering::SeqCst) {
                    card_context_menu_plug(hwnd);
                    return 0;
                }
                DefWindowProcW(hwnd, msg, wp, _lp)
            }
            WM_CTLCOLOREDIT_MSG => {
                let brush = OV.with(|o| o.borrow().edit_brush);
                let cfg_c = shared_cfg();
                let dark_c = plugin_is_dark(cfg_c);
                let bg_hex = if dark_c { 0x1F2025u32 } else { 0xFFFFFFu32 };
                let tx_hex = if dark_c { 0xECEEF2u32 } else { 0x1F2329u32 };
                SetTextColor(wp as HDC, rgb_hex(tx_hex));
                SetBkColor(wp as HDC, rgb_hex(bg_hex));
                if !brush.is_null() { brush as isize } else { DefWindowProcW(hwnd, msg, wp, _lp) }
            }
            WM_PLUG_SAVE => { do_save_edit_ui(); 0 }
            WM_PLUG_CANCEL => { stop_inline_edit_ui(); hide_card(Some("hover")); 0 }
            WM_TIMER_MSG => {
                if wp == 1 {
                    KillTimer(hwnd, 1);
                    OV.with(|o| { o.borrow_mut().flash.clear(); });
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_HOTKEY => { HOTKEY_FLAG.store(true, Ordering::SeqCst); 0 }
            WM_CLOSE => {
                if EDIT_ACTIVE.load(Ordering::SeqCst) { stop_inline_edit_ui(); }
                hide_cone_layer();
                DestroyWindow(hwnd); 0
            }
            WM_DESTROY => {
                if hwnd as isize == CONTROL_HWND.load(Ordering::SeqCst) {
                    cleanup_gdi();
                    PostQuitMessage(0);
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, _lp),
        }
    }
}

