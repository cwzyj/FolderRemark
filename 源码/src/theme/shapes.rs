use crate::consts::C_WHITE;
use crate::glass::sprite_cache::{blit_sprite, get_or_build_surface, surface_cache_active, surface_key_hashable};
use crate::glass::{argb_alpha, draw_glass_surface, draw_glass_surface_f, glass_draw_on, glass_layer_alpha, glass_sidebar_alpha, auto_glass_kind, GlassKind};
use crate::theme::{C_ACCENT, C_SWITCH_OFF, cached_brush, cached_gp_brush, cached_gp_pen, cached_pen, cref, is_dark_mode, line, pooled_round_draw, to_argb};
use crate::win32::{GP_CUR, HDC, RECT, RoundRect, SelectObject};

pub fn round_box(hdc: HDC, rc: &RECT, radius: i32, fill: u32, border: Option<u32>) {
    round_box_fa(hdc, rc, radius, fill, border, None);
}

/// 按玻璃表面角色绘制圆角矩形（非玻璃模式/无 GDI+ 上下文时与 `round_box` 完全一致）。
pub fn round_box_g(hdc: HDC, rc: &RECT, radius: i32, fill: u32, border: Option<u32>, kind: GlassKind) {
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() && glass_draw_on() {
        draw_glass_surface(rc, radius, fill, border, kind, None);
        return;
    }
    round_box_fa(hdc, rc, radius, fill, border, None);
}

/// 同 `round_box`，但可显式指定玻璃模式下的填充 alpha（如实色主按钮、悬浮深色提示条用 248+，保证白字对比）。
pub fn round_box_fa(hdc: HDC, rc: &RECT, radius: i32, fill: u32, border: Option<u32>, glass_fa: Option<u8>) {
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() {
        unsafe {
            if glass_draw_on() {
                // 玻璃模式：统一进材质层（默认按语义/几何自动分角色，显式角色由 round_box_g 传入）
                let kind = auto_glass_kind(rc, radius, fill, border, glass_fa);
                draw_glass_surface(rc, radius, fill, border, kind, glass_fa);
                return;
            }
            let inset = if border.is_some() { 0.5 } else { 0.0 };
            let x = rc.left as f32 + inset;
            let y = rc.top as f32 + inset;
            let w = (rc.right - rc.left) as f32 - inset * 2.0;
            let h = (rc.bottom - rc.top) as f32 - inset * 2.0;
            if w <= 0.5 || h <= 0.5 { return; }
            let rr = (radius as f32 - inset).max(0.0);
            if surface_cache_active() {
                // 不透明模式表面同样按规格缓存精灵，避免每帧重复 CPU 路径光栅化
                let (key, ox, oy, pw, ph) = surface_key_hashable(x, y, w, h, rr, fill, border, 255, None, false, 0, 0);
                if let Some(sp) = get_or_build_surface(key, pw, ph, |sg| {
                    let br = cached_gp_brush(argb_alpha(fill, 255));
                    let pn = match border { Some(bc) => cached_gp_pen(argb_alpha(bc, 255), 1.0, false), None => std::ptr::null_mut() };
                    pooled_round_draw(sg, x - ox as f32, y - oy as f32, w, h, rr, br, pn);
                }) {
                    blit_sprite(&sp, ox, oy);
                    return;
                }
            }
            let br = cached_gp_brush(argb_alpha(fill, 255));
            let pn = match border { Some(bc) => cached_gp_pen(argb_alpha(bc, 255), 1.0, false), None => std::ptr::null_mut() };
            pooled_round_draw(g, x, y, w, h, rr, br, pn);
            return;
        }
    }
    unsafe {
        let br = cached_brush(fill);
        let pen = cached_pen(border.unwrap_or(fill), 1);
        let ob = SelectObject(hdc, br);
        let op = SelectObject(hdc, pen);
        RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius * 2, radius * 2);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
    }
}
pub fn round_box_ring(hdc: HDC, rc: &RECT, radius: i32, fill: u32, ring: u32, ring_w: i32) {
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() {
        unsafe {
            let rw = ring_w.max(1) as f32;
            let inset = rw / 2.0;
            let x = rc.left as f32 + inset;
            let y = rc.top as f32 + inset;
            let w = (rc.right - rc.left) as f32 - inset * 2.0;
            let h = (rc.bottom - rc.top) as f32 - inset * 2.0;
            if w <= 0.5 || h <= 0.5 { return; }
            // 玻璃下镂空圆环的底色要与所在层同透明度：侧栏图标贴合侧栏 alpha，其余用低实度轻层
            let (fa, ra) = if glass_draw_on() {
                (if fill == crate::theme::C_SIDEBAR_BG() { glass_sidebar_alpha() } else { glass_layer_alpha(128, 198) }, 228u8)
            } else { (255u8, 255u8) };
            pooled_round_draw(g, x, y, w, h, (radius as f32 - inset).max(0.0), cached_gp_brush(argb_alpha(fill, fa)), cached_gp_pen(argb_alpha(ring, ra), rw, false));
            return;
        }
    }
    round_box(hdc, rc, radius, ring, None);
    let w = ring_w.max(1);
    let inner = RECT { left: rc.left + w, top: rc.top + w, right: rc.right - w, bottom: rc.bottom - w };
    if inner.right > inner.left && inner.bottom > inner.top {
        round_box(hdc, &inner, (radius - w).max(1), fill, None);
    }
}


/// 纯 GDI 弹簧开关：颜色插值 + 圆钮滑移拉伸（不引第三方框架，16ms 定时器推进）
pub fn draw_switch_pos(hdc: HDC, x: i32, y: i32, w: i32, h: i32, pos: f32, vel: f32) {
    let rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
    let track = lerp_color(C_SWITCH_OFF(), C_ACCENT(), pos.clamp(0.0, 1.0));
    round_box_g(hdc, &rc, h / 2, track, None, GlassKind::Track);
    let pad_f = (2.0 * h as f32 / 22.0).max(1.0);
    let d_f = (h as f32 - pad_f * 2.0).max(4.0);
    let travel = (w as f32 - pad_f * 2.0 - d_f).max(0.0);
    let cx_f = x as f32 + pad_f + d_f / 2.0 + travel * pos;
    // vel 单位为「比例/秒」：按真实速度计算拉伸，避免整数像素跳动毛刺
    let stretch_f = (vel.abs() * h as f32 * 0.015).min(h as f32 * 0.36);
    let kw_f = d_f + stretch_f;
    // 参考 DawnUI 拉伸开关：朝运动方向的前缘先走、尾缘滞后，圆钮略微偏向运动方向
    let dir = if vel > 0.0001 { 1.0 } else if vel < -0.0001 { -1.0 } else { 0.0 };
    let bias = dir * stretch_f * 0.18;
    let mut kx_f = cx_f - kw_f / 2.0 + bias;
    kx_f = kx_f.max(x as f32 + pad_f).min(x as f32 + w as f32 - pad_f - kw_f);
    let ky_f = y as f32 + pad_f;
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() {
        unsafe {
            let dark = is_dark_mode();
            let knob_c = if dark { cref(0xF3F4F6) } else { C_WHITE };
            // 细描边 + 圆角药丸（移动中自然拉长），给圆钮一点柔和层次而不是纯白贴片
            let ring_c = if dark { cref(0x4A5060) } else { cref(0xE3E7EF) };
            if glass_draw_on() {
                // 玻璃模式：圆钮也吃材质（近实色 + 顶部高光 + 投影），弹簧拉伸保持浮点位置不抖
                draw_glass_surface_f(kx_f, ky_f, kw_f, d_f, d_f * 0.5, knob_c, Some(ring_c), GlassKind::Knob, None);
                return;
            }
            pooled_round_draw(g, kx_f, ky_f, kw_f, d_f, d_f * 0.5, cached_gp_brush(to_argb(knob_c)), cached_gp_pen(to_argb(ring_c), 0.8, false));
            return;
        }
    }
    let kw = kw_f.round() as i32;
    let d = d_f.round() as i32;
    let kx = kx_f.round() as i32;
    let knob = RECT { left: kx, top: y + pad_f as i32, right: kx + kw, bottom: y + pad_f as i32 + d };
    round_box(hdc, &knob, d / 2, C_WHITE, None);
}

pub fn lerp_color(c1: u32, c2: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| -> u32 {
        let a = (c1 >> s) & 0xFF;
        let b = (c2 >> s) & 0xFF;
        (a as f32 + (b as f32 - a as f32) * t).round() as u32
    };
    ch(0) | (ch(8) << 8) | (ch(16) << 16)
}

pub fn draw_chevron(hdc: HDC, x: i32, cy: i32, dir: u8, color: u32, s: f32) {
    // dir: 0 右(›), 1 上(^)
    let lw = ((1.3 * s).round() as i32).max(1);
    if dir == 1 {
        line(hdc, x - 3, cy + 2, x, cy - 2, color, lw);
        line(hdc, x, cy - 2, x + 3, cy + 2, color, lw);
    } else {
        line(hdc, x - 2, cy - 4, x + 2, cy, color, lw);
        line(hdc, x + 2, cy, x - 2, cy + 4, color, lw);
    }
}



