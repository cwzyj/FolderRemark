
pub struct HoverCardState {
    pub font_px: u32,
    pub text: String,
    pub folder: String,
    pub note_raw: String,
    pub tags: Vec<String>,
    pub stats_text: String,
    pub stale_text: String,
    pub card_sig: String,
    pub dismissed_folder: Option<String>,
    pub visible: bool,
    pub pad_x: i32,
    pub pad_y: i32,
    pub scale: f32,
    pub font: HFONT,
    pub font_small: HFONT,
    pub dark: bool,
    pub body_top: i32,
    pub body_h: i32,
    pub tags_top: i32,
    pub tags_h: i32,
    pub stats_top: i32,
    pub stats_h: i32,
    pub stale_top: i32,
    pub stale_h: i32,
    pub editing: bool,
    pub edit_hwnd: HWND,
    pub edit_brush: HBRUSH,
    pub pre_edit_h: i32,
    pub pre_edit_w: i32,
    pub edit_started_ms: u64,
    pub save_err: bool,
    pub ghost: bool,
    pub flash_ok_until: u64,
}

const WM_HOVER_SAVE_EDIT: u32 = 0x0465; // WM_USER + 101
const WM_HOVER_CANCEL_EDIT: u32 = 0x0466; // WM_USER + 102
static INLINE_EDIT_OLD_PROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

mod edit_focus_ffi {
    #[link(name = "user32")]
    extern "system" {
        pub fn AttachThreadInput(attach: u32, attach_to: u32, f_attach: i32) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: *mut core::ffi::c_void, pid: *mut u32) -> u32;
        pub fn GetCurrentThreadId() -> u32;
        pub fn GetAsyncKeyState(vk: i32) -> i16;
    }
}

/// 当前卡片实际底色（普通卡 = 主题卡底；07 轻提示 = 溶入一点强调色的淡玻璃底）
pub fn hover_effective_bg(dark: bool, ghost: bool) -> u32 {
    let c = note_card_colors_for(dark);
    if ghost {
        let accent = if dark { 0x60A5FA } else { 0x2563EB };
        blend_rgb(c.bg, accent, if dark { 0.16 } else { 0.10 })
    } else { c.bg }
}

/// 悬停卡正文排版唯一标准：GDI `DT_EDITCONTROL` 与原生多行 EDIT 同一换行/行距/字宽口径。
/// 普通态绘制与 `hover_show_card` 测宽测高必须共用这一组标志；进入内嵌编辑后不改任何外框尺寸。
const HOVER_BODY_WRAP: u32 = DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;

unsafe fn hover_body_height(hdc: HDC, font: HFONT, s: &str, w: i32) -> i32 {
    let old = SelectObject(hdc, font);
    let mut rc = RECT { left: 0, top: 0, right: w.max(1), bottom: 0 };
    let ws = wide(s);
    DrawTextW(hdc, ws.as_ptr(), -1, &mut rc, DT_CALCRECT | HOVER_BODY_WRAP);
    SelectObject(hdc, old);
    (rc.bottom - rc.top).max(0)
}

/// 普通态正文用 GDI 原生绘制（与内嵌 EDIT 同字体、同格式矩形、同 CLEARTYPE 栅格化），
/// 点击进入编辑时字形、断行、行距、落点完全不变，不会出现“编辑后文字变大/重排”；
/// 超出最大行数时仅普通态按同一排版口径截断并补省略号（编辑态保留全文可滚动）。
unsafe fn hover_draw_body_text(hdc: HDC, s: &str, rc: &mut RECT, font: HFONT, color: u32) {
    let old = SelectObject(hdc, font);
    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, color);
    let width = (rc.right - rc.left).max(1);
    let avail_h = (rc.bottom - rc.top).max(1);
    let mut owned: Option<String> = None;
    if hover_body_height(hdc, font, s, width) > avail_h {
        let chars: Vec<char> = s.chars().collect();
        let (mut lo, mut hi) = (0usize, chars.len());
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            let mut cand: String = chars[..mid].iter().collect();
            cand.push('…');
            if hover_body_height(hdc, font, &cand, width) <= avail_h { lo = mid; } else { hi = mid.saturating_sub(1); }
        }
        let mut cand: String = chars[..lo].iter().collect();
        cand.push('…');
        owned = Some(cand);
    }
    let draw_s = match owned.as_deref() { Some(t) => t, None => s };
    let w = wide(draw_s);
    DrawTextW(hdc, w.as_ptr(), -1, rc, DT_LEFT | HOVER_BODY_WRAP);
    SetTextColor(hdc, 0);
    SelectObject(hdc, old);
}

/// 纯几何计算：编辑态输入框直接覆盖原正文区域，与普通态等宽等高、零内层边框。
/// 不改变卡片外框尺寸/位置，切换无跳动
pub fn hover_edit_rect_pure(w: i32, sc: f32, pad_x: i32, body_top: i32, body_h: i32) -> RECT {
    let sc = if sc > 0.2 { sc } else { 1.0 };
    let min_h = (12.0 * sc).round().max(12.0) as i32;
    RECT {
        left: pad_x,
        top: body_top,
        right: (w - pad_x).max(pad_x + 40),
        bottom: body_top + body_h.max(min_h),
    }
}

fn hover_edit_rect(w: i32, st: &HoverCardState) -> RECT {
    hover_edit_rect_pure(w, st.scale, st.pad_x, st.body_top, st.body_h)
}

/// 把卡片客户区点击坐标换算成 EDIT 的 WM_LBUTTONDOWN/UP lParam（相对输入框客户区）。
/// 命中输入框内返回 Some，交给 EDIT 原生逻辑按点击位置落光标；框外返回 None（落到末尾）
pub fn edit_click_lparam(er: RECT, cx: i32, cy: i32) -> Option<isize> {
    if cx < er.left || cx >= er.right || cy < er.top || cy >= er.bottom { return None; }
    let lx = (cx - er.left) & 0xFFFF;
    let ly = (cy - er.top) & 0xFFFF;
    Some(((ly << 16) | lx) as isize)
}

fn hover_read_edit_text(edit: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(edit);
        if n <= 0 { return String::new(); }
        let mut buf: Vec<u16> = vec![0u16; (n as usize) + 2];
        let got = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..(got.max(0) as usize)]).replace(['\r', '\n'], " ")
    }
}

extern "system" fn hover_edit_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        let composing = ime_composing(hwnd);
        if msg == 0x0100 || msg == 0x0104 { // WM_KEYDOWN / WM_SYSKEYDOWN
            let vk = wp as u32;
            if !composing {
                if vk == 0x41 && key_down(0x11) {
                    edit_select_all(hwnd);
                    return 0;
                }
                if vk == 0x0D { // Enter -> 通知卡片保存，避免在子控件过程内销毁自身
                    let card = GetParent(hwnd);
                    if !card.is_null() { PostMessageW(card, WM_HOVER_SAVE_EDIT, 0, 0); }
                    return 0;
                }
                if vk == 0x1B { // Esc -> 取消内嵌编辑
                    let card = GetParent(hwnd);
                    if !card.is_null() { PostMessageW(card, WM_HOVER_CANCEL_EDIT, 0, 0); }
                    return 0;
                }
            }
        }
        if msg == 0x007B { // WM_CONTEXTMENU：原生剪切/复制/粘贴/全选菜单
            if show_edit_context_menu(hwnd) { return 0; }
        }
        let old = INLINE_EDIT_OLD_PROC.load(std::sync::atomic::Ordering::Relaxed);
        if old != 0 { CallWindowProcW(old, hwnd, msg, wp, lp) } else { DefWindowProcW(hwnd, msg, wp, lp) }
    }
}

/// 单击卡片直接进入内嵌编辑：卡片外框、尺寸、底色、圆角边框保持与普通卡完全一致，
/// 只在原正文位置覆盖一个无边框、同字体同底色的输入框；点击文字哪一处，光标就落在哪一处
pub unsafe fn hover_start_edit(card: HWND, sp: *mut HoverCardState, click_x: i32, click_y: i32) {
    let st = &mut *sp;
    if st.editing {
        if !st.edit_hwnd.is_null() { SetFocus(st.edit_hwnd); }
        return;
    }
    if st.folder.is_empty() { return; }
    st.editing = true;
    st.save_err = false;
    st.flash_ok_until = 0;
    KillTimer(card, 1);
    KillTimer(card, 2);
    st.edit_started_ms = mono_ms();
    // 与客户区绘制坐标严格统一（WS_POPUP 无边框，GetClientRect 与 SetWindowPos 尺寸一致）
    let mut cr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(card, &mut cr);
    let cw = (cr.right - cr.left).max(80);
    let ch = (cr.bottom - cr.top).max(40);
    st.pre_edit_h = ch;
    st.pre_edit_w = cw;
    let sc = st.scale;
    let er = hover_edit_rect(cw, st);
    // 编辑态允许获得键盘焦点，确保点击后立即可打字（不改窗口尺寸/位置，避免跳变）
    let ex = GetWindowLongPtrW(card, -20) as u32;
    SetWindowLongPtrW(card, -20, (ex & !0x0800_0000) as isize);

    let line_h = ((st.font_px as f32) * sc * 1.42).ceil() as i32;
    let multiline = (er.bottom - er.top) > line_h + line_h / 2;
    let cls_edit = wide("EDIT");
    let hinst = GetModuleHandleW(null_mut());
    // 无边框、与卡片同字体；单行横向滚动、多行自动换行（Enter 已在子类过程拦截保存）
    let style: u32 = 0x5000_0000 /*WS_CHILD|WS_VISIBLE*/ | if multiline { 0x0004 /*ES_MULTILINE*/ } else { 0x0080 /*ES_AUTOHSCROLL*/ };
    let raw_single = st.note_raw.replace(['\r', '\n'], " ");
    let txt_w = wide(if multiline { &st.note_raw } else { &raw_single });
    let edit = CreateWindowExW(
        0, cls_edit.as_ptr(), txt_w.as_ptr(), style,
        er.left, er.top, (er.right - er.left).max(40), (er.bottom - er.top).max(20),
        card, null_mut(), hinst, null_mut(),
    );
    if edit.is_null() {
        st.editing = false;
        SetWindowLongPtrW(card, -20, ex as isize);
        return;
    }
    SendMessageW(edit, 0x0030 /*WM_SETFONT*/, st.font as usize, 1);
    SendMessageW(edit, 0x00D3 /*EM_SETMARGINS*/, 3 /*EC_LEFTMARGIN|EC_RIGHTMARGIN*/, 0);
    if multiline {
        // 强制格式矩形 = 整个正文覆盖区（无内缩/无预留滚动条槽），与普通态 GDI 绘制矩形逐像素一致
        let mut fmt_rc = RECT { left: 0, top: 0, right: er.right - er.left, bottom: er.bottom - er.top };
        SendMessageW(edit, 0x00B4 /*EM_SETRECTNP*/, 0, &mut fmt_rc as *mut RECT as isize);
    }
    let old = SetWindowLongPtrW(edit, GWLP_WNDPROC, hover_edit_proc as *const () as isize);
    INLINE_EDIT_OLD_PROC.store(old, std::sync::atomic::Ordering::Relaxed);
    st.edit_hwnd = edit;
    st.edit_brush = CreateSolidBrush(hover_effective_bg(st.dark, st.ghost));
    let fg = GetForegroundWindow();
    let cur_tid = edit_focus_ffi::GetCurrentThreadId();
    let fg_tid = if fg.is_null() { 0 } else { edit_focus_ffi::GetWindowThreadProcessId(fg, null_mut()) };
    if fg_tid != 0 && fg_tid != cur_tid { edit_focus_ffi::AttachThreadInput(cur_tid, fg_tid, 1); }
    SetForegroundWindow(card);
    SetFocus(edit);
    if fg_tid != 0 && fg_tid != cur_tid { edit_focus_ffi::AttachThreadInput(cur_tid, fg_tid, 0); }
    // 点击正文即从点击处落光标：向 EDIT 转发一次原生左键按下/抬起，按字符位置设置 caret（点击框外则落到末尾）
    if let Some(lp) = edit_click_lparam(er, click_x, click_y) {
        SendMessageW(edit, 0x0201 /*WM_LBUTTONDOWN*/, 1, lp);
        SendMessageW(edit, 0x0202 /*WM_LBUTTONUP*/, 0, lp);
    } else {
        SendMessageW(edit, 0x00B1 /*EM_SETSEL*/, (-1isize) as usize, -1);
    }
    InvalidateRect(card, null(), 1);
}

/// 结束内嵌编辑（不写盘）；保存写盘在 WM_HOVER_SAVE_EDIT 分支先成功后调用。卡片尺寸编辑前后不变，无需还原尺寸
pub unsafe fn hover_stop_edit(card: HWND, sp: *mut HoverCardState) {
    let st = &mut *sp;
    if !st.editing { return; }
    st.editing = false;
    if !st.edit_hwnd.is_null() {
        DestroyWindow(st.edit_hwnd);
        st.edit_hwnd = null_mut();
    }
    INLINE_EDIT_OLD_PROC.store(0, std::sync::atomic::Ordering::Relaxed);
    if !st.edit_brush.is_null() {
        DeleteObject(st.edit_brush);
        st.edit_brush = null_mut();
    }
    if !card.is_null() {
        let ex = GetWindowLongPtrW(card, -20) as u32;
        SetWindowLongPtrW(card, -20, (ex | 0x0800_0000) as isize); // 恢复 WS_EX_NOACTIVATE
    }
    st.save_err = false;
}

fn hover_measure_line(hdc: HDC, s: &str, font: HFONT, max_w: i32) -> i32 {
    unsafe {
        let old = SelectObject(hdc, font);
        let mut rc = RECT { left: 0, top: 0, right: max_w, bottom: 0 };
        let w = wide(s);
        DrawTextW(hdc, w.as_ptr(), -1, &mut rc, 0x0400 | 0x0800 | 0x20); // CALCRECT | NOPREFIX | SINGLELINE
        SelectObject(hdc, old);
        (rc.right - rc.left).max(1)
    }
}

pub unsafe fn hover_hide_card(card: HWND, sp: *mut HoverCardState) {
    if !card.is_null() && !sp.is_null() && (*sp).visible {
        if (*sp).editing { hover_stop_edit(card, sp); }
        ShowWindow(card, 0);
        (*sp).visible = false;
        (*sp).ghost = false;
        (*sp).flash_ok_until = 0;
        KillTimer(card, 1);
        KillTimer(card, 2);
    }
}

