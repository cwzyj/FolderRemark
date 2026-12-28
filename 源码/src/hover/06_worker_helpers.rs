// 悬停卡工作线程的辅助函数：主循环 hover_worker 保留调度与状态机主干，具体子流程放在这里。

pub(super) unsafe fn hover_worker_state_new() -> *mut HoverCardState {
    Box::leak(Box::new(HoverCardState {
        text: String::new(), folder: String::new(), note_raw: String::new(), tags: Vec::new(),
        stats_text: String::new(), stale_text: String::new(), card_sig: String::new(),
        dismissed_folder: None, visible: false, pad_x: 12, pad_y: 10, scale: 1.0,
        font: null_mut(), font_small: null_mut(), dark: false,
        body_top: 0, body_h: 0, tags_top: 0, tags_h: 0, stats_top: 0, stats_h: 0, stale_top: 0, stale_h: 0,
        font_px: 0,
        editing: false, edit_hwnd: null_mut(), edit_brush: null_mut(), pre_edit_h: 0, pre_edit_w: 0,
        edit_started_ms: 0, save_err: false, ghost: false, flash_ok_until: 0,
    }))
}

/// 读取一次光标并判断是否移动；大幅瞬移视为触控/跳转并通知预测锥。
pub(super) unsafe fn hover_worker_cursor_state(prev: &mut (i32, i32), last_move: &mut Instant) -> (i32, i32, bool) {
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let (cx, cy) = (pt.x, pt.y);
    let moved = cx != prev.0 || cy != prev.1;
    if moved {
        *last_move = Instant::now();
        if prev.0 != i32::MIN && ((cx - prev.0).abs() > 110 || (cy - prev.1).abs() > 110) {
            hover_cone::note_touch_activity();
        }
    }
    *prev = (cx, cy);
    (cx, cy, moved)
}

/// 自适应轮询间隔：鼠标移动时保持 active ms，静止后逐步放宽到 quiet/deep，降低空闲 CPU 且不拖慢悬停判定。
pub(super) fn hover_worker_sleep_ms(cursor_moved: bool, last_move: &Instant, active: u64, quiet: u64, deep: u64) {
    let ms = if cursor_moved { active } else if last_move.elapsed() >= Duration::from_millis(700) { deep } else { quiet };
    std::thread::sleep(Duration::from_millis(ms));
}

/// 处理设置页外观预览请求与预览有效期；返回 true 表示本轮应 sleep 后继续循环。
pub(super) unsafe fn hover_worker_preview_tick(card: HWND, sp: *mut HoverCardState, preview_until: &mut Option<Instant>) -> bool {
    let preview_req = HOVER_PREVIEW_REQ.lock().ok().and_then(|mut g| g.take());
    if let Some(pf) = preview_req {
        if dir_is_valid(&pf) {
            let mut pnote = get_folder_note(&pf);
            if pnote.is_empty() {
                pnote = "示例备注：调整外观页的字号、宽度与主题即可实时预览悬停效果 #示例".to_string();
            }
            let pfs = folder_stats_cached(&pf);
            let pstats = format!("{} 文件 · {} 文件夹 · {}{}", pfs.files, pfs.dirs, format_bytes_compact(pfs.bytes), if pfs.truncated { "+" } else { "" });
            let pstale = stale_info_for(&pf).map(|(b, c)| format!("可能过时：写入时 {} 项 → 现在 {} 项", b, c)).unwrap_or_default();
            // 用上次位置或屏幕偏右位置展示，避免盖住主界面
            let sw0 = GetSystemMetrics(SM_CXSCREEN);
            let mut prc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(card, &mut prc);
            let has_prev = prc.right > prc.left && prc.bottom > prc.top;
            let pscale0 = { let d = GetDpiForWindow(card); uiscale::scale_for_point(if has_prev { prc.left } else { sw0 - 620 }, if has_prev { prc.top } else { 120 }, d) };
            // 反向抵消固定公式的偏移：预览卡出现在原位置附近，而不是乱跳
            let pcx = if has_prev { prc.left - (16.0 * pscale0).round() as i32 } else { (sw0 - 620).max(20) };
            let pcy = if has_prev { prc.top - (24.0 * pscale0).round() as i32 } else { 120 };
            (*sp).dismissed_folder = None;
            // 强制按新位置绘制：先把 was_visible 清掉确保跟随 pcx,pcy 落位
            if !(*sp).visible { (*sp).text.clear(); }
            let pscale = { let d = GetDpiForWindow(card); uiscale::scale_for_point(pcx, pcy, d) };
            hover_show_card(card, sp, &pf, &pnote, &pstats, &pstale, pcx, pcy, pscale, false);
            (*sp).card_sig = format!("preview|{}|{}|{}|{}", pf, pnote, pstats, pstale);
            *preview_until = Some(Instant::now() + Duration::from_secs(15));
        }
    }
    if let Some(until) = *preview_until {
        if Instant::now() >= until || !(*sp).visible {
            if (*sp).visible { hover_hide_card(card, sp); }
            *preview_until = None;
        } else {
            std::thread::sleep(Duration::from_millis(30));
            return true;
        }
    }
    false
}

/// 统一清理当前卡片、预测锥与悬停项缓存（暂停、功能关闭、鼠标离开资源管理器时共用）。
#[allow(clippy::too_many_arguments)] // 绘制/布局统一签名，参数均为几何或样式标量
pub(super) unsafe fn hover_worker_clear_card(
    card: HWND, sp: *mut HoverCardState,
    cone: &mut ConeState, cone_layer: &mut ConeLayer, cone_hold_off: &mut bool,
    cur: &mut Option<HoverItem>, shown: &mut Option<HoverItem>, cur_note: &mut Option<String>, cur_folder: &mut Option<String>,
    leave_since: &mut Option<Instant>,
) {
    cone_layer.hide();
    cone.reset();
    *cone_hold_off = false;
    hover_hide_card(card, sp);
    *cur = None;
    *shown = None;
    *cur_note = None;
    *cur_folder = None;
    *leave_since = None;
}

/// 预测锥单步判定：0=卡片内保持（已绘制锥并 sleep，调用方 continue），1=立即切换，2=普通流程。
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn hover_worker_cone_step(
    sp: *mut HoverCardState, cx: i32, cy: i32, crc: &RECT,
    cone: &mut ConeState, cone_layer: &mut ConeLayer, cone_hold_off: &mut bool,
    prev_nav_keys: &mut [bool; 5], last_src_pos: &mut (i32, i32), shown: &Option<HoverItem>,
) -> u8 {
    if !(*sp).visible {
        cone_layer.hide();
        cone.reset();
        *cone_hold_off = false;
    } else {
        // 键盘导航/触控旁路只在卡片可见时需要，隐藏态不空跑 5 次 GetAsyncKeyState
        let key_edge = hover_cone::keyboard_nav_edge(prev_nav_keys);
        let touch_now = hover_cone::touch_recent();
        if key_edge || touch_now {
            *cone_hold_off = true;
            cone.reset();
        }
    }
    if let Some(sh) = shown.as_ref() {
        if rect_contains(&sh.rect, cx, cy) {
            *last_src_pos = (cx, cy);
            *cone_hold_off = false;
        }
    }
    if (*sp).visible && shown.is_some() && !*cone_hold_off {
        let now_ms = mono_ms();
        if !cone.active { *cone = ConeState::new(*last_src_pos, now_ms); }
        let card_rect = (crc.left, crc.top, crc.right, crc.bottom);
        match cone.update((cx, cy), card_rect, now_ms) {
            ConeDecision::KeepAndSuppress => {
                if hover_cone::cone_visual_enabled() {
                    let (b, c) = cone.corners();
                    cone_layer.draw(cone.origin, b, c, (*sp).dark);
                } else {
                    cone_layer.hide();
                }
                std::thread::sleep(Duration::from_millis(12));
                return 0;
            }
            ConeDecision::SwitchNow | ConeDecision::DwellSwitch => {
                *cone_hold_off = true;
                cone_layer.hide();
                return 1;
            }
            ConeDecision::Inactive => {
                cone_layer.hide();
            }
        }
    } else {
        cone_layer.hide();
    }
    2
}

/// 每 2 秒刷新实时统计与过时提醒；签名变化时清空 card_sig 触发重画。
pub(super) unsafe fn hover_worker_live_refresh(
    sp: *mut HoverCardState, folder: Option<&str>, note: &str,
    last_live: &mut Instant, live_stats: &mut String, live_stale: &mut String,
) {
    *last_live = Instant::now();
    let mut next_stats = String::new();
    let mut next_stale = String::new();
    if !mod_is_hidden("hc_stats") {
        if let Some(f) = folder {
            let fs = folder_stats_cached(f);
            next_stats = format!("{} 文件 · {} 文件夹 · {}{}", fs.files, fs.dirs, format_bytes_compact(fs.bytes), if fs.truncated { "+" } else { "" });
        }
    }
    if !mod_is_hidden("hc_stale") {
        if let Some(f) = folder {
            if let Some((b, c)) = stale_info_for(f) {
                next_stale = format!("可能过时：写入时 {} 项 → 现在 {} 项", b, c);
            }
        }
    }
    let next_sig = format!("{}|{}|{}|{}", folder.unwrap_or_default(), note, next_stats, next_stale);
    *live_stats = next_stats;
    *live_stale = next_stale;
    if next_sig != (*sp).card_sig {
        (*sp).card_sig.clear();
    }
}

/// 卡片内嵌编辑分支：外部点击保存、鼠标停留在其他文件夹达到延迟时自动保存并由新卡接管。
/// 返回 true 表示本轮已处理（调用方 continue）；false 表示未处于可继续编辑状态，交回主循环正常流程。
pub fn start_hover_card_worker() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(250));
        unsafe { hover_worker(); }
    });
}
