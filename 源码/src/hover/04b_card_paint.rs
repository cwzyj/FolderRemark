pub extern "system" fn hover_card_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        match msg {
            0x000F => {
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                if !sp.is_null() {
                    let st = &*sp;
                    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    GetClientRect(hwnd, &mut rc);
                    let w = rc.right - rc.left;
                    let h = rc.bottom - rc.top;
                    if w > 0 && h > 0 {
                        let mem = HOVER_BACKBUF.with(|bb| {
                            let mut c = bb.borrow_mut();
                            if c.0.is_null() { c.0 = CreateCompatibleDC(hdc); }
                            if !c.0.is_null() && (c.1.is_null() || c.2 != w || c.3 != h) {
                                let nb = CreateCompatibleBitmap(hdc, w, h);
                                if !nb.is_null() {
                                    SelectObject(c.0, nb);
                                    if !c.1.is_null() { DeleteObject(c.1); }
                                    c.1 = nb; c.2 = w; c.3 = h;
                                }
                            }
                            if c.1.is_null() { null_mut() } else { c.0 }
                        });
                        if !mem.is_null() {
                        let sc = st.scale;
                        let c = note_card_colors_for(st.dark);
                        let cfg = card_cfg_cached();
                        let accent = if st.dark { 0x60A5FA } else { 0x2563EB };
                        let flashing = st.flash_ok_until > mono_ms();
                        with_gp(mem, || {
                            // 每次全量铺满底色，保证复用离屏位图时圆角外无残留黑块
                            round_box(mem, &rc, 0, c.bg, None);
                            if st.ghost {
                                // 07 无备注轻提示：淡强调底色的小胶囊，只显示「＋ 备注」
                                let gbg = blend_rgb(c.bg, accent, if st.dark { 0.16 } else { 0.10 });
                                let gb = card_border_effective(gbg, c.border, accent, cfg.border.max(25));
                                round_box(mem, &rc, (12.0 * sc).round() as i32, gbg, Some(gb));
                                let hl = card_highlight_effective(gbg, st.dark);
                                let hr = RECT { left: rc.left + (12.0 * sc) as i32, top: rc.top + 1, right: rc.right - (12.0 * sc) as i32, bottom: rc.top + 2 };
                                round_box(mem, &hr, 1, hl, None);
                                if !st.editing {
                                    let mut gr = RECT { left: st.pad_x, top: st.body_top, right: rc.right - st.pad_x, bottom: st.body_top + st.body_h };
                                    text_in(mem, &st.text, &mut gr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font, accent);
                                }
                            } else {
                                // 40 玻璃质感：按外观设置混合柔边 + 顶部内侧 1px 细高光；普通态与编辑态外框完全一致
                                let eff_border = card_border_effective(c.bg, c.border, accent, cfg.border);
                                let card_border = if st.save_err { 0xE59A9A } else if flashing { if st.dark { 0x36B083 } else { 0x2B8A67 } } else { eff_border };
                                round_box(mem, &rc, (9.0 * sc).round() as i32, c.bg, Some(card_border));
                                let hl = card_highlight_effective(c.bg, st.dark);
                                let hr = RECT { left: rc.left + (11.0 * sc) as i32, top: rc.top + 1, right: rc.right - (11.0 * sc) as i32, bottom: rc.top + 2 };
                                round_box(mem, &hr, 1, hl, None);
                                // 普通态正文在 with_gp 之后用 GDI 绘制（与内嵌 EDIT 同字体/同换行/同栅格化），此处只画外框与装饰

                                if st.tags_h > 0 {
                                    let mut tx = st.pad_x;
                                    let max_right = rc.right - st.pad_x;
                                    let pill_h = (st.tags_h).max(18);
                                    for tag in st.tags.iter().take(6) {
                                        let label = format!("#{}", tag);
                                        let tw = hover_measure_line(mem, &label, st.font_small, 2000) + ((16.0 * sc).round() as i32);
                                        if tx + tw > max_right { break; }
                                        let pr = RECT { left: tx, top: st.tags_top, right: tx + tw, bottom: st.tags_top + pill_h };
                                        let (tbg, tfg) = tag_color_for(tag, st.dark);
                                        round_box(mem, &pr, pill_h / 2, tbg, None);
                                        let mut rtxt = pr;
                                        text_in(mem, &label, &mut rtxt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_small, tfg);
                                        tx += tw + ((6.0 * sc).round() as i32);
                                    }
                                }

                                if st.stats_h > 0 {
                                    let mut sr = RECT { left: st.pad_x, top: st.stats_top, right: rc.right - st.pad_x, bottom: st.stats_top + st.stats_h };
                                    text_in(mem, &st.stats_text, &mut sr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, c.muted);
                                }

                                if st.stale_h > 0 {
                                    let sr = RECT { left: st.pad_x, top: st.stale_top, right: rc.right - st.pad_x, bottom: st.stale_top + st.stale_h };
                                    let (bg, fg) = if st.dark { (0x3B2E18, 0xF7C35F) } else { (0xFFF3D6, 0x8A5300) };
                                    round_box(mem, &sr, (6.0 * sc).round() as i32, bg, None);
                                    let mut rtxt = sr;
                                    rtxt.left += (8.0 * sc).round() as i32;
                                    text_in(mem, &st.stale_text, &mut rtxt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, fg);
                                }

                                // 12 保存成功弱反馈：右上角小对勾（约 420ms 后自动消失）
                                if flashing && !st.editing {
                                    let cr = RECT { right: rc.right - (7.0 * sc) as i32, left: rc.right - (29.0 * sc) as i32, top: rc.top + (5.0 * sc) as i32, bottom: rc.top + (25.0 * sc) as i32 };
                                    let (bg, fg) = if st.dark { (0x1D362B, 0x6EE7B7) } else { (0xEAF6EF, 0x24795B) };
                                    round_box(mem, &cr, (8.0 * sc) as i32, bg, None);
                                    let mut trc = cr;
                                    text_in(mem, "✓", &mut trc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_small, fg);
                                }
                            }
                        });
                        // 普通态正文：与内嵌 EDIT 使用同一格式矩形、同一 GDI 字体与 DT_EDITCONTROL 断行；
                        // 点击后由 EDIT 接管同一区域，字形/换行/行距完全一致（编辑态只多一个光标）
                        if !st.ghost && !st.editing {
                            let mut br = RECT { left: st.pad_x, top: st.body_top, right: rc.right - st.pad_x, bottom: st.body_top + st.body_h };
                            hover_draw_body_text(mem, &st.text, &mut br, st.font, c.text);
                        }
                        BitBlt(hdc, 0, 0, w, h, mem, 0, 0, 0x00CC0020);
                        }
                    }
                }
                EndPaint(hwnd, &ps);
                0
            }
            0x0084 => 1, // WM_NCHITTEST -> HTCLIENT（可交互点击）
            0x0021 => { // WM_MOUSEACTIVATE：编辑态激活以便键盘输入，普通态不抢焦点
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if !sp.is_null() && (*sp).editing { 1 } else { 3 }
            }
            0x0014 => 1, // WM_ERASEBKGND
            0x0133 => { // WM_CTLCOLOREDIT：内嵌输入框背景/文字配色贴合卡片主题
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if !sp.is_null() && (*sp).editing {
                    let c = note_card_colors_for((*sp).dark);
                    let bg = hover_effective_bg((*sp).dark, (*sp).ghost);
                    SetTextColor(wp as HDC, c.text);
                    SetBkColor(wp as HDC, bg);
                    if !(*sp).edit_brush.is_null() {
                        return (*sp).edit_brush as isize;
                    }
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            0x0240 => { // WM_TOUCH：触控输入直接走原有路径，并抑制一段时间预测锥
                hover_cone::note_touch_activity();
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            0x0200 => { // WM_MOUSEMOVE：整张卡片可点击进入编辑
                if hover_cone::msg_is_touch_mouse() { hover_cone::note_touch_activity(); }
                static HAND_CUR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
                let hc = *HAND_CUR.get_or_init(|| LoadCursorW(null_mut(), IDC_HAND as *const u16) as usize);
                SetCursor(hc as _);
                0
            }
            0x0202 => { // WM_LBUTTONUP：单击卡片原地进入编辑并从点击处落光标；编辑中点击卡片仅聚焦输入框
                if hover_cone::msg_is_touch_mouse() { hover_cone::note_touch_activity(); }
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if !sp.is_null() {
                    let st = &mut *sp;
                    let x = (lp & 0xFFFF) as i16 as i32;
                    let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                    if st.editing {
                        if !st.edit_hwnd.is_null() { SetFocus(st.edit_hwnd); }
                    } else {
                        hover_start_edit(hwnd, sp, x, y);
                    }
                }
                0
            }
            0x0205 => { // WM_RBUTTONUP：悬停卡右键小菜单（编辑 / 复制备注 / 复制路径 / 打开文件夹 / 删除备注）
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if !sp.is_null() {
                    let folder = &(*sp).folder;
                    let has_folder = !folder.is_empty();
                    if (*sp).editing {
                        if !(*sp).edit_hwnd.is_null() { let _ = show_edit_context_menu((*sp).edit_hwnd); }
                    } else if has_folder {
                        hover_card_context_menu(hwnd, sp);
                    }
                }
                0
            }
            0x007B => { // WM_CONTEXTMENU：编辑态转交输入框右键菜单
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if !sp.is_null() && (*sp).editing && !(*sp).edit_hwnd.is_null()
                    && show_edit_context_menu((*sp).edit_hwnd) { return 0; }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            0x0113 => { // WM_TIMER：保存成功弱反馈到时后收起卡片；复制反馈只清除对勾
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if wp == 1 {
                    KillTimer(hwnd, 1);
                    if !sp.is_null() && !(*sp).editing && (*sp).flash_ok_until != 0 && mono_ms() >= (*sp).flash_ok_until {
                        (*sp).flash_ok_until = 0;
                        hover_hide_card(hwnd, sp);
                    }
                    return 0;
                }
                if wp == 2 {
                    KillTimer(hwnd, 2);
                    if !sp.is_null() && (*sp).flash_ok_until != 0 && mono_ms() >= (*sp).flash_ok_until {
                        (*sp).flash_ok_until = 0;
                        InvalidateRect(hwnd, null(), 0);
                    }
                    return 0;
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_HOVER_SAVE_EDIT => {
                // Enter 或点击编辑框外：直接保存写盘；成功先给约 420ms 弱反馈（绿色边框 + ✓）再收起
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if !sp.is_null() && (*sp).editing && !(*sp).edit_hwnd.is_null() {
                    let raw = hover_read_edit_text((*sp).edit_hwnd);
                    let f = (*sp).folder.clone();
                    match note_apply(&f, &raw, SRC_MANUAL, next_undo_batch()) {
                        Ok(_) => {
                            hover_stop_edit(hwnd, sp);
                            (*sp).ghost = false;
                            (*sp).note_raw = raw.clone();
                            let disp = raw.trim().chars().collect::<Vec<_>>();
                            (*sp).text = if disp.len() > 800 { format!("{}…", disp.iter().take(800).collect::<String>()) } else { raw.trim().to_string() };
                            (*sp).tags = extract_tags(&(*sp).text);
                            (*sp).dismissed_folder = Some(f); // 防止鼠标还停在原目录上时卡片立刻又弹出
                            (*sp).flash_ok_until = mono_ms() + 420;
                            SetTimer(hwnd, 1, 420, null());
                            InvalidateRect(hwnd, null(), 1);
                        }
                        Err(e) => {
                            // 写入失败时不丢用户输入：保留输入框，浅红边框 + 明确错误提示
                            (*sp).save_err = true;
                            InvalidateRect(hwnd, null(), 1);
                            let msgw = wide(&format!("保存备注失败：{}\n\n你输入的内容还保留在输入框里，可稍后重试（Esc 取消）。", e));
                            let titlew = wide("保存失败");
                            MessageBoxW(hwnd, msgw.as_ptr(), titlew.as_ptr(), 0x10);
                        }
                    }
                }
                0
            }
            WM_HOVER_CANCEL_EDIT => {
                // Esc 取消本次编辑并关闭（不写盘）
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if !sp.is_null() {
                    let f = (*sp).folder.clone();
                    hover_stop_edit(hwnd, sp);
                    (*sp).dismissed_folder = Some(f);
                    hover_hide_card(hwnd, sp);
                }
                0
            }
            0x0010 => {
                let sp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HoverCardState;
                if !sp.is_null() && !(*sp).edit_brush.is_null() {
                    DeleteObject((*sp).edit_brush);
                    (*sp).edit_brush = null_mut();
                }
                DestroyWindow(hwnd);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
