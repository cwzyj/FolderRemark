use core::ptr::null;
use crate::uiscale;
use crate::consts::{DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, GWLP_USERDATA, HTCAPTION, HTCLIENT, TIMER_ANIM, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCPAINT, WM_PAINT, WM_SETTINGCHANGE, WM_SIZE, WM_TIMER};
use crate::ini::get_folder_note;
use crate::modcfg::{card_cfg_cached, card_theme_is_dark, note_card_colors_for};
use crate::noteindex::{extract_tags, tag_color_for};
use crate::pinboard::{pin_list, pin_persist_positions, PinWinData, WM_THEMECHANGE};
use crate::quickpick::open_folder_in_explorer;
use crate::theme::{fill_rect_color, line, round_box, text_in, with_gp};
use crate::util::folder_title_name;
use crate::win32::{BeginPaint, BitBlt, copy_text_clipboard, CreateCompatibleBitmap, CreateCompatibleDC, current_exe, DefWindowProcW, DeleteDC, DeleteObject, DestroyWindow, EndPaint, GetClientRect, GetTickCount64, GetWindowLongPtrW, GetWindowRect, HDC, HWND, InvalidateRect, KillTimer, MINMAXINFO, PAINTSTRUCT, RECT, SelectObject, SetTimer};
use crate::wnd::resize_border_hit;

pub fn pin_btn_rects(w: i32, h: i32, sc: f32) -> (RECT, RECT, RECT, RECT) {
    let bh = (26.0 * sc).round() as i32;
    let y = h - (38.0 * sc).round() as i32;
    let x = (14.0 * sc).round() as i32;
    let bw_copy = (86.0 * sc).round() as i32;
    let bw_edit = (66.0 * sc).round() as i32;
    let bw_open = (66.0 * sc).round() as i32;
    let copy_r = RECT { left: x, top: y, right: x + bw_copy, bottom: y + bh };
    let edit_r = RECT { left: copy_r.right + (8.0 * sc).round() as i32, top: y, right: copy_r.right + (8.0 * sc).round() as i32 + bw_edit, bottom: y + bh };
    let open_r = RECT { left: edit_r.right + (8.0 * sc).round() as i32, top: y, right: edit_r.right + (8.0 * sc).round() as i32 + bw_open, bottom: y + bh };
    let cs = (22.0 * sc).round() as i32;
    let close_r = RECT { left: w - (12.0 * sc).round() as i32 - cs, top: (7.0 * sc).round() as i32, right: w - (12.0 * sc).round() as i32, bottom: (7.0 * sc).round() as i32 + cs };
    (copy_r, edit_r, open_r, close_r)
}

pub fn pt_in_rc(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub fn pin_draw(d: &PinWinData, hwnd: HWND, hdc: HDC) {
    let cfg = card_cfg_cached();
    let cols = note_card_colors_for(card_theme_is_dark(&cfg));
    let sc = unsafe { uiscale::scale_for_hwnd(hwnd) }.max(0.5);
    unsafe {
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd, &mut rc);
        let w = rc.right.max(1);
        let h = rc.bottom.max(1);
        fill_rect_color(hdc, &rc, cols.bg);
        // 顶部柔和强调条
        let accent_strip = RECT { left: 0, top: 0, right: w, bottom: (3.0 * sc).round() as i32 };
        fill_rect_color(hdc, &accent_strip, cols.accent);
        let now = GetTickCount64();

        let (_, _, _, close_r) = pin_btn_rects(w, h, sc);
        if d.hover_btn == 4 {
            round_box(hdc, &close_r, (5.0 * sc) as i32, cols.hover, None);
        }
        let mut rcl = close_r;
        text_in(hdc, "×", &mut rcl, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, d.font_ui, cols.muted);

        // 标题（文件夹名）
        let mut rt = RECT { left: (14.0 * sc).round() as i32, top: (8.0 * sc).round() as i32, right: close_r.left - (8.0 * sc).round() as i32, bottom: (36.0 * sc).round() as i32 };
        text_in(hdc, &folder_title_name(&d.folder), &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, d.font_b, cols.title);
        line(hdc, (12.0 * sc) as i32, (39.0 * sc).round() as i32, w - (12.0 * sc) as i32, (39.0 * sc).round() as i32, cols.border, 1);

        // 标签胶囊行（最多 1 行）
        let tags = extract_tags(&d.note);
        let mut y_cursor = (48.0 * sc).round() as i32;
        if !tags.is_empty() {
            let mut tx = (14.0 * sc).round() as i32;
            for t in tags.iter().take(4) {
                let lbl = format!("#{}", t);
                let pw = ((lbl.chars().count() as f32) * 11.0 * sc + 16.0 * sc).round() as i32;
                if tx + pw > w - (14.0 * sc) as i32 { break; }
                let trc = RECT { left: tx, top: y_cursor, right: tx + pw, bottom: y_cursor + (20.0 * sc).round() as i32 };
                let (bg, fg) = tag_color_for(t, card_theme_is_dark(&cfg));
                round_box(hdc, &trc, (8.0 * sc) as i32, bg, None);
                let mut rtxt = trc;
                text_in(hdc, &lbl, &mut rtxt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, d.font_s, fg);
                tx += pw + (6.0 * sc).round() as i32;
            }
            y_cursor += (28.0 * sc).round() as i32;
        }

        // 备注正文
        let mut rbody = RECT {
            left: (14.0 * sc).round() as i32,
            top: y_cursor,
            right: w - (14.0 * sc).round() as i32,
            bottom: h - (48.0 * sc).round() as i32,
        };
        if rbody.bottom > rbody.top {
            let body = if d.note.trim().is_empty() { "（备注已被清空或删除）".to_string() } else { d.note.clone() };
            text_in(hdc, &body, &mut rbody, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX, d.font_ui, if d.note.trim().is_empty() { cols.muted } else { cols.text });
        }

        // 底部按钮
        let (copy_r, edit_r, open_r, _) = pin_btn_rects(w, h, sc);
        let copied = d.copied_until > now;
        for (r, lbl, hb, id_hover) in [(copy_r, if copied { "✓ 已复制" } else { "复制备注" }, 1u8, 1u8), (edit_r, "编辑", 2u8, 2u8), (open_r, "打开", 3u8, 3u8)] {
            let _ = id_hover;
            let is_hot = d.hover_btn == hb;
            let (bg, fg, brd) = if copied && hb == 1 {
                (cols.green_bg, cols.green_fg, None)
            } else {
                (if is_hot { cols.accent_bg } else { cols.bg }, if is_hot { cols.accent } else { cols.text }, Some(cols.border))
            };
            round_box(hdc, &r, (7.0 * sc) as i32, bg, brd);
            let mut rr = r;
            text_in(hdc, lbl, &mut rr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, d.font_s, fg);
        }
        // 外框 1px
        line(hdc, 0, 0, w - 1, 0, cols.border, 1);
        line(hdc, 0, h - 1, w - 1, h - 1, cols.border, 1);
        line(hdc, 0, 0, 0, h - 1, cols.border, 1);
        line(hdc, w - 1, 0, w - 1, h - 1, cols.border, 1);
    }
}

pub extern "system" fn pin_wnd_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let dp = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut PinWinData;
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let w = rc.right.max(1);
            let h = rc.bottom.max(1);
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(mem, bmp);
            if !dp.is_null() {
                with_gp(mem, || pin_draw(&*dp, hwnd, mem));
            }
            BitBlt(hdc, 0, 0, w, h, mem, 0, 0, 0x00CC0020);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(hwnd, &ps);
            0
        },
        WM_MOUSEACTIVATE => 3, // MA_NOACTIVATE：点击按钮不抢走当前软件键盘焦点
        WM_NCCALCSIZE => {
            if wp != 0 { 0 } else { unsafe { DefWindowProcW(hwnd, msg, wp, lp) } }
        },
        WM_NCPAINT => 0,
        WM_NCACTIVATE => {
            crate::wnd::apply_borderless_dwm(hwnd);
            1
        },
        WM_GETMINMAXINFO => unsafe {
            if lp != 0 {
                let mmi = &mut *(lp as *mut MINMAXINFO);
                let sc = uiscale::scale_for_hwnd(hwnd);
                mmi.pt_min_track_size.x = (264.0 * sc).round() as i32;
                mmi.pt_min_track_size.y = (126.0 * sc).round() as i32;
            }
            0
        },
        WM_NCHITTEST => {
            let sx = (lp & 0xFFFF) as i16 as i32;
            let sy = ((lp >> 16) & 0xFFFF) as i16 as i32;
            unsafe {
                let mut wrc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetWindowRect(hwnd, &mut wrc);
                let sc = uiscale::scale_for_hwnd(hwnd);
                let ww = (wrc.right - wrc.left).max(1);
                let wh = (wrc.bottom - wrc.top).max(1);
                let px = sx - wrc.left;
                let py = sy - wrc.top;
                let b = (8.0 * sc).round() as i32;
                let corner = (13.0 * sc).round() as i32;
                let (_, _, _, cr) = pin_btn_rects(ww, wh, sc);
                // 关闭按钮优先于右上角热区
                if pt_in_rc(&cr, px, py) { return HTCLIENT; }
                let hit = resize_border_hit(px, py, ww, wh, b, corner);
                if hit != -1 && hit != HTCLIENT { return hit; }
                if px < 0 || py < 0 || px >= ww || py >= wh { return HTCLIENT; }
                let hdr = (38.0 * sc).round() as i32;
                if py >= 0 && py < hdr { return HTCAPTION; }
            }
            HTCLIENT
        },
        WM_MOUSEMOVE => {
            if !dp.is_null() {
                let d = unsafe { &mut *dp };
                let x = (lp & 0xFFFF) as i16 as i32;
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                let sc = unsafe { uiscale::scale_for_hwnd(hwnd) };
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                unsafe { GetClientRect(hwnd, &mut rc); }
                let (cr, er, orr, xr) = pin_btn_rects(rc.right, rc.bottom, sc);
                let hb = if pt_in_rc(&cr, x, y) { 1 } else if pt_in_rc(&er, x, y) { 2 } else if pt_in_rc(&orr, x, y) { 3 } else if pt_in_rc(&xr, x, y) { 4 } else { 0 };
                if hb != d.hover_btn {
                    d.hover_btn = hb;
                    unsafe { InvalidateRect(hwnd, null(), 0); }
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_LBUTTONUP => {
            if !dp.is_null() {
                let d = unsafe { &mut *dp };
                let x = (lp & 0xFFFF) as i16 as i32;
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                unsafe {
                    let sc = uiscale::scale_for_hwnd(hwnd);
                    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    GetClientRect(hwnd, &mut rc);
                    let (cr, er, orr, xr) = pin_btn_rects(rc.right, rc.bottom, sc);
                    if pt_in_rc(&cr, x, y) {
                        copy_text_clipboard(hwnd, &d.note);
                        d.copied_until = GetTickCount64() + 1500;
                        SetTimer(hwnd, TIMER_ANIM, 500, null());
                        InvalidateRect(hwnd, null(), 0);
                    } else if pt_in_rc(&er, x, y) {
                        // 打开该文件夹编辑小窗进程
                        let exe = current_exe();
                        let _ = std::process::Command::new(exe).arg(&d.folder).spawn();
                    } else if pt_in_rc(&orr, x, y) {
                        open_folder_in_explorer(&d.folder);
                    } else if pt_in_rc(&xr, x, y) {
                        DestroyWindow(hwnd);
                    }
                }
            }
            0
        }
        WM_TIMER => {
            if !dp.is_null() {
                let d = unsafe { &mut *dp };
                let latest = get_folder_note(&d.folder);
                if latest != d.note {
                    d.note = latest;
                    unsafe { InvalidateRect(hwnd, null(), 0); }
                }
                let now = unsafe { GetTickCount64() };
                if d.copied_until != 0 && now >= d.copied_until {
                    d.copied_until = 0;
                    unsafe { InvalidateRect(hwnd, null(), 0); }
                }
            }
            0
        }
        WM_THEMECHANGE | WM_SETTINGCHANGE => {
            unsafe { InvalidateRect(hwnd, null(), 0); }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_EXITSIZEMOVE | WM_SIZE => {
            if msg == WM_EXITSIZEMOVE {
                pin_persist_positions();
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_CLOSE => {
            unsafe { DestroyWindow(hwnd); }
            0
        }
        WM_DESTROY => unsafe {
            KillTimer(hwnd, TIMER_ANIM);
            if !dp.is_null() {
                let d = Box::from_raw(dp);
                crate::theme::destroy_font(d.font_b);
                crate::theme::destroy_font(d.font_ui);
                crate::theme::destroy_font(d.font_s);
                if let Ok(mut list) = pin_list().lock() {
                    list.retain(|(ha, _)| *ha != hwnd as usize);
                }
            }
            pin_persist_positions();
            DefWindowProcW(hwnd, msg, wp, lp)
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
