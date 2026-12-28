#![allow(clippy::missing_safety_doc)] // FFI/Windows 指针入口，调用前提由调用约定与函数注释约束
use core::ffi::c_void;
use crate::consts::PS_SOLID;
use crate::win32::{CreatePen, CreateSolidBrush, DeleteObject, FillRect, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeletePen, GdipDrawLine, GdipResetClip, GdipSetClipRect, GdipSetPenEndCap, GdipSetPenLineJoin, GdipSetPenStartCap, GP_CUR, HBRUSH, HDC, HPEN, LineTo, MoveToEx, RECT, SelectObject};
use super::graphics::pooled_round_draw;
use super::text::{GDI_BRUSH_CACHE, GDI_PEN_CACHE, GP_BRUSH_CACHE, GP_PEN_CACHE};

/// 释放当前线程的 GDI/GDI+ 绘制对象缓存；隐藏/最小化到托盘时调用，显示后按需重建。
pub fn clear_theme_caches() {
    crate::glass::clear_material_caches();
    super::text::release_measure_gfx();
    super::graphics::clear_graphics_caches();
    super::font_cache::clear_gp_font_caches();
    GDI_BRUSH_CACHE.with(|m| {
        for (_, b) in m.borrow_mut().drain() { if !b.is_null() { unsafe { DeleteObject(b); } } }
    });
    GDI_PEN_CACHE.with(|m| {
        for (_, p) in m.borrow_mut().drain() { if !p.is_null() { unsafe { DeleteObject(p); } } }
    });
    GP_BRUSH_CACHE.with(|m| {
        for (_, b) in m.borrow_mut().drain() { if !b.is_null() { unsafe { GdipDeleteBrush(b); } } }
    });
    GP_PEN_CACHE.with(|m| {
        for (_, p) in m.borrow_mut().drain() { if !p.is_null() { unsafe { GdipDeletePen(p); } } }
    });
    super::text_cache::clear_text_caches();
    crate::glass::clear_layer_cache();
}

pub fn cached_brush(color: u32) -> HBRUSH {
    GDI_BRUSH_CACHE.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(&b) = m.get(&color) {
            b
        } else {
            let b = unsafe { CreateSolidBrush(color) };
            m.insert(color, b);
            b
        }
    })
}

pub fn cached_pen(color: u32, width: i32) -> HPEN {
    let w = width.max(1);
    GDI_PEN_CACHE.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(&p) = m.get(&(color, w)) {
            p
        } else {
            let p = unsafe { CreatePen(PS_SOLID, w, color) };
            m.insert((color, w), p);
            p
        }
    })
}


#[inline]
pub fn to_argb(c: u32) -> u32 {
    let r = c & 0xFF;
    let g = (c >> 8) & 0xFF;
    let b = (c >> 16) & 0xFF;
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

pub fn cached_gp_brush(argb: u32) -> *mut c_void {
    GP_BRUSH_CACHE.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(&b) = m.get(&argb) { return b; }
        let mut b: *mut c_void = std::ptr::null_mut();
        unsafe { GdipCreateSolidFill(argb, &mut b); }
        m.insert(argb, b);
        b
    })
}

pub fn cached_gp_pen(argb: u32, width: f32, round_cap: bool) -> *mut c_void {
    GP_PEN_CACHE.with(|m| {
        let mut m = m.borrow_mut();
        let key = (argb, width.to_bits(), round_cap);
        if let Some(&p) = m.get(&key) { return p; }
        let mut p: *mut c_void = std::ptr::null_mut();
        unsafe {
            GdipCreatePen1(argb, width, 2 /*UnitPixel*/, &mut p);
            if !p.is_null() {
                if round_cap {
                    GdipSetPenStartCap(p, 2); // LineCapRound
                    GdipSetPenEndCap(p, 2);
                }
                GdipSetPenLineJoin(p, 2); // LineJoinRound
            }
        }
        m.insert(key, p);
        p
    })
}


pub fn line_f(hdc: HDC, x1: f32, y1: f32, x2: f32, y2: f32, color: u32, width: f32) {
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() {
        unsafe {
            let pen = cached_gp_pen(to_argb(color), width.max(0.6), width >= 1.8);
            GdipDrawLine(g, pen, x1, y1, x2, y2);
        }
        return;
    }
    line(hdc, x1.round() as i32, y1.round() as i32, x2.round() as i32, y2.round() as i32, color, width.round() as i32);
}

pub fn fill_rect_color(hdc: HDC, rc: &RECT, color: u32) {
    // GDI+ 上下文下走 GDI+ 填充，保证在预乘 ARGB 画布上 alpha 正确（GDI FillRect 会把 alpha 清零）
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() {
        let w = (rc.right - rc.left) as f32;
        let h = (rc.bottom - rc.top) as f32;
        if w <= 0.0 || h <= 0.0 { return; }
        if crate::glass::sprite_cache::surface_cache_active()
            && crate::glass::fill_rect_solid_fast(rc.left as f32, rc.top as f32, w, h, to_argb(color))
        {
            return;
        }
        unsafe { pooled_round_draw(g, rc.left as f32, rc.top as f32, w, h, 0.0, cached_gp_brush(to_argb(color)), std::ptr::null_mut()); }
        return;
    }
    unsafe {
        let br = cached_brush(color);
        FillRect(hdc, rc, br);
    }
}

/// 画一条线：在 GDI+ 上下文内走抗锯齿 GpPen（缓存复用），否则走 GDI cached_pen
pub fn line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: u32, w: i32) {
    let g = GP_CUR.with(|c| c.get());
    unsafe {
        if !g.is_null() {
            GdipDrawLine(g, cached_gp_pen(to_argb(color), w.max(1) as f32, false), x1 as f32, y1 as f32, x2 as f32, y2 as f32);
        } else {
            let pen = cached_pen(color, w.max(1));
            let op = SelectObject(hdc, pen);
            MoveToEx(hdc, x1, y1, std::ptr::null_mut());
            LineTo(hdc, x2, y2);
            SelectObject(hdc, op);
        }
    }
}

/// 同步设置 GDI+ 绘制裁剪区（round_box/line/预乘文字走 GDI+，不受 GDI SaveDC/IntersectClipRect 约束）
pub fn gp_clip_set(rc: &RECT) {
    crate::glass::sprite_cache::set_surface_clip(Some(rc));
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() {
        unsafe { GdipSetClipRect(g, rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, 0); }
    }
}

pub fn gp_clip_reset() {
    crate::glass::sprite_cache::set_surface_clip(None);
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() { unsafe { GdipResetClip(g); } }
}
