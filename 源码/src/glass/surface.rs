//! 玻璃圆角表面的图元绘制与精灵缓存调度：缓存未命中时走原 `render_surface_g` 原函数光栅化一次，
//! 命中时用预乘 SourceOver 贴图；不在主玻璃画布上下文时完全回退原 GDI+ 直绘路径。
use core::ffi::c_void;
use core::ptr::null_mut;
use crate::glass::argb_alpha;
use crate::theme::{cached_gp_brush, cached_gp_pen, cached_round_path, is_dark_mode, lerp_color, pooled_round_draw};
use crate::win32::{GdipDrawArc, GdipDrawLine, GpRectF, GP_CUR, RECT};
use super::material::{auto_glass_kind, cached_gradient_brush, derived_border, mat, GlassKind};
#[allow(clippy::too_many_arguments)] // 绘制内沿线的统一签名：几何 + 颜色/强度
unsafe fn draw_rim(g: *mut c_void, x: f32, y: f32, w: f32, h: f32, r: f32, inset: f32, color: u32, alpha: u8, top: bool) {
    if alpha == 0 || w <= inset * 2.0 + 2.0 || h <= inset * 2.0 + 2.0 { return; }
    let pen = cached_gp_pen(argb_alpha(color, alpha), 1.0, false);
    let r = r.max(0.0).min(w / 2.0).min(h / 2.0);
    let d = (r - inset).max(0.0) * 2.0;
    let x0 = x + inset;
    let y0 = y + inset;
    let x1 = x + w - inset;
    let y1 = y + h - inset;
    if top {
        if d > 0.5 {
            GdipDrawArc(g, pen, x0, y0, d, d, 180.0, 90.0);
            GdipDrawArc(g, pen, x1 - d, y0, d, d, 270.0, 90.0);
            GdipDrawLine(g, pen, x0 + r, y0, x1 - r, y0);
        } else {
            GdipDrawLine(g, pen, x0, y0, x1, y0);
        }
    } else if d > 0.5 {
        GdipDrawArc(g, pen, x0, y1 - d, d, d, 90.0, 90.0);
        GdipDrawArc(g, pen, x1 - d, y1 - d, d, d, 0.0, 90.0);
        GdipDrawLine(g, pen, x0 + r, y1, x1 - r, y1);
    } else {
        GdipDrawLine(g, pen, x0, y1, x1, y1);
    }
}

/// 绘制一块玻璃表面（整数矩形版；要求 GP_CUR 非空且 glass_draw_on）。`fa` 为调用方强制指定的底透明度。
pub fn draw_glass_surface(rc: &RECT, radius: i32, fill: u32, border: Option<u32>, kind: GlassKind, fa: Option<u8>) {
    let kind = if kind == GlassKind::Auto { auto_glass_kind(rc, radius, fill, border, fa) } else { kind };
    draw_glass_surface_f(
        rc.left as f32,
        rc.top as f32,
        (rc.right - rc.left) as f32,
        (rc.bottom - rc.top) as f32,
        radius as f32,
        fill,
        border,
        kind,
        fa,
    );
}

/// 浮点矩形版：弹簧开关圆钮等带亚像素位移的控件用，避免整数取整造成抖动。
#[allow(clippy::too_many_arguments)] // 绘制统一签名：几何 + 语义颜色/角色
fn render_surface_g(g: *mut c_void, x0: f32, y0: f32, w0: f32, h0: f32, radius: f32, fill: u32, border: Option<u32>, kind: GlassKind, fa: Option<u8>) {
    let dark = is_dark_mode();

    let m = mat(kind, fill, dark);
    let a = fa.unwrap_or(m.a);
    let sc = (radius / 11.0).clamp(0.85, 1.9);
    let (bcol, ba) = match border {
        Some(b) => (b, m.border_a),
        None => derived_border(kind, fill, dark, &m),
    };
    let inset = if ba > 0 { 0.5 } else { 0.0 };
    let x = x0 + inset;
    let y = y0 + inset;
    let w = w0 - inset * 2.0;
    let h = h0 - inset * 2.0;
    let r = (radius - inset).max(0.0).min(w / 2.0).min(h / 2.0);
    unsafe {
        // 1) 外投影：让表面浮在模糊背景上（强调色按钮用主色暗调投影，形成彩色光晕）
        if m.shadow > 0 && h >= 12.0 {
            let shc = if m.tint_shadow { lerp_color(fill, 0x000000, 0.25) } else { 0x000000 };
            let dy = m.dy * sc;
            let grow = m.grow * sc;
            pooled_round_draw(g, x - grow, y + dy, w + grow * 2.0, h + grow * 2.0, r + grow, cached_gp_brush(argb_alpha(shc, m.shadow)), null_mut());
            if m.shadow >= 24 && h >= 24.0 {
                let ext = grow + sc;
                pooled_round_draw(g, x - ext, y + dy * 1.9, w + ext * 2.0, h + ext * 2.0, r + ext, cached_gp_brush(argb_alpha(shc, (m.shadow as f32 * 0.42) as u8)), null_mut());
            }
        }
        // 2) 底填充 + 3) 镜面渐变 + 5) 发丝边框共用同一条已缓存圆角路径（几何与逐次绘制结果完全一致）
        let gpath = cached_round_path(x, y, w, h, r);
        if !gpath.is_null() {
            crate::win32::GdipFillPath(g, cached_gp_brush(argb_alpha(fill, a)), gpath);
        } else {
            pooled_round_draw(g, x, y, w, h, r, cached_gp_brush(argb_alpha(fill, a)), null_mut());
        }
        // 3) 顶部镜面渐变高光：白→透明，沿高度方向衰减（渐变画刷按几何与颜色缓存复用）
        if m.gloss > 0 && w > 6.0 && h > 6.0 {
            let gh = (h * m.gh).clamp(4.0, h);
            let top = argb_alpha(0xFFFFFF, m.gloss);
            let bot = top & 0x00FF_FFFF;
            let rf = GpRectF { x, y, w, h: gh };
            let br = cached_gradient_brush(&rf, top, bot);
            if !br.is_null() {
                if !gpath.is_null() { crate::win32::GdipFillPath(g, br, gpath); }
                else { pooled_round_draw(g, x, y, w, h, r, br, null_mut()); }
            }
        }
        // 4) 内沿折射：顶部亮边（受光）+ 底部暗边（透镜厚度）
        let rim_in = (1.0 * sc).clamp(1.0, 1.8);
        if m.rim_lo > 0 {
            let lo_col = if m.tint_shadow { lerp_color(fill, 0x000000, 0.5) } else { 0x000000 };
            draw_rim(g, x, y, w, h, r, rim_in, lo_col, m.rim_lo, false);
        }
        if m.rim_hi > 0 { draw_rim(g, x, y, w, h, r, rim_in, 0xFFFFFF, m.rim_hi, true); }
        // 5) 发丝边框
        if ba > 0 {
            let pen = cached_gp_pen(argb_alpha(bcol, ba), 1.0, false);
            if !gpath.is_null() { crate::win32::GdipDrawPath(g, pen, gpath); }
            else { pooled_round_draw(g, x, y, w, h, r, null_mut(), pen); }
        }
    }
}


/// 浮点矩形版：弹簧开关圆钮等带亚像素位移的控件用；主画布下优先复用玻璃精灵贴图。
#[allow(clippy::too_many_arguments)]
pub fn draw_glass_surface_f(x0: f32, y0: f32, w0: f32, h0: f32, radius: f32, fill: u32, border: Option<u32>, kind: GlassKind, fa: Option<u8>) {
    let kind = if kind == GlassKind::Auto { GlassKind::Control } else { kind };
    if w0 <= 0.5 || h0 <= 0.5 { return; }
    if super::sprite_cache::surface_cache_active() {
        let (key, ox, oy, pw, ph) = super::sprite_cache::surface_key_hashable(
            x0, y0, w0, h0, radius, fill, border, kind as u8, fa,
            is_dark_mode(), crate::theme::glass_opacity(), crate::theme::C_ACCENT(),
        );
        let sp = super::sprite_cache::get_or_build_surface(key, pw, ph, |sg| {
            render_surface_g(sg, x0 - ox as f32, y0 - oy as f32, w0, h0, radius, fill, border, kind, fa);
        });
        if let Some(sp) = sp {
            super::sprite_cache::blit_sprite(&sp, ox, oy);
            return;
        }
    }
    let g = GP_CUR.with(|c| c.get());
    if g.is_null() { return; }
    render_surface_g(g, x0, y0, w0, h0, radius, fill, border, kind, fa);
}