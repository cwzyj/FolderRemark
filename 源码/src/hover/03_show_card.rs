#[allow(clippy::too_many_arguments)] // 绘制/布局统一签名，参数均为几何或样式标量
pub unsafe fn hover_show_card(card: HWND, sp: *mut HoverCardState, folder: &str, note: &str, stats_text: &str, stale_text: &str, cx: i32, cy: i32, scale: f32, follow_cursor: bool) {
    if (*sp).editing { hover_stop_edit(card, sp); }
    let cfg = card_cfg_cached();
    let dark = card_theme_is_dark(&cfg);
    let st = &mut *sp;
    let prev_visible = st.visible;
    let prev_folder = st.folder.clone();
    st.ghost = false;
    st.flash_ok_until = 0;
    let tags_vis = !mod_is_hidden("hc_tags");
    let stats_vis = !mod_is_hidden("hc_stats");
    let stale_vis = !mod_is_hidden("hc_stale");

    let sc = if scale > 0.2 { scale } else { 1.0 };
    st.scale = sc;
    st.dark = dark;
    st.folder = folder.to_string();
    st.note_raw = note.to_string();
    st.text = if note.chars().count() > 800 { format!("{}…", note.chars().take(800).collect::<String>()) } else { note.to_string() };
    st.tags = if tags_vis { extract_tags(&st.text) } else { Vec::new() };
    st.stats_text = if stats_vis { stats_text.to_string() } else { String::new() };
    st.stale_text = if stale_vis { stale_text.to_string() } else { String::new() };
    st.pad_x = (12.0 * sc).round() as i32;
    st.pad_y = (10.0 * sc).round() as i32;

    let body_sz = (cfg.font_px as f32 * sc).round().max(11.0) as i32;
    let small_sz = ((cfg.font_px as f32 * 0.84).max(11.0) * sc).round() as i32;
    if st.font.is_null() || st.font_px != cfg.font_px {
        crate::theme::destroy_font(st.font);
        st.font = make_font(body_sz, 400, "Microsoft YaHei UI");
        crate::theme::destroy_font(st.font_small);
        st.font_small = make_font(small_sz, 600, "Microsoft YaHei UI");
        st.font_px = cfg.font_px;
    } else if st.font_small.is_null() {
        st.font_small = make_font(small_sz, 600, "Microsoft YaHei UI");
    }

    let (_, _, sw, _) = uiscale::work_area_for_point(cx, cy);
    let max_w = uiscale::popup_max_width(sc, cfg.max_w as f32, sw);
    let min_w = ((238.0 * sc).round() as i32).min(max_w);
    let screen = GetDC(null_mut());
    let mem = CreateCompatibleDC(screen);
    let max_inner = (max_w - st.pad_x * 2).max(80);
    let mut rc = RECT { left: 0, top: 0, right: max_inner, bottom: 0 };
    let old_f = SelectObject(mem, st.font);
    let wt_s = wide(&st.text);
    DrawTextW(mem, wt_s.as_ptr(), -1, &mut rc, DT_CALCRECT | HOVER_BODY_WRAP);
    SelectObject(mem, old_f);
    let tw = (rc.right - rc.left).max(1);
    let mut th = (rc.bottom - rc.top).max(16);
    let lh = ((cfg.font_px as f32) * sc * 1.42).ceil() as i32;
    let max_lines_h = lh * cfg.max_lines as i32;
    if th > max_lines_h { th = max_lines_h; }
    DeleteDC(mem);
    ReleaseDC(null_mut(), screen);

    let mut w = (tw + st.pad_x * 2).clamp(min_w.min(max_w), max_w);
    let cur_btn_h = ((26.0 * sc).round() as i32).max(22);
    st.body_top = st.pad_y;
    st.body_h = th;
    let mut y = st.pad_y + th;
    let vgap = (6.0 * sc).round() as i32;

    if st.tags.is_empty() {
        st.tags_h = 0;
        st.tags_top = y;
    } else {
        st.tags_top = y + vgap;
        st.tags_h = cur_btn_h - (4 * sc as i32).max(0);
        y = st.tags_top + st.tags_h + vgap;
    }
    if st.stats_text.is_empty() {
        st.stats_h = 0;
        st.stats_top = y;
    } else {
        st.stats_top = y + (2.0 * sc).round() as i32;
        st.stats_h = (20.0 * sc).round() as i32;
        y = st.stats_top + st.stats_h;
    }
    if st.stale_text.is_empty() {
        st.stale_h = 0;
        st.stale_top = y;
    } else {
        st.stale_top = y + vgap / 2;
        st.stale_h = (24.0 * sc).round() as i32;
        y = st.stale_top + st.stale_h;
    }
    let mut h = y + st.pad_y;
    h = h.max((44.0 * sc) as i32);

    // 统一按鼠标所在显示器工作区 + 固定定位公式（uiscale::place_popup）落位：
    // 右下方 16/24×scale；右/下放不下先翻到左侧/上方 12×scale，仍放不下再夹紧，绝不越界。
    // 关键：正式落位前最后一刻再读一次真实光标（follow_cursor），
    // 避免取备注/测宽高期间鼠标已经移动，窗口却按旧坐标弹在别处。
    let mut ax = cx;
    let mut ay = cy;
    if follow_cursor {
        let mut cp = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut cp) != 0 && (cp.x != 0 || cp.y != 0) {
            ax = cp.x;
            ay = cp.y;
        }
    }
    let (awl, awt, asw, ash) = uiscale::work_area_for_point(ax, ay);
    let (mut left, mut top) = uiscale::place_popup(ax, ay, w, h, sc, (awl, awt, asw, ash));
    if prev_visible && prev_folder == folder {
        // 仅同一张卡原地刷新（例如预览/保存反馈）时保持原位置；
        // 换文件夹或重新弹出一律按当前光标公式重算，绝不继承旧窗口坐标。
        let mut old_rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(card, &mut old_rc) != 0 && old_rc.right > old_rc.left && old_rc.bottom > old_rc.top {
            let (owl, owt, osw, osh) = uiscale::work_area_for_point(old_rc.left + w / 2, old_rc.top + h / 2);
            let margin = (8.0 * sc).round() as i32;
            let max_l = (owl + osw - margin - w).max(owl + margin);
            let max_t = (owt + osh - margin - h).max(owt + margin);
            left = old_rc.left.clamp(owl + margin, max_l);
            top = old_rc.top.clamp(owt + margin, max_t);
        }
    }

    st.visible = true;
    // SWP_NOACTIVATE 避免抢焦点；SWP_SHOWWINDOW 原子完成「定位 + 显示」
    SetWindowPos(card, (-1isize) as HWND, left, top, w, h, 0x0010 | 0x0040);
    // 40 玻璃质感：分层层级窗口整体微透明（默认 94%，由外观页可调），不改变文字清晰度与点击命中
    let _ = SetLayeredWindowAttributes(card, 0, card_layer_alpha(cfg.opacity), 2);
    if !prev_visible { ShowWindow(card, 4); }
    InvalidateRect(card, null(), 0);
    // 同步把首帧内容画完再返回：快速滑过时不会露出「只有框没有字」的空白窗体
    UpdateWindow(card);
    let _ = &mut w;
}

/// 07 无备注文件夹悬停轻提示：复用同一张卡片窗口，只显示极简「＋ 备注」小胶囊；点击直接进入空备注编辑
pub unsafe fn hover_show_ghost(card: HWND, sp: *mut HoverCardState, folder: &str, cx: i32, cy: i32, scale: f32) {
    if (*sp).editing { hover_stop_edit(card, sp); }
    let cfg = card_cfg_cached();
    let dark = card_theme_is_dark(&cfg);
    let st = &mut *sp;
    let prev_visible = st.visible;
    let prev_folder = st.folder.clone();
    let sc = if scale > 0.2 { scale } else { 1.0 };
    st.scale = sc;
    st.dark = dark;
    st.folder = folder.to_string();
    st.note_raw.clear();
    st.text = "＋ 备注".to_string();
    st.tags.clear();
    st.stats_text.clear();
    st.stale_text.clear();
    st.ghost = true;
    st.flash_ok_until = 0;
    st.pad_x = (14.0 * sc).round() as i32;
    st.pad_y = (8.0 * sc).round() as i32;
    let body_sz = (cfg.font_px as f32 * sc).round().max(11.0) as i32;
    let small_sz = ((cfg.font_px as f32 * 0.84).max(11.0) * sc).round() as i32;
    if st.font.is_null() || st.font_px != cfg.font_px {
        crate::theme::destroy_font(st.font);
        st.font = make_font(body_sz, 400, "Microsoft YaHei UI");
        crate::theme::destroy_font(st.font_small);
        st.font_small = make_font(small_sz, 600, "Microsoft YaHei UI");
        st.font_px = cfg.font_px;
    } else if st.font_small.is_null() {
        st.font_small = make_font(small_sz, 600, "Microsoft YaHei UI");
    }
    let lh = ((cfg.font_px as f32 * sc * 1.32).ceil() as i32).max(16);
    st.body_top = st.pad_y;
    st.body_h = lh;
    st.tags_top = st.pad_y + lh; st.tags_h = 0;
    st.stats_top = st.tags_top; st.stats_h = 0;
    st.stale_top = st.stats_top; st.stale_h = 0;
    let w = (152.0 * sc).round().max(110.0) as i32;
    let h = (st.pad_y * 2 + lh).max((34.0 * sc).round() as i32);
    let (awl, awt, asw, ash) = uiscale::work_area_for_point(cx, cy);
    let (mut left, mut top) = uiscale::place_popup(cx, cy, w, h, sc, (awl, awt, asw, ash));
    if prev_visible && prev_folder == folder {
        let mut old_rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(card, &mut old_rc) != 0 && old_rc.right > old_rc.left && old_rc.bottom > old_rc.top {
            let (owl, owt, osw, osh) = uiscale::work_area_for_point(old_rc.left + w / 2, old_rc.top + h / 2);
            let margin = (8.0 * sc).round() as i32;
            let max_l = (owl + osw - margin - w).max(owl + margin);
            let max_t = (owt + osh - margin - h).max(owt + margin);
            left = old_rc.left.clamp(owl + margin, max_l);
            top = old_rc.top.clamp(owt + margin, max_t);
        }
    }
    st.visible = true;
    SetWindowPos(card, (-1isize) as HWND, left, top, w, h, 0x0010 | 0x0040);
    let _ = SetLayeredWindowAttributes(card, 0, card_layer_alpha(cfg.opacity), 2);
    if !prev_visible { ShowWindow(card, 4); }
    InvalidateRect(card, null(), 0);
    UpdateWindow(card);
}

