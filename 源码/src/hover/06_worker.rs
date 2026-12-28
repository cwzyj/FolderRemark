pub unsafe fn hover_worker() {
    // 确保卡片窗口按 PerMonitorV2 创建（GetDpiForWindow=192、坐标与客户区尺寸 1:1，不被 DWM 二次位图放大）
    SetThreadDpiAwarenessContext(-4);
    let _ = CoInitializeEx(null_mut(), 2); // COINIT_APARTMENTTHREADED
    let sp: *mut HoverCardState = hover_worker_state_new();
    let hinst = GetModuleHandleW(null_mut());
    let cls = wide("FolderRemarkHoverCard");
    let wc = WNDCLASSEXW {
        cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0x00020000, // CS_DROPSHADOW
        wnd_proc: hover_card_proc as *const () as usize,
        cls_extra: 0,
        wnd_extra: 0,
        inst: hinst,
        icon: null_mut(),
        cursor: null_mut(),
        background: null_mut(),
        menu_name: null(),
        class_name: cls.as_ptr(),
        icon_sm: null_mut(),
    };
    RegisterClassExW(&wc);
    let title = wide("FolderRemarkHoverCard");
    // TOOLWINDOW | NOACTIVATE | TOPMOST | LAYERED（玻璃微透明，可点击、不抢焦点）
    let exstyle = 0x0000_0080 | 0x0000_0008 | 0x0800_0000 | 0x0008_0000;
    let card = CreateWindowExW(exstyle, cls.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hinst, null_mut());
    if card.is_null() {
        return;
    }
    SetWindowLongPtrW(card, GWLP_USERDATA, sp as isize);
    let corner: u32 = 2;
    let _ = DwmSetWindowAttribute(card, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const u32 as *const c_void, 4);

    let mut uia: *mut c_void = null_mut();
    if CoCreateInstance(&CLSID_CUIAUTOMATION, null_mut(), 1, &IID_IUIAUTOMATION, &mut uia) < 0 {
        uia = null_mut();
    }
    let mut walker: *mut c_void = null_mut();
    if !uia.is_null() {
        let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = com_fn(uia, 14);
        if f(uia, &mut walker) < 0 {
            walker = null_mut();
        }
    }
    let mut cache = HoverCache {
        known: HashMap::new(),
        known_t: None,
        quick: HashMap::new(),
        quick_t: None,
        win_cache: HashMap::new(),
        note_cache: HashMap::new(),
        shell: null_mut(),
    };
    let mut cur: Option<HoverItem> = None;
    let mut enter_t = Instant::now();
    let mut shown: Option<HoverItem> = None;
    let mut last_q = Instant::now() - Duration::from_secs(1);
    let mut last_pos = (i32::MIN, i32::MIN);
    let mut cur_note: Option<String> = None;
    let mut cur_folder: Option<String> = None;
    let mut last_resolve = Instant::now() - Duration::from_secs(10);
    let mut delay = hover_delay_ms();
    let mut delay_t = Instant::now();
    let mut leave_since: Option<Instant> = None;
    let mut last_live = Instant::now() - Duration::from_secs(5);
    let mut live_stats = String::new();
    let mut live_stale = String::new();

    let mut preview_until: Option<Instant> = None;
    let mut cone = ConeState::new((0, 0), 0);
    cone.reset();
    let mut cone_hold_off = false;
    let mut last_src_pos = (0i32, 0i32);
    let mut prev_cursor_pos = (i32::MIN, i32::MIN);
    let mut last_move_t = Instant::now();
    let mut prev_nav_keys = [false; 5];
    let mut cone_layer = ConeLayer::new();
    let mut edit_prev_lb = false;
    // 编辑中悬停到别的文件夹：记录候选条目与起算时间；达到悬停延迟后保存当前备注并顶掉旧卡
    let mut edit_cand: Option<EditCandidate> = None;
    let mut edit_cand_t = Instant::now();
    let mut edit_cand_checked = false;
    let mut last_fgchk = Instant::now() - Duration::from_secs(5);
    let mut fg_full = false;
    loop {
        hover_pump();
        if hover_worker_preview_tick(card, sp, &mut preview_until) { continue; }
        if delay_t.elapsed() >= Duration::from_millis(500) {
            delay = hover_delay_ms();
            delay_t = Instant::now();
        }
        // 10 免打扰：手动暂停（托盘 30 分钟/今天）或前台全屏应用时隐藏卡片与预测锥；
        // 编辑中不打断用户，等这次编辑自然结束
        let paused_now = hover_is_paused();
        if !paused_now && last_fgchk.elapsed() >= Duration::from_millis(300) {
            last_fgchk = Instant::now();
            fg_full = uiscale::foreground_is_fullscreen();
        } else if paused_now {
            fg_full = false;
        }
        if !(*sp).editing && (paused_now || fg_full) {
            hover_worker_clear_card(card, sp, &mut cone, &mut cone_layer, &mut cone_hold_off, &mut cur, &mut shown, &mut cur_note, &mut cur_folder, &mut leave_since);
            edit_cand = None;
            edit_cand_checked = false;
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        if !HOVER_NOTE_ON.load(Ordering::Relaxed) {
            hover_worker_clear_card(card, sp, &mut cone, &mut cone_layer, &mut cone_hold_off, &mut cur, &mut shown, &mut cur_note, &mut cur_folder, &mut leave_since);
            std::thread::sleep(Duration::from_millis(160));
            continue;
        }
        let (cx, cy, cursor_moved) = hover_worker_cursor_state(&mut prev_cursor_pos, &mut last_move_t);
        // 卡片内嵌编辑进行中：鼠标留在卡片内保持编辑；点击卡片外保存并消失；
        // 若鼠标在其他文件夹上停留达到悬停延迟，则直接保存当前编辑并由新文件夹的悬停卡顶掉旧卡
        if (*sp).editing {
            let mut ev = EditVars {
                sp, card, cx, cy, delay,
                cone: &mut cone, cone_layer: &mut cone_layer, cone_hold_off: &mut cone_hold_off, leave_since: &mut leave_since,
                cache: &mut cache, uia, walker,
                edit_prev_lb: &mut edit_prev_lb, edit_cand: &mut edit_cand, edit_cand_t: &mut edit_cand_t, edit_cand_checked: &mut edit_cand_checked,
                last_pos: &mut last_pos, last_q: &mut last_q, last_resolve: &mut last_resolve, last_live: &mut last_live,
                live_stats: &mut live_stats, live_stale: &mut live_stale, cur: &mut cur, cur_folder: &mut cur_folder, cur_note: &mut cur_note,
                enter_t: &mut enter_t, shown: &mut shown, last_src_pos: &mut last_src_pos,
            };
            if hover_worker_edit_branch(&mut ev) { continue; }
        } else {
            edit_prev_lb = edit_focus_ffi::GetAsyncKeyState(0x01) as u16 & 0x8000 != 0;
        }
        // 每次迭代只取一次卡片屏幕矩形，供卡片内命中判断与预测锥共用
        let mut crc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let has_card_rect = (*sp).visible && GetWindowRect(card, &mut crc) != 0;
        // 鼠标已进入卡片矩形：保持卡片显示并暂停切换判断，允许点击编辑
        if has_card_rect && rect_contains(&crc, cx, cy) {
            cone_layer.hide();
            cone.reset();
            leave_since = None;
            hover_worker_sleep_ms(cursor_moved, &last_move_t, 20, 40, 80);
            continue;
        }
        // ---------------- 预测锥（安全三角）判断 ----------------
        let cone_step = hover_worker_cone_step(sp, cx, cy, &crc, &mut cone, &mut cone_layer, &mut cone_hold_off, &mut prev_nav_keys, &mut last_src_pos, &shown);
        if cone_step == 0 { continue; }
        let force_switch_now = cone_step == 1;
        let root_opt = explorer_root_at(cx, cy);
        if root_opt.is_none() {
            // 离开资源管理器但卡片可见：给 650ms 走廊宽限让用户把鼠标移进卡片；移出预测锥则立即切换/隐藏
            if (*sp).visible && shown.is_some() && !force_switch_now {
                let within_grace = match leave_since {
                    Some(t) => t.elapsed() < Duration::from_millis(650),
                    None => { leave_since = Some(Instant::now()); true }
                };
                if within_grace {
                    hover_worker_sleep_ms(cursor_moved, &last_move_t, 20, 40, 60);
                    continue;
                }
            }
            cone_layer.hide();
            cone.reset();
            cone_hold_off = false;
            cur = None;
            shown = None;
            cur_note = None;
            cur_folder = None;
            leave_since = None;
            (*sp).dismissed_folder = None;
            hover_hide_card(card, sp);
            hover_worker_sleep_ms(cursor_moved, &last_move_t, 20, 60, 200);
            continue;
        }
        leave_since = None;
        let root = match root_opt { Some(r) => r, None => continue };
        if walker.is_null() {
            hover_worker_sleep_ms(cursor_moved, &last_move_t, 60, 120, 200);
            continue;
        }
        let dpi_card = GetDpiForWindow(card);
        let dpi = if dpi_card > 0 { dpi_card } else { GetDpiForWindow(root) };
        // 自适应倍率在真正落位前按最终光标坐标重新计算（见下方 show_scale）；
        // 这里不再用循环开头可能过期的光标算一次无用值
        let moved = cx != last_pos.0 || cy != last_pos.1;
        let q_interval = if moved { 12 } else if cur.is_some() { 1500 } else { 600 };
        if last_q.elapsed() >= Duration::from_millis(q_interval) {
            last_q = Instant::now();
            last_pos = (cx, cy);
            let item = hover_item_at(uia, walker, root, cx, cy);
            if item != cur {
                cur = item;
                enter_t = Instant::now();
                cur_note = None;
                cur_folder = None;
                last_resolve = Instant::now() - Duration::from_secs(10);
                last_live = Instant::now() - Duration::from_secs(5);
                cone.reset();
                cone_hold_off = false;
                if shown.is_some() {
                    shown = None;
                    hover_hide_card(card, sp);
                }
            }
        }
        if cur.is_none() {
            (*sp).dismissed_folder = None;
            hover_hide_card(card, sp);
            hover_worker_sleep_ms(cursor_moved, &last_move_t, 20, 60, 200);
            continue;
        }
        if cur_folder.is_none() || last_resolve.elapsed() >= Duration::from_secs(3) {
            last_resolve = Instant::now();
            let Some(item_ref) = cur.as_ref() else { continue; };
            let folder = match item_ref.kind {
                HoverKind::Side => resolve_tree(&item_ref.names, &mut cache),
                HoverKind::List => resolve_list(item_ref.names.first().map(|s| s.as_str()).unwrap_or(""), item_ref.hwnd, &mut cache),
            };
            if folder != cur_folder {
                cur_folder = folder;
                cur_note = None;
                last_live = Instant::now() - Duration::from_secs(5);
            }
        }
        // 用户刚点了「关闭」：本次停留该目录不再弹出，直到鼠标离开该项
        if let Some(df) = &(*sp).dismissed_folder {
            if cur_folder.as_deref() == Some(df.as_str()) {
                hover_worker_sleep_ms(cursor_moved, &last_move_t, 25, 50, 80);
                continue;
            } else {
                (*sp).dismissed_folder = None;
            }
        }
        if let Some(ref f) = cur_folder {
            folder_note_sync(f, &mut cache, &mut cur_note);
        }
        let ghost_mode = cur_note.is_none() && ghost_hint_on();
        let note: &str = match cur_note.as_deref() {
            Some(n) => n,
            None if ghost_mode => "",
            None => {
                if shown.is_some() { shown = None; }
                hover_hide_card(card, sp);
                hover_worker_sleep_ms(cursor_moved, &last_move_t, 20, 40, 60);
                continue;
            }
        };

        // 每 2 秒刷新一次实时统计与过时提醒（统计有 15s 缓存，开销极低；仅备注状态展示）
        if !ghost_mode && last_live.elapsed() >= Duration::from_secs(2) {
            hover_worker_live_refresh(sp, cur_folder.as_deref(), note, &mut last_live, &mut live_stats, &mut live_stale);
        }

        if shown.as_ref() == cur.as_ref() && (*sp).visible {
            // 光标静止且卡片已稳定展示时略降后台轮询频率；鼠标一动立即恢复 20ms 响应
            hover_worker_sleep_ms(cursor_moved, &last_move_t, 20, 30, 50);
            continue;
        }
        if !force_switch_now && enter_t.elapsed().as_millis() < delay as u128 {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        let fpath = cur_folder.as_deref().unwrap_or("");
        // 关键：显示前重新读一次光标。UIA 命中/磁盘取备注可能耗时几十~几百毫秒，
        // 若继续用循环开头的旧坐标，卡片会出现在鼠标已经离开的位置（「时远时近」的根因）
        let mut sp_now = POINT { x: 0, y: 0 };
        GetCursorPos(&mut sp_now);
        let (sx, sy) = (sp_now.x, sp_now.y);
        // 解析路径/读备注可能耗时几十~几百毫秒：落位前不仅重读光标，还确认光标仍停在同一悬停条目上。
        // 若鼠标已经移开（滑到别的条目/空白区/别的窗口），本轮绝不把旧条目的卡弹在新光标位置；
        // 立即让下一轮重新判定悬停项，避免卡片「乱生在远处」。
        let still_on_item = cur.as_ref().is_some_and(|it| rect_contains(&it.rect, sx, sy));
        let still_same_root = explorer_root_at(sx, sy) == Some(root);
        if !still_on_item || !still_same_root {
            shown = None;
            last_q = Instant::now() - Duration::from_secs(1);
            std::thread::sleep(Duration::from_millis(4));
            continue;
        }
        let show_scale = uiscale::scale_for_point(sx, sy, dpi);
        if ghost_mode {
            live_stats.clear();
            live_stale.clear();
            hover_show_ghost(card, sp, fpath, sx, sy, show_scale);
            (*sp).card_sig = format!("ghost|{}", fpath);
        } else {
            hover_show_card(card, sp, fpath, note, &live_stats, &live_stale, sx, sy, show_scale, true);
            (*sp).card_sig = format!("{}|{}|{}|{}", fpath, note, live_stats, live_stale);
        }
        shown = cur.clone();
        last_src_pos = (sx, sy);
        cone_hold_off = false;
        std::thread::sleep(Duration::from_millis(8));
    }
}
