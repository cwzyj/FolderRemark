// 悬停卡内嵌编辑分支的上下文与处理逻辑（与 06_worker_helpers.rs 一起由 hover.rs include）。
/// 编辑模式下待确认的悬停候选（记录对象、窗口与矩形，避免用七元组传状态）。
pub(super) struct EditCandidate {
    pub kind: HoverKind,
    pub hwnd: usize,
    pub names: Vec<String>,
    pub rect: RECT,
}

impl EditCandidate {
    pub(super) fn from_item(it: &HoverItem) -> Self {
        Self { kind: it.kind.clone(), hwnd: it.hwnd, names: it.names.clone(), rect: it.rect }
    }

    pub(super) fn matches(&self, it: &HoverItem) -> bool {
        self.kind == it.kind
            && self.hwnd == it.hwnd
            && self.names.as_slice() == it.names.as_slice()
            && self.rect.left == it.rect.left
            && self.rect.top == it.rect.top
            && self.rect.right == it.rect.right
            && self.rect.bottom == it.rect.bottom
    }
}

pub(super) struct EditVars<'a> {
    pub sp: *mut HoverCardState,
    pub card: HWND,
    pub cx: i32,
    pub cy: i32,
    pub delay: u32,
    pub cone: &'a mut ConeState,
    pub cone_layer: &'a mut ConeLayer,
    pub cone_hold_off: &'a mut bool,
    pub leave_since: &'a mut Option<Instant>,
    pub cache: &'a mut HoverCache,
    pub uia: *mut c_void,
    pub walker: *mut c_void,
    pub edit_prev_lb: &'a mut bool,
    pub edit_cand: &'a mut Option<EditCandidate>,
    pub edit_cand_t: &'a mut Instant,
    pub edit_cand_checked: &'a mut bool,
    pub last_pos: &'a mut (i32, i32),
    pub last_q: &'a mut Instant,
    pub last_resolve: &'a mut Instant,
    pub last_live: &'a mut Instant,
    pub live_stats: &'a mut String,
    pub live_stale: &'a mut String,
    pub cur: &'a mut Option<HoverItem>,
    pub cur_folder: &'a mut Option<String>,
    pub cur_note: &'a mut Option<String>,
    pub enter_t: &'a mut Instant,
    pub shown: &'a mut Option<HoverItem>,
    pub last_src_pos: &'a mut (i32, i32),
}

pub(super) unsafe fn hover_worker_edit_branch(v: &mut EditVars) -> bool {
    let sp = v.sp;
    if !(*sp).visible {
        hover_stop_edit(v.card, sp);
        *v.edit_prev_lb = edit_focus_ffi::GetAsyncKeyState(0x01) as u16 & 0x8000 != 0;
        *v.edit_cand = None;
        *v.edit_cand_checked = false;
        return false;
    }
    v.cone_layer.hide();
    v.cone.reset();
    *v.leave_since = None;
    let lb_now = edit_focus_ffi::GetAsyncKeyState(0x01) as u16 & 0x8000 != 0;
    if lb_now && !*v.edit_prev_lb && mono_ms().saturating_sub((*sp).edit_started_ms) >= 220 {
        let mut crc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(v.card, &mut crc);
        if !rect_contains(&crc, v.cx, v.cy) {
            // 外部点击：统一走 WM_HOVER_SAVE_EDIT（保存写盘 -> 停止编辑 -> 关闭卡片）
            PostMessageW(v.card, WM_HOVER_SAVE_EDIT, 0, 0);
            hover_pump();
            *v.edit_prev_lb = lb_now;
            *v.edit_cand = None;
            *v.edit_cand_checked = false;
            std::thread::sleep(Duration::from_millis(20));
            return true;
        }
    }
    *v.edit_prev_lb = lb_now;
    let mut crc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetWindowRect(v.card, &mut crc);
    if rect_contains(&crc, v.cx, v.cy) {
        *v.edit_cand = None;
        *v.edit_cand_checked = false;
        std::thread::sleep(Duration::from_millis(20));
        return true;
    }
    let moved = v.cx != v.last_pos.0 || v.cy != v.last_pos.1;
    if (moved || v.last_q.elapsed() >= Duration::from_millis(60)) && !v.walker.is_null() {
        *v.last_pos = (v.cx, v.cy);
        *v.last_q = Instant::now();
        let mut switched = false;
        if let Some(root) = explorer_root_at(v.cx, v.cy) {
            if let Some(it) = hover_item_at(v.uia, v.walker, root, v.cx, v.cy) {
                let same = v.edit_cand.as_ref().is_some_and(|c| c.matches(&it));
                if !same {
                    *v.edit_cand = Some(EditCandidate::from_item(&it));
                    *v.edit_cand_t = Instant::now();
                    *v.edit_cand_checked = false;
                } else if !*v.edit_cand_checked && v.edit_cand_t.elapsed().as_millis() >= v.delay as u128 {
                    *v.edit_cand_checked = true;
                    let folder = match it.kind {
                        HoverKind::Side => resolve_tree(&it.names, v.cache),
                        HoverKind::List => resolve_list(it.names.first().map(|s| s.as_str()).unwrap_or(""), it.hwnd, v.cache),
                    };
                    if let Some(f) = folder {
                        let cur_folder_edit = (*sp).folder.clone();
                        if f != cur_folder_edit {
                            if let Some(n) = folder_note_cached(&f, v.cache) {
                                let raw = if (*sp).edit_hwnd.is_null() { (*sp).note_raw.clone() } else { hover_read_edit_text((*sp).edit_hwnd) };
                                match note_apply(&cur_folder_edit, &raw, SRC_MANUAL, next_undo_batch()) {
                                    Ok(_) => {
                                        // 当前编辑先落盘，再让新目标直接接管卡片（旧卡立即隐藏，下一步即显示新卡）
                                        hover_stop_edit(v.card, sp);
                                        hover_hide_card(v.card, sp);
                                        *v.last_resolve = Instant::now();
                                        *v.last_live = Instant::now() - Duration::from_secs(5);
                                        v.live_stats.clear();
                                        v.live_stale.clear();
                                        (*sp).card_sig.clear();
                                        *v.cur = Some(it);
                                        *v.cur_folder = Some(f);
                                        *v.cur_note = Some(n);
                                        *v.enter_t = Instant::now() - Duration::from_millis(v.delay as u64 + 40);
                                        *v.shown = None;
                                        v.cone.reset();
                                        *v.cone_hold_off = false;
                                        (*sp).dismissed_folder = None;
                                        *v.edit_cand = None;
                                        *v.edit_cand_checked = false;
                                        *v.last_src_pos = (v.cx, v.cy);
                                        switched = true;
                                    }
                                    Err(_) => {
                                        (*sp).save_err = true;
                                        InvalidateRect(v.card, null(), 1);
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                *v.edit_cand = None;
                *v.edit_cand_checked = false;
            }
        } else {
            *v.edit_cand = None;
            *v.edit_cand_checked = false;
        }
        if switched {
            std::thread::sleep(Duration::from_millis(6));
            return true;
        }
    }
    std::thread::sleep(Duration::from_millis(20));
    true
}

