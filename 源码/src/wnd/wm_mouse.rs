use core::ptr::null;
use crate::stepper;
use crate::consts::{BTN_HOVER_MINUS, BTN_HOVER_PLUS, BTN_HOVER_TRACK, EM_SETSEL, WM_SETTEXT};
use crate::events::on_button;
use crate::state::State;
use crate::stepper::StepperKind;
use crate::ui_types::{BtnKind, Mode, Page};
use crate::win32::{DefWindowProcW, GetWindowTextLengthW, HWND, InvalidateRect, RECT, ReleaseCapture, SendMessageW, SetCapture, SetCursor, SetFocus, TRACKMOUSEEVENT, TrackMouseEvent, wide};
use crate::wnd::on_cursor_enter;

fn is_import_btn(id: u32) -> bool {
    matches!(id, crate::consts::BTN_IMPORT_CONFIRM | crate::consts::BTN_IMPORT_CANCEL | crate::consts::BTN_IMPORT_UP | crate::consts::BTN_IMPORT_DOWN)
}

/// 窗口消息 `WM_MOUSEMOVE` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_mousemove(hwnd: HWND, lp: isize, st: &mut State) -> isize {
            on_cursor_enter(st);
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            st.mouse_x = x;
            st.mouse_y = y;
            if st.mode == Mode::Config && st.ov_import_preview.is_some() {
                let h = st.hit(x, y).filter(|&i| st.buttons.get(i).map(|b| is_import_btn(b.id)).unwrap_or(false));
                if h != st.hover {
                    st.hover = h;
                    unsafe { InvalidateRect(hwnd, null(), 0); }
                }
                return 0;
            }
            if st.mode == Mode::Config && st.settings_search_open {
                let h = st.hit(x, y).filter(|&i| {
                    st.buttons.get(i).map(|b| b.kind == BtnKind::Custom && (crate::consts::BTN_SEARCH_RES_BASE..crate::consts::BTN_SEARCH_RES_BASE + 7).contains(&b.id)).unwrap_or(false)
                });
                if h != st.hover {
                    st.hover = h;
                    unsafe { InvalidateRect(hwnd, null(), 0); }
                }
                return 0;
            }
            if let Some(kind) = st.stepper_drag {
                // 拖动量程滑轨（已 SetCapture）：指针可移出窗口，按客户区 x 持续粗调并把悬停固定在滑轨上
                stepper::drag_to(st, kind, x);
                if let Some(i) = st.buttons.iter().position(|b| b.id == kind.ids().track && b.kind == BtnKind::Slider) {
                    if st.hover != Some(i) {
                        st.hover = Some(i);
                        unsafe { InvalidateRect(hwnd, null(), 0); }
                    }
                }
                if !st.tracking {
                    let mut tme = TRACKMOUSEEVENT { cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, flags: 0x2 /*TME_LEAVE*/, hwnd, hover_time: 0 };
                    unsafe { TrackMouseEvent(&mut tme); }
                    st.tracking = true;
                }
                return 0;
            }
            let h = st.hit(x, y);
            if h != st.hover {
                let old_h = st.hover;
                st.hover = h;
                if st.mode == Mode::Config && st.page == Page::Overview {
                    st.ensure_timer();
                }
                let info_hover = [old_h, h].iter().flatten().any(|&i| st.buttons.get(i).map(|b| b.kind == BtnKind::Info).unwrap_or(false));
                unsafe {
                    if info_hover {
                        // 信息气泡超出 ⓘ 按钮矩形，切换时整窗重绘避免残影
                        InvalidateRect(hwnd, null(), 0);
                    } else {
                        let mut ok = true;
                        for i in [old_h, h].into_iter().flatten() {
                            if let Some(b) = st.buttons.get(i) {
                                let rc = RECT { left: b.x - 3, top: b.y - 3, right: b.x + b.w + 3, bottom: b.y + b.h + 3 };
                                InvalidateRect(hwnd, &rc, 0);
                            } else {
                                ok = false;
                            }
                        }
                        if !ok { InvalidateRect(hwnd, null(), 0); }
                    }
                }
            }
            if !st.tracking {
                let mut tme = TRACKMOUSEEVENT { cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, flags: 0x2 /*TME_LEAVE*/, hwnd, hover_time: 0 };
                unsafe { TrackMouseEvent(&mut tme); }
                st.tracking = true;
            }
            0
}

/// 窗口消息 `WM_NCMOUSEMOVE` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_ncmousemove(hwnd: HWND, st: &mut State) -> isize {
            // 标题栏/边框属于非客户区：命中自定义 HTCAPTION 时系统只发 WM_NCMOUSE*，必须同样跟踪离开
            on_cursor_enter(st);
            if !st.tracking {
                let mut tme = TRACKMOUSEEVENT { cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, flags: 0x2 | 0x10 /*TME_LEAVE|TME_NONCLIENT*/, hwnd, hover_time: 0 };
                unsafe { TrackMouseEvent(&mut tme); }
                st.tracking = true;
            }
            0
}

/// 窗口消息 `WM_MOUSEWHEEL` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_mousewheel(hwnd: HWND, wp: usize, st: &mut State) -> isize {
            on_cursor_enter(st);
            let delta = ((wp >> 16) & 0xFFFF) as i16 as i32;
            if st.mode == Mode::Config && st.ov_import_preview.is_some() {
                crate::redesign::import_ui::scroll_by(st, if delta > 0 { -2 } else { 2 });
                return 0;
            }
            if st.mode == Mode::Config && st.settings_search_open { return 0; }
            if st.mode == Mode::Config && crate::redesign::on_wheel(st, delta) { return 0; }
            if st.mode == Mode::Config && st.page == Page::Startup && st.plugin_max_scroll > 0 {
                let step = st.px(68.0);
                st.plugin_scroll = (st.plugin_scroll - delta.signum() * step).clamp(0, st.plugin_max_scroll);
                st.layout();
                unsafe { InvalidateRect(hwnd, null(), 0); }
            } else if st.mode == Mode::Config && st.page == Page::Overview {
                st.ov_scroll = if delta > 0 { st.ov_scroll.saturating_sub(2) } else { st.ov_scroll + 2 };
                st.layout();
                unsafe { InvalidateRect(hwnd, null(), 0); }
            } else if st.mode == Mode::Config && st.page == Page::Appearance {
                st.ap_scroll = if delta > 0 { st.ap_scroll.saturating_sub(1) } else { st.ap_scroll + 1 };
                st.layout();
                unsafe { InvalidateRect(hwnd, null(), 0); }
            }
            0
}

/// 窗口消息 `WM_LBUTTONDOWN` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_lbuttondown(hwnd: HWND, lp: isize, st: &mut State) -> isize {
            on_cursor_enter(st);
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            if st.mode == Mode::Config && st.ov_import_preview.is_some() {
                let inside = crate::redesign::import_ui::geom(st).map(|g| x >= g.modal.left && x <= g.modal.right && y >= g.modal.top && y <= g.modal.bottom).unwrap_or(false);
                st.pressed = if inside { st.hit(x, y).filter(|&i| st.buttons.get(i).map(|b| is_import_btn(b.id)).unwrap_or(false)) } else { None };
                return 0;
            }
            if st.mode == Mode::Config && st.settings_search_open {
                let q = crate::redesign::search_ui::query(st);
                let list = crate::redesign::search_ui::results(st);
                let g = crate::redesign::search_ui::geom_for(st, &q, list.len());
                if x >= g.palette.left && x <= g.palette.right && y >= g.palette.top && y <= g.palette.bottom {
                    if y >= g.rows_top && !q.trim().is_empty() {
                        st.pressed = st.hit(x, y);
                    } else {
                        st.pressed = None;
                        unsafe { SetFocus(st.settings_search); }
                    }
                } else {
                    crate::redesign::search_ui::close(st, false);
                }
                return 0;
            }
            // 总览搜索框整张卡片都是点击热区：点到图标/内边距也聚焦 EDIT，避免只有细条控件本身可点
            if st.mode == Mode::Config && st.page == Page::Overview && !st.ov_search.is_null() {
                let m = crate::redesign::ov_metrics(st);
                if x >= m.cx && x <= m.cx + m.cw && y >= m.search_y && y <= m.search_y + m.search_h {
                    unsafe {
                        // 右侧圆形 × 清空热区：有搜索词时替代 Ctrl K 键帽
                        if crate::redesign::pages::overview::search_has_query(st) {
                            let ccx = m.cx + m.cw - st.px(19.0);
                            let ccy = m.search_y + m.search_h / 2;
                            let hr = st.px(12.0).max(10);
                            if (x - ccx).abs() <= hr && (y - ccy).abs() <= hr {
                                let e = wide("");
                                SendMessageW(st.ov_search, WM_SETTEXT, 0, e.as_ptr() as isize);
                                let n = GetWindowTextLengthW(st.ov_search);
                                SendMessageW(st.ov_search, EM_SETSEL, n as usize, n as isize);
                            }
                        }
                        SetFocus(st.ov_search);
                        let n = GetWindowTextLengthW(st.ov_search);
                        SendMessageW(st.ov_search, EM_SETSEL, n as usize, n as isize);
                    }
                    return 0;
                }
            }
            let hit = st.hit(x, y);
            // 点中步进器下方量程滑轨：立即按 x 跳值并进入拖动（SetCapture），不走普通点击
            if let Some(i) = hit {
                let (is_slider, bid) = (st.buttons[i].kind == BtnKind::Slider, st.buttons[i].id);
                if is_slider {
                    if let Some(kind) = StepperKind::from_track_id(bid) {
                        if stepper::drag_begin(st, kind, x) {
                            unsafe { SetCapture(hwnd); }
                        }
                        if let Some(ti) = st.buttons.iter().position(|b| b.id == bid && b.kind == BtnKind::Slider) {
                            st.hover = Some(ti);
                        }
                        st.pressed = None;
                        unsafe { InvalidateRect(hwnd, null(), 0); }
                        return 0;
                    }
                }
            }
            if hit.is_none() && st.recording.is_some() {
                st.recording = None;
                st.rec_state = 0;
                st.rec_preview = None;
                st.rec_msg.clear();
                st.rec_flash_until = 0;
                st.status = "已取消录制".to_string();
                st.status_ok = true;
            }
            st.pressed = hit;
            unsafe { InvalidateRect(hwnd, null(), 0); }
            0
}

/// 窗口消息 `WM_LBUTTONUP` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_lbuttonup(hwnd: HWND, lp: isize, st: &mut State) -> isize {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            if st.mode == Mode::Config && st.ov_import_preview.is_some() {
                let up = st.hit(x, y);
                let pressed = st.pressed.take();
                if let (Some(pi), Some(ui)) = (pressed, up) {
                    if pi < st.buttons.len() && ui < st.buttons.len() && st.buttons[pi].id == st.buttons[ui].id {
                        let id = st.buttons[ui].id;
                        if is_import_btn(id) { on_button(st, id); }
                    }
                }
                return 0;
            }
            if st.mode == Mode::Config && st.settings_search_open {
                let up = st.hit(x, y);
                let pressed = st.pressed.take();
                if let (Some(pi), Some(ui)) = (pressed, up) {
                    let same = pi < st.buttons.len() && ui < st.buttons.len() && st.buttons[pi].id == st.buttons[ui].id;
                    if same && crate::redesign::search_ui::click_result(st, st.buttons[ui].id) { return 0; }
                }
                let q = crate::redesign::search_ui::query(st);
                let list = crate::redesign::search_ui::results(st);
                let g = crate::redesign::search_ui::geom_for(st, &q, list.len());
                if !(x >= g.palette.left && x <= g.palette.right && y >= g.palette.top && y <= g.palette.bottom) {
                    crate::redesign::search_ui::close(st, false);
                }
                return 0;
            }
            if let Some(kind) = st.stepper_drag.take() {
                // 结束滑轨拖动：按最终位置落值、释放鼠标捕获并重绘（不走普通点击回调）
                stepper::drag_to(st, kind, x);
                unsafe {
                    ReleaseCapture();
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            let up = st.hit(x, y);
            let pressed = st.pressed.take();
            let matched = match (pressed, up) {
                (Some(pi), Some(ui)) if pi < st.buttons.len() && ui < st.buttons.len() => {
                    if pi == ui || st.buttons[pi].id == st.buttons[ui].id { Some(ui) } else { None }
                }
                _ => None,
            };
            if let Some(i) = matched {
                st.click_x = x;
                st.click_y = y;
                let id = st.buttons[i].id;
                on_button(st, id);
            } else {
                unsafe { InvalidateRect(hwnd, null(), 0); }
            }
            0
}

/// 窗口消息 `WM_SETCURSOR` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_setcursor(hwnd: HWND, msg: u32, wp: usize, lp: isize, st: &mut State) -> isize {
            if (lp & 0xFFFF) as u32 == 1 /*HTCLIENT*/ {
                let dis_step = !st.explorer_on && st.hover.and_then(|i| st.buttons.get(i)).map(|b| b.id == BTN_HOVER_MINUS || b.id == BTN_HOVER_PLUS || b.id == BTN_HOVER_TRACK).unwrap_or(false);
                if st.hover.is_some() && !dis_step {
                    unsafe { SetCursor(st.hand_cursor); }
                    return 1;
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

