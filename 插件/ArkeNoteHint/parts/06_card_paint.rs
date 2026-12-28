// ---------------- 置顶卡片窗口（双缓冲，仅主线程操作） ----------------
struct OvState {
    text: String, visible: bool, w: i32, h: i32, pad_x: i32, pad_y: i32, body_h: i32, mode: &'static str,
    folder: String, editing: bool, edit: HWND, edit_brush: P, pre_edit_h: i32, pre_edit_w: i32, flash: String, flash_ok: bool,
    edit_started_ms: u64, scale: f32,
}
thread_local! {
    static OV: RefCell<OvState> = RefCell::new(OvState {
        text: String::new(), visible: false, w: 10, h: 10, pad_x: 12, pad_y: 10, body_h: 10, mode: "",
        folder: String::new(), editing: false, edit: ptr::null_mut(), edit_brush: ptr::null_mut(),
        pre_edit_h: 10, pre_edit_w: 10, flash: String::new(), flash_ok: true,
        edit_started_ms: 0, scale: 1.0,
    });
}

struct GdiCache { memdc: HDC, membm: P, w: i32, h: i32, font: P, font_scale: f32, font_s: P, brush: P, pen: P, pen_w: i32, rgn_w: i32, rgn_h: i32 }
thread_local! {
    static GDI: RefCell<GdiCache> = RefCell::new(GdiCache { memdc: ptr::null_mut(), membm: ptr::null_mut(), w: 0, h: 0, font: ptr::null_mut(), font_scale: 0.0, font_s: ptr::null_mut(), brush: ptr::null_mut(), pen: ptr::null_mut(), pen_w: 0, rgn_w: 0, rgn_h: 0 });
}

fn make_font(px: f32) -> P {
    let face = wide("Microsoft YaHei UI");
    unsafe { CreateFontW(-((px).round() as i32), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) }
}

fn shared_font(s: f32) -> P {
    let sc = if s > 0.2 { s } else { 1.0 };
    let cfg = shared_cfg();
    let eff_px = (cfg.font_px * sc).max(11.0);
    GDI.with(|g| {
        let mut r = g.borrow_mut();
        if r.font.is_null() || (r.font_scale - eff_px).abs() > 0.001 {
            if !r.font.is_null() { unsafe { DeleteObject(r.font); } }
            r.font = make_font(eff_px);
            r.font_scale = eff_px;
        }
        r.font
    })
}

fn card_scale() -> f32 {
    OV.with(|o| { let sc = o.borrow().scale; if sc > 0.2 { sc } else { 1.0 } })
}

/// 返回 (窗口宽, 窗口高, pad_x, pad_y, 正文区高度 body_h)
/// 尺寸公式与主程序 hover_show_card 对齐：字号 14、内边距 12/10、宽度 238..=380 逻辑像素
/// （上限同时受当前显示器工作区 42% 限制），悬停卡正文最多 10 行，超长文本截断不撑爆屏幕。
fn measure_tip(text: &str, hover_card: bool, s: f32, work_w: i32) -> (i32, i32, i32, i32, i32) {
    let sc = if s > 0.2 { s } else { 1.0 };
    let cfg = shared_cfg();
    let pad_x = (BASE_PAD_X * sc).round() as i32;
    let pad_y = (BASE_PAD_Y * sc).round() as i32;
    let max_w = popup_max_w_px(sc, work_w);
    let min_w = ((BASE_MIN_W * sc).round() as i32).min(max_w);
    let max_inner = (max_w - pad_x * 2).max(80);
    let hdc_screen = unsafe { GetDC(ptr::null_mut()) };
    let hdc = unsafe { CreateCompatibleDC(hdc_screen) };
    let font = shared_font(sc);
    let old = unsafe { SelectObject(hdc, font) };
    let mut rc = RECT { left: 0, top: 0, right: max_inner, bottom: 0 };
    let wtext = wide(text);
    unsafe { DrawTextW(hdc, wtext.as_ptr(), -1, &mut rc, 0x0400 | 0x0010 | 0x0800); }
    unsafe { SelectObject(hdc, old); DeleteDC(hdc); ReleaseDC(ptr::null_mut(), hdc_screen); }
    let tw = (rc.right - rc.left).max(1);
    let mut body_h = (rc.bottom - rc.top).max(16);
    if hover_card {
        let line_h = ((cfg.font_px * sc * LINE_H_K).ceil()) as i32;
        let max_h = line_h * cfg.max_lines.max(1);
        if body_h > max_h { body_h = max_h; }
    }
    let w = (tw + pad_x * 2).clamp(min_w.min(max_w), max_w);
    let h = body_h + pad_y * 2;
    (w, h, pad_x, pad_y, body_h)
}

/// 单行文本实际像素宽（用于编辑态把输入框撑到刚好装下全文，不截断、不左右滚）
fn measure_line_px(text: &str, font: P, max_w: i32) -> i32 {
    let hdc_s = unsafe { GetDC(ptr::null_mut()) };
    let hdc = unsafe { CreateCompatibleDC(hdc_s) };
    let old = unsafe { SelectObject(hdc, font) };
    let mut rc = RECT { left: 0, top: 0, right: max_w.max(256), bottom: 0 };
    let wt = wide(text);
    unsafe {
        DrawTextW(hdc, wt.as_ptr(), -1, &mut rc, 0x0400 | 0x0020 | 0x0800); // CALCRECT | SINGLELINE | NOPREFIX
        SelectObject(hdc, old); DeleteDC(hdc); ReleaseDC(ptr::null_mut(), hdc_s);
    }
    (rc.right - rc.left).max(1)
}

/// 编辑态输入区域：直接覆盖原卡片正文位置（卡片尺寸不变、无外层二次框、无图钉）
fn edit_box_rect(o: &OvState) -> RECT {
    let s = if o.scale > 0.2 { o.scale } else { 1.0 };
    let min_h = (12.0 * s).round().max(12.0) as i32;
    let right = (o.w - o.pad_x).max(o.pad_x + 40);
    RECT { left: o.pad_x, top: o.pad_y, right, bottom: o.pad_y + o.body_h.max(min_h) }
}

/// 点击坐标 → EDIT 客户区 WM_LBUTTONDOWN/UP lParam；框外返回 None（光标落到末尾）
fn edit_click_lparam(er: RECT, cx: i32, cy: i32) -> Option<isize> {
    if cx < er.left || cx >= er.right || cy < er.top || cy >= er.bottom { return None; }
    let lx = (cx - er.left) & 0xFFFF;
    let ly = (cy - er.top) & 0xFFFF;
    Some(((ly << 16) | lx) as isize)
}

mod edit_focus_gdi {
    use core::ffi::c_void;
    #[link(name = "user32", kind = "raw-dylib")]
    extern "system" {
        pub fn AttachThreadInput(a: u32, b: u32, c: i32) -> i32;
        pub fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32;
        pub fn GetCurrentThreadId() -> u32;
    }
}

fn rgb_hex(h: u32) -> u32 { rgb((h >> 16) & 0xFF, (h >> 8) & 0xFF, h & 0xFF) }

fn draw_card(hdc: HDC) {
    let (text, w, h, pad_x, pad_y, scale) = OV.with(|o| {
        let o = o.borrow();
        (o.text.clone(), o.w, o.h, o.pad_x, o.pad_y, o.scale)
    });
    if w <= 0 || h <= 0 { return; }
    let s = if scale > 0.2 { scale } else { 1.0 };
    let pen_w = (1.0 * s).round().max(1.0) as i32;
    let cfg = shared_cfg();
    let dark = plugin_is_dark(cfg);
    let bg_hex = if dark { 0x1F2025u32 } else { 0xFFFFFFu32 };
    let text_hex = if dark { 0xECEEF2u32 } else { 0x1F2329u32 };
    let base_hex = if dark { 0x3A3E48u32 } else { 0xC9D1DDu32 };
    let accent_hex = if dark { 0x60A5FAu32 } else { 0x2563EBu32 };
    let bs = cfg.border.min(100) as f32 / 100.0;
    let border_hex = if bs <= 0.5 { blend_rgb_plug(bg_hex, base_hex, 0.30 + bs * 1.40) } else { blend_rgb_plug(base_hex, accent_hex, (bs - 0.5) * 0.70) };
    let bg_col = rgb_hex(bg_hex);
    let border_col = rgb_hex(border_hex);
    let (memdc, brush, pen) = GDI.with(|g| {
        let mut r = g.borrow_mut();
        if r.memdc.is_null() { r.memdc = unsafe { CreateCompatibleDC(hdc) }; }
        if r.membm.is_null() || r.w != w || r.h != h {
            let nbm = unsafe { CreateCompatibleBitmap(hdc, w, h) };
            unsafe { SelectObject(r.memdc, nbm); }
            if !r.membm.is_null() { unsafe { DeleteObject(r.membm); } }
            r.membm = nbm; r.w = w; r.h = h;
        }
        if !r.brush.is_null() { unsafe { DeleteObject(r.brush); } }
        r.brush = unsafe { CreateSolidBrush(bg_col) };
        if !r.pen.is_null() { unsafe { DeleteObject(r.pen); } }
        r.pen = unsafe { CreatePen(PS_SOLID, pen_w, border_col) };
        r.pen_w = pen_w;
        (r.memdc, r.brush, r.pen)
    });
    let font = shared_font(s);
    let full = RECT { left: 0, top: 0, right: w, bottom: h };
    unsafe { FillRect(memdc, &full, brush); }
    let ob = unsafe { SelectObject(memdc, brush) };
    let op = unsafe { SelectObject(memdc, pen) };
    let rad = (8.0 * s).round() as i32;
    unsafe { RoundRect(memdc, 0, 0, w, h, rad * 2, rad * 2); }
    unsafe { SelectObject(memdc, ob); SelectObject(memdc, op); }
    let (editing, is_hover, body_h) = OV.with(|o| {
        let r = o.borrow();
        (r.editing, r.mode == "hover", r.body_h)
    });
    let of = unsafe { SelectObject(memdc, font) };
    unsafe { SetBkMode(memdc, 1); }
    if editing {
        // 编辑态：外框/底色/圆角/尺寸与普通卡完全一致，正文由内嵌无边框 EDIT 原地接管，无额外按钮图钉
    } else if is_hover {
        // 普通悬停卡：纯备注正文（与修改前干净样式一致，单击即进入编辑）
        unsafe { SetTextColor(memdc, rgb_hex(text_hex)); }
        let bottom_txt = if is_hover { pad_y + body_h } else { h - pad_y };
        let mut rc = RECT { left: pad_x, top: pad_y, right: w - pad_x, bottom: bottom_txt };
        let wt = wide(&text);
        unsafe { DrawTextW(memdc, wt.as_ptr(), -1, &mut rc, 0x0010 | 0x0800 | 0x8000); }
    } else {
        unsafe { SetTextColor(memdc, rgb_hex(text_hex)); }
        let mut rc = RECT { left: pad_x, top: pad_y, right: w - pad_x, bottom: h - pad_y };
        let wt = wide(&text);
        unsafe { DrawTextW(memdc, wt.as_ptr(), -1, &mut rc, 0x0010 | 0x0800); }
    }
    unsafe { SelectObject(memdc, of); BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, SRCCOPY); }
}

