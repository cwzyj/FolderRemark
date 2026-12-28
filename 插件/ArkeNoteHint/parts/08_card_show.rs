fn place_card(text: &str, size: (i32, i32, i32, i32, i32), left: i32, top: i32, mode: &'static str, folder: &str, s: f32) {
    let (_, _, w, h) = (left, top, size.0, size.1);
    let s = if s > 0.2 { s } else { 1.0 };
    // 按卡片所在显示器的工作区夹紧：支持负坐标/副屏/任务栏在左或上，不再写死主屏 (0,0)
    let (wl, wt, sw, sh) = work_area_for_point(left + w / 2, top + h / 2);
    let margin = (8.0 * s).round() as i32;
    let min_l = wl + margin;
    let max_l = (wl + sw - margin - w).max(min_l);
    let min_t = wt + margin;
    let max_t = (wt + sh - margin - h).max(min_t);
    let left = left.clamp(min_l, max_l);
    let top = top.clamp(min_t, max_t);
    OV.with(|o| {
        let mut r = o.borrow_mut();
        r.text = text.to_string(); r.w = w; r.h = h;
        r.pad_x = size.2; r.pad_y = size.3; r.body_h = size.4; r.mode = mode;
        r.folder = folder.to_string();
        r.scale = s;
    });
    let ov = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
    let need_rgn = GDI.with(|g| {
        let mut r = g.borrow_mut();
        if r.rgn_w != w || r.rgn_h != h { r.rgn_w = w; r.rgn_h = h; true } else { false }
    });
    unsafe {
        if need_rgn {
            let hrgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, (16.0 * s).round() as i32, (16.0 * s).round() as i32);
            SetWindowRgn(ov, hrgn, 1); // 系统接管 hrgn 所有权
        }
        SetWindowPos(ov, (-1isize) as HWND, left, top, w, h, 0x0010 | 0x0040);
        // 40 玻璃质感：与主程序一致的微透明（CardOpacity，默认 94%）
        let _ = SetLayeredWindowAttributes(ov, 0, plugin_layer_alpha(shared_cfg().opacity), 2);
    }
    let was_vis = OV.with(|o| o.borrow().visible);
    if !was_vis {
        unsafe { ShowWindow(ov, 4); } // SW_SHOWNOACTIVATE
        OV.with(|o| o.borrow_mut().visible = true);
    }
    unsafe {
        InvalidateRect(ov, ptr::null(), 0);
        // 同步画完首帧再返回，快速滑过时不会出现「只有框没有文字」的空白卡片
        UpdateWindow(ov);
    }
}

fn show_tip(text: &str, folder: &str, fallback_x: i32, fallback_y: i32) {
    // 关键：Tip 是经 UI 消息队列异步处理的，worker 发消息时捕获的坐标可能已过期。
    // 真正落位前在 UI 线程重读当前光标，保证卡片永远按此刻光标套固定公式弹出。
    let mut cp = POINT { x: fallback_x, y: fallback_y };
    unsafe {
        let mut now = POINT::default();
        if GetCursorPos(&mut now) != 0 && (now.x != 0 || now.y != 0) { cp = now; }
    }
    // 按光标所在显示器实时算倍率/工作区，尺寸与主程序悬停卡一致，换屏/改缩放即时生效
    let (_, _, work_w, _) = work_area_for_point(cp.x, cp.y);
    let s = scale_for_point(cp.x, cp.y);
    let size = measure_tip(text, true, s, work_w);
    let (left, top) = place_popup_formula(cp.x, cp.y, size.0, size.1, s);
    place_card(text, size, left, top, "hover", folder, s);
}

fn show_toast(text: &str, hwnd: HWND) {
    let mut anchor = POINT::default();
    unsafe { GetCursorPos(&mut anchor); }
    let mut rc = RECT::default();
    let has_rc = !hwnd.is_null() && unsafe { GetWindowRect(hwnd, &mut rc) } != 0;
    let (rx, ry) = if has_rc { (rc.left + (rc.right - rc.left) / 2, rc.top + (rc.bottom - rc.top) / 2) } else { (anchor.x, anchor.y) };
    let s = scale_for_point(rx, ry);
    let (wl, wt, sw, sh) = work_area_for_point(rx, ry);
    let size = measure_tip(text, false, s, sw);
    let mut left = wl + sw - size.0 - (36.0 * s).round() as i32;
    let mut top = wt + sh - size.1 - (96.0 * s).round() as i32;
    if has_rc {
        left = rc.right - size.0 - (26.0 * s).round() as i32;
        top = rc.bottom - size.1 - (72.0 * s).round() as i32;
        if left < rc.left + 12 { left = rc.left + 12; }
        if top < rc.top + 12 { top = rc.top + 12; }
    }
    place_card(text, size, left, top, "toast", "", s);
}

fn hide_card(mode: Option<&str>) {
    let (vis, cur_mode) = OV.with(|o| { let r = o.borrow(); (r.visible, r.mode) });
    if !vis { return; }
    if let Some(m) = mode { if cur_mode != m { return; } }
    let ov = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
    unsafe { ShowWindow(ov, 0); }
    OV.with(|o| { let mut r = o.borrow_mut(); r.visible = false; r.mode = ""; });
    hide_cone_layer();
}

// ---------------- 内嵌直接编辑：点击卡片任意处即改，Enter 直接写盘，Esc 取消，零确认步骤 ----------------

fn resize_overlay(w: i32, h: i32) {
    let s = card_scale();
    let ov = OVERLAY_HWND.load(Ordering::SeqCst) as HWND;
    if ov.is_null() { return; }
    let need_rgn = GDI.with(|g| {
        let mut r = g.borrow_mut();
        if r.rgn_w != w || r.rgn_h != h { r.rgn_w = w; r.rgn_h = h; true } else { false }
    });
    unsafe {
        if need_rgn {
            let hrgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, (16.0 * s).round() as i32, (16.0 * s).round() as i32);
            SetWindowRgn(ov, hrgn, 1);
        }
        SetWindowPos(ov, (-1isize) as HWND, 0, 0, w, h, 0x0002 | 0x0010); // SWP_NOMOVE | SWP_NOACTIVATE
        InvalidateRect(ov, ptr::null(), 0);
    }
}

fn read_edit_text(edit: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(edit);
        if n <= 0 { return String::new(); }
        let mut buf: Vec<u16> = vec![0u16; (n as usize) + 2];
        let got = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..(got.max(0) as usize)])
    }
}

fn sanitize_note_local(raw: &str) -> String {
    let single: String = raw.chars().map(|c| if c == '\r' || c == '\n' || c == '\t' { ' ' } else { c }).collect();
    single.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn locate_main_exe() -> Option<std::path::PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors() {
            let cand = anc.join("应用").join("FolderRemark.exe");
            if cand.is_file() { return Some(cand); }
        }
    }
    None
}

fn plugin_edit_context_menu(edit: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() { return; }
        for (label, id) in [("撤销", 1usize), ("剪切", 2), ("复制", 3), ("粘贴", 4), ("删除", 5), ("全选", 6)] {
            let w = wide(label);
            AppendMenuW(menu, 0, id, w.as_ptr());
            if id == 1 || id == 5 { AppendMenuW(menu, 0x0800, 0, ptr::null()); }
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(GetParent(edit));
        let cmd = TrackPopupMenu(menu, 0x0100 | 0x0002, pt.x, pt.y, 0, edit, ptr::null());
        DestroyMenu(menu);
        PostMessageW(edit, 0, 0, 0);
        match cmd {
            1 => { SendMessageW(edit, 0x00C7, 0, 0); }
            2 => { SendMessageW(edit, 0x0300, 0, 0); }
            3 => { SendMessageW(edit, 0x0301, 0, 0); }
            4 => { SendMessageW(edit, 0x0302, 0, 0); }
            5 => { SendMessageW(edit, 0x0303, 0, 0); }
            6 => { SendMessageW(edit, 0x00B1, 0, -1); }
            _ => {}
        }
    }
}

extern "system" fn plug_edit_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        let composing = plugin_ime_composing(hwnd);
        if msg == WM_KEYDOWN_MSG || msg == 0x0104 {
            if !composing {
                if wp as u32 == 0x41 && (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0 {
                    SendMessageW(hwnd, 0x00B1, 0, -1);
                    return 0;
                }
                if wp as u32 == 0x0D {
                    let p = GetParent(hwnd);
                    if !p.is_null() { PostMessageW(p, WM_PLUG_SAVE, 0, 0); }
                    return 0;
                }
                if wp as u32 == 0x1B {
                    let p = GetParent(hwnd);
                    if !p.is_null() { PostMessageW(p, WM_PLUG_CANCEL, 0, 0); }
                    return 0;
                }
            }
        }
        if msg == 0x007B { // WM_CONTEXTMENU
            plugin_edit_context_menu(hwnd);
            return 0;
        }
        let old = EDIT_OLD_PROC.load(Ordering::Relaxed);
        if old != 0 { CallWindowProcW(old, hwnd, msg, wp, lp) } else { DefWindowProcW(hwnd, msg, wp, lp) }
    }
}
