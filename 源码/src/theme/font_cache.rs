//! HFONT 生命周期与 GDI+ GpFont 缓存：同一 HFONT 只查一次 LOGFONT，之后走句柄四路缓存直达 GpFont。
//! 删除字体必须走 `destroy_font`（或先 `forget_font`），防止 Windows 复用 HFONT 句柄后命中旧字体。

use core::ffi::c_void;
use std::cell::RefCell;
use crate::consts::{DT_CALCRECT, DT_NOPREFIX, DT_WORDBREAK};
use super::text_cache::{hash_bytes, FastMap, forget_font, hfont_gp_get, hfont_gp_set, register_font};
use crate::win32::{
    CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject, DrawTextW, GdipCreateFont, GdipCreateFontFamilyFromName, GdipCreateFontFromDC,
    GdipDeleteFont, GdipDeleteFontFamily, GetObjectW, HFONT, HDC, RECT, SelectObject, wide,
};

thread_local! {
    static GP_FONT_CACHE: RefCell<FastMap<(i32, i32, u64), *mut c_void>> = RefCell::new(FastMap::default());
    static GP_FAMILY_CACHE: RefCell<FastMap<u64, *mut c_void>> = RefCell::new(FastMap::default());
    /// 预览卡片等每帧复用同一组字体规格：缓存 HFONT，避免反复 CreateFontW/DeleteObject。
    static HFONT_CACHE: RefCell<FastMap<(i32, i32, u64), HFONT>> = RefCell::new(FastMap::default());
    static MEASURE_DC: std::cell::Cell<HDC> = const { std::cell::Cell::new(std::ptr::null_mut()) };
    static MEASURE_H_CACHE: RefCell<FastMap<(usize, i32, u64), i32>> = RefCell::new(FastMap::default());
}

pub fn make_font(px: i32, weight: i32, face: &str) -> HFONT {
    let (weight, face) = resolve_ui_face(weight, face);
    let w = wide(face);
    let f = unsafe {
        CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, 1 /*DEFAULT_CHARSET*/, 0, 0, 5 /*CLEARTYPE_QUALITY*/, 0, w.as_ptr())
    };
    register_font(f, px, weight, face);
    f
}

/// Noto Sans SC（含独立 Medium 字族）是否可用：它比 Microsoft YaHei UI Regular 的笔画更饱满、
/// 汉字内白更开阔，小字号下发虚/横竖粘连明显更少；缺失时无缝回退系统雅黑。
fn noto_ui_available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        for name in ["Noto Sans SC Medium", "Noto Sans SC"] {
            let w = wide(name);
            let mut fam: *mut c_void = std::ptr::null_mut();
            let ok = unsafe { GdipCreateFontFamilyFromName(w.as_ptr(), std::ptr::null_mut(), &mut fam) } == 0
                && !fam.is_null();
            if !ok { return false; }
            unsafe { GdipDeleteFontFamily(fam); }
        }
        true
    })
}

/// 统一字族/字重解析：界面中文正文字重走 Noto Medium 字族（GDI 字重保持 400，避免合成加粗），
/// 标题/按钮等粗体走 Noto Sans SC Bold（面族 + 700）；Consolas 等其它字族原样透传。
fn resolve_ui_face(weight: i32, face: &str) -> (i32, &str) {
    if face == "Microsoft YaHei UI" && noto_ui_available() {
        if weight >= 550 {
            (700, "Noto Sans SC")
        } else {
            (400, "Noto Sans SC Medium")
        }
    } else {
        (weight, face)
    }
}

pub fn destroy_font(font: HFONT) {
    if font.is_null() { return; }
    forget_font(font);
    unsafe { DeleteObject(font); }
}

/// 按规格取得共享 HFONT（生命周期归缓存，调用方不可 destroy_font）。
pub fn cached_font(px: i32, weight: i32, face: &str) -> HFONT {
    let key = (px, weight, hash_bytes(face.as_bytes()));
    if let Some(f) = HFONT_CACHE.with(|m| m.borrow().get(&key).copied()) {
        if !f.is_null() { return f; }
    }
    let f = make_font(px, weight, face);
    if !f.is_null() {
        HFONT_CACHE.with(|m| { m.borrow_mut().insert(key, f); });
    }
    f
}

/// 复用一个测量 DC 量多行文本折行高度；相同 (字体句柄, 行宽, 文本) 直接命中结果缓存。
pub fn measure_text_height(font: HFONT, text: &str, max_w: i32) -> i32 {
    if font.is_null() || max_w <= 0 { return 0; }
    let key = (font as usize, max_w, hash_bytes(text.as_bytes()));
    if let Some(h) = MEASURE_H_CACHE.with(|m| m.borrow().get(&key).copied()) { return h; }
    unsafe {
        let mut dc = MEASURE_DC.with(|c| c.get());
        if dc.is_null() {
            dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() { return 0; }
            MEASURE_DC.with(|c| c.set(dc));
        }
        let old = SelectObject(dc, font);
        let mut rc = RECT { left: 0, top: 0, right: max_w, bottom: 0 };
        let wt = wide(text);
        DrawTextW(dc, wt.as_ptr(), -1, &mut rc, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX);
        SelectObject(dc, old);
        let h = (rc.bottom - rc.top).max(0);
        MEASURE_H_CACHE.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() >= 256 { m.clear(); }
            m.insert(key, h);
        });
        h
    }
}

/// GDI+ 字号相对 GDI 像素高度的换算比：取 1.0 让 GDI+ em 与 HFONT 像素高度一致，
/// 正文改用 Noto Sans SC Medium 的实心笔画 + 更大基准字号；宽度仍走同源测量。
const GP_EM_RATIO: f32 = 1.0;

#[repr(C)]
struct LogFontW {
    lfHeight: i32, lfWidth: i32, lfEscapement: i32, lfOrientation: i32, lfWeight: i32,
    lfItalic: u8, lfUnderline: u8, lfStrikeOut: u8, lfCharSet: u8, lfOutPrecision: u8,
    lfClipPrecision: u8, lfQuality: u8, lfPitchAndFamily: u8, lfFaceName: [u16; 32],
}

fn fnv1a_u16(s: &[u16]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &c in s { h ^= c as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

/// 返回 (GpFont 指针, 是否临时借用需调用方 GdipDeleteFont)。
pub(super) unsafe fn obtain_gp_font(hdc: *mut c_void, font: HFONT) -> (*mut c_void, bool) {
    if let Some(pf) = hfont_gp_get(font) { return (pf, false); }
    let mut lf = LogFontW {
        lfHeight: 0, lfWidth: 0, lfEscapement: 0, lfOrientation: 0, lfWeight: 0,
        lfItalic: 0, lfUnderline: 0, lfStrikeOut: 0, lfCharSet: 0, lfOutPrecision: 0,
        lfClipPrecision: 0, lfQuality: 0, lfPitchAndFamily: 0, lfFaceName: [0u16; 32],
    };
    let got = GetObjectW(font, std::mem::size_of::<LogFontW>() as i32, &mut lf as *mut LogFontW as *mut c_void);
    if got > 0 {
        let n = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
        let fname = &lf.lfFaceName[..n];
        let fhash = fnv1a_u16(fname);
        let style: i32 = if lf.lfWeight >= 550 { 1 } else { 0 };
        let key = (lf.lfHeight, style, fhash);
        if let Some(pf) = GP_FONT_CACHE.with(|m| m.borrow().get(&key).copied()) {
            if !pf.is_null() { hfont_gp_set(font, pf); return (pf, false); }
        }
        let fam = GP_FAMILY_CACHE.with(|m| {
            if let Some(&fc) = m.borrow().get(&fhash) { return fc; }
            let mut name_w: Vec<u16> = fname.to_vec();
            name_w.push(0);
            let mut fc: *mut c_void = std::ptr::null_mut();
            if GdipCreateFontFamilyFromName(name_w.as_ptr(), std::ptr::null_mut(), &mut fc) == 0 && !fc.is_null() {
                m.borrow_mut().insert(fhash, fc);
                return fc;
            }
            std::ptr::null_mut()
        });
        if !fam.is_null() {
            let em = ((-lf.lfHeight) as f32 * GP_EM_RATIO).max(6.0);
            let mut pf: *mut c_void = std::ptr::null_mut();
            if GdipCreateFont(fam, em, style, 2 /*UnitPixel*/, &mut pf) == 0 && !pf.is_null() {
                GP_FONT_CACHE.with(|m| m.borrow_mut().insert(key, pf));
                hfont_gp_set(font, pf);
                
                return (pf, false);
            }
        }
    }
    if hdc.is_null() { return (std::ptr::null_mut(), false); }
    let old = SelectObject(hdc, font);
    let mut pf: *mut c_void = std::ptr::null_mut();
    let ok = GdipCreateFontFromDC(hdc, &mut pf) == 0 && !pf.is_null();
    SelectObject(hdc, old);
    if ok { (pf, true) } else { (std::ptr::null_mut(), false) }
}

pub(super) fn clear_gp_font_caches() {
    super::text_cache::clear_hfont_gp_cache();
    let fonts: Vec<HFONT> = HFONT_CACHE.with(|m| m.borrow_mut().drain().map(|(_, f)| f).collect());
    for f in fonts { destroy_font(f); }
    MEASURE_H_CACHE.with(|m| m.borrow_mut().clear());
    let dc = MEASURE_DC.with(|c| c.replace(std::ptr::null_mut()));
    if !dc.is_null() { unsafe { DeleteDC(dc); } }
    GP_FONT_CACHE.with(|m| { for (_, f) in m.borrow_mut().drain() { if !f.is_null() { unsafe { GdipDeleteFont(f); } } } });
    GP_FAMILY_CACHE.with(|m| { for (_, f) in m.borrow_mut().drain() { if !f.is_null() { unsafe { GdipDeleteFontFamily(f); } } } });
}

