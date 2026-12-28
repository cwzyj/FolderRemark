use core::ffi::c_void;
use crate::consts::{DT_BOTTOM, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_PATH_ELLIPSIS, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, TRANSPARENT};
use crate::glass::{text_repair, text_snapshot};
use crate::theme::{cached_gp_brush, to_argb};
use crate::win32::{DrawTextW, GdipCreateBitmapFromScan0, GdipDeleteFont, GdipDrawString, GdipGetImageGraphicsContext, GdipMeasureString, GdipSetCompositingMode, GdipSetTextRenderingHint, GetObjectW, GetTextExtentPoint32W, GetTextMetricsW, GP_CUR, GP_PREMUL, GpRectF, HBRUSH, HDC, HFONT, HPEN, RECT, SelectObject, SetBkMode, SetTextColor, SIZE};
use super::font_cache::obtain_gp_font;
use super::text_cache::{cached_gp_string_format, lookup_text_width, save_text_width, FastMap};

/// 栈上 UTF-16 小缓冲（≤255 码元零堆分配），超长文本才回退临时 Vec。
pub(super) fn with_wide<T>(s: &str, f: impl FnOnce(*const u16, i32) -> T) -> T {
    let mut stack = [0u16; 256];
    let mut n = 0usize;
    for u in s.encode_utf16() {
        if n >= 255 {
            let mut v = Vec::with_capacity(s.len() + 1);
            v.extend(s.encode_utf16());
            let len = v.len() as i32;
            v.push(0);
            return f(v.as_ptr(), len);
        }
        stack[n] = u;
        n += 1;
    }
    stack[n] = 0;
    f(stack.as_ptr(), n as i32)
}

pub fn text_in(hdc: HDC, s: &str, rc: &mut RECT, fmt: u32, font: HFONT, color: u32) {
    if fmt & DT_CALCRECT != 0 { return; }

    // DT_SINGLELINE 不忽略换行，统一折叠为空格（绝大多数字符串无需分配）。
    let flat;
    let draw_s = if fmt & DT_SINGLELINE != 0 && (s.contains('\r') || s.contains('\n')) {
        let mut out = String::with_capacity(s.len());
        let mut last_sp = false;
        for ch in s.chars() {
            if ch == '\r' || ch == '\n' {
                if !last_sp { out.push(' '); last_sp = true; }
            } else {
                out.push(ch);
                last_sp = false;
            }
        }
        flat = out;
        flat.as_str()
    } else { s };

    let gpre = GP_PREMUL.with(|c| c.get());
    let gcur = GP_CUR.with(|c| c.get());
    let gdraw = if !gpre.is_null() { gpre } else { gcur };
    if !gdraw.is_null() {
        unsafe {
            let (gp_font, temp_font) = obtain_gp_font(hdc, font);
            if !gp_font.is_null() {
                let single = fmt & DT_SINGLELINE != 0;
                let align = if fmt & DT_CENTER != 0 { 1 } else if fmt & DT_RIGHT != 0 { 2 } else { 0 };
                let lalign = if fmt & DT_VCENTER != 0 { 1 } else if fmt & DT_BOTTOM != 0 { 2 } else { 0 };
                let trim = if fmt & DT_END_ELLIPSIS != 0 || fmt & DT_PATH_ELLIPSIS != 0 {
                    if single { 3 } else { 4 }
                } else { 0 };
                let sf = cached_gp_string_format(single, align, lalign, trim);
                if !sf.is_null() {
                    let rw = (rc.right - rc.left).max(0) as f32;
                    let rh = (rc.bottom - rc.top).max(0) as f32;
                    if rw > 1.0 && rh > 1.0 {
                        let rf = GpRectF { x: rc.left as f32, y: rc.top as f32, w: rw, h: rh };
                        let patched = !temp_font && gpre == gcur
                            && super::text_patch::draw_text_patch(draw_s, color, fmt, rc, gp_font, sf);
                        if !patched {
                            GdipSetCompositingMode(gdraw, 0);
                            GdipSetTextRenderingHint(gdraw, 3);
                            with_wide(draw_s, |ptr, len| {
                                GdipDrawString(gdraw, ptr, len, gp_font, &rf, sf, cached_gp_brush(to_argb(color)));
                            });
                        }
                    }
                }
                if temp_font { GdipDeleteFont(gp_font); }
                return;
            }
        }
    }

    let rep = if gpre.is_null() { text_snapshot(rc, fmt) } else { None };
    unsafe {
        let old = SelectObject(hdc, font);
        SetTextColor(hdc, color);
        SetBkMode(hdc, TRANSPARENT);
        with_wide(draw_s, |ptr, _| { DrawTextW(hdc, ptr, -1, rc, fmt); });
        SelectObject(hdc, old);
    }
    if let Some(r) = rep { text_repair(r, color); }
}

/// 不依赖 HDC 的字体宽度测量（与 `text_in` 使用同一 GDI+ GpFont 与排版格式）。
pub fn text_width_font(font: HFONT, s: &str) -> i32 {
    if font.is_null() || s.is_empty() { return 0; }
    if let Some(w) = lookup_text_width(font, s) { return w; }
    let width = unsafe { measure_gdip_string(font, s, std::ptr::null_mut()) };
    let width = if width >= 0 { width } else { estimate_fallback_width(font, s) };
    save_text_width(font, s, width);
    width
}

fn estimate_fallback_width(font: HFONT, s: &str) -> i32 {
    let mut lf = [0i32; 16];
    let got = unsafe { GetObjectW(font, std::mem::size_of::<[i32; 16]>() as i32, lf.as_mut_ptr() as *mut c_void) };
    let em = if got > 0 { (-lf[0]).abs().max(1) as f32 } else { 13.0 };
    let units: f32 = s.chars().map(|c| if c == ' ' { 0.35 } else if c.is_ascii() { 0.62 } else { 1.0 }).sum();
    (units * em).ceil().max(0.0) as i32
}

/// 用真实字体测量文本宽度（与 GDI+ 绘制同源，避免 GDI/GDI+ 度量不一致导致文字溢出）。
pub fn text_width_px(hdc: HDC, font: HFONT, s: &str) -> i32 {
    if hdc.is_null() || font.is_null() { return 0; }
    if let Some(w) = lookup_text_width(font, s) { return w; }
    let mut width = unsafe { measure_gdip_string(font, s, hdc) };
    if width < 0 {
        width = unsafe {
            let old = SelectObject(hdc, font);
            let mut wbuf = [0u16; 512];
            let mut n = 0usize;
            for u in s.encode_utf16() { if n >= 511 { break; } wbuf[n] = u; n += 1; }
            let mut sz = SIZE { cx: 0, cy: 0 };
            let ok = GetTextExtentPoint32W(hdc, wbuf.as_ptr(), n as i32, &mut sz);
            SelectObject(hdc, old);
            if ok != 0 { sz.cx.max(0) } else { 0 }
        };
    }
    save_text_width(font, s, width);
    width
}

unsafe fn measure_gdip_string(font: HFONT, s: &str, hdc: HDC) -> i32 {
    let (gp_font, temp_font) = obtain_gp_font(hdc, font);
    let mut width = -1;
    if !gp_font.is_null() {
        let g = measure_gfx();
        let sf = cached_gp_string_format(true, 0, 0, 0);
        if !g.is_null() && !sf.is_null() {
            let layout = GpRectF { x: 0.0, y: 0.0, w: 1.0e6, h: 1.0e6 };
            let mut bound = GpRectF { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
            with_wide(s, |ptr, len| {
                let st = GdipMeasureString(g, ptr, len, gp_font, &layout, sf, &mut bound, std::ptr::null_mut(), std::ptr::null_mut());
                if st == 0 { width = bound.w.ceil().max(0.0) as i32; }
            });
        }
        if temp_font { GdipDeleteFont(gp_font); }
    }
    width
}

thread_local! {
    static MEASURE_GFX: std::cell::Cell<*mut c_void> = const { std::cell::Cell::new(std::ptr::null_mut()) };
    static MEASURE_BMP: std::cell::Cell<*mut c_void> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

unsafe fn measure_gfx() -> *mut c_void {
    let cur = MEASURE_GFX.with(|c| c.get());
    if !cur.is_null() { return cur; }
    let mut bmp: *mut c_void = std::ptr::null_mut();
    let mut g: *mut c_void = std::ptr::null_mut();
    if GdipCreateBitmapFromScan0(1, 1, 0, 0x0026_200A, std::ptr::null_mut(), &mut bmp) == 0 && !bmp.is_null()
        && GdipGetImageGraphicsContext(bmp, &mut g) == 0 && !g.is_null() {
        MEASURE_BMP.with(|c| c.set(bmp));
        MEASURE_GFX.with(|c| c.set(g));
        return g;
    }
    std::ptr::null_mut()
}

pub(super) fn release_measure_gfx() {
    let g = MEASURE_GFX.with(|c| c.replace(std::ptr::null_mut()));
    let b = MEASURE_BMP.with(|c| c.replace(std::ptr::null_mut()));
    unsafe {
        if !g.is_null() { crate::win32::GdipDeleteGraphics(g); }
        if !b.is_null() { crate::win32::GdipDisposeImage(b); }
    }
}

pub fn font_line_h(hdc: HDC, font: HFONT) -> i32 {
    if hdc.is_null() || font.is_null() { return 0; }
    unsafe {
        let old = SelectObject(hdc, font);
        let mut tm = [0u8; 64];
        let ok = GetTextMetricsW(hdc, tm.as_mut_ptr() as *mut c_void);
        SelectObject(hdc, old);
        if ok == 0 { 0 } else { i32::from_ne_bytes([tm[0], tm[1], tm[2], tm[3]]).max(1) }
    }
}

// 线程内缓存复用画刷/画笔（FastHasher 替代默认 SipHash，O(1) 短哈希）。
thread_local! {
    pub(super) static GDI_BRUSH_CACHE: std::cell::RefCell<FastMap<u32, HBRUSH>> = std::cell::RefCell::new(FastMap::default());
    pub(super) static GDI_PEN_CACHE: std::cell::RefCell<FastMap<(u32, i32), HPEN>> = std::cell::RefCell::new(FastMap::default());
    pub(super) static GP_BRUSH_CACHE: std::cell::RefCell<FastMap<u32, *mut c_void>> = std::cell::RefCell::new(FastMap::default());
    pub(super) static GP_PEN_CACHE: std::cell::RefCell<FastMap<(u32, u32, bool), *mut c_void>> = std::cell::RefCell::new(FastMap::default());
}