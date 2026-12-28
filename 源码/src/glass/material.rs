//! 液态玻璃材质层：按控件角色分层绘制玻璃表面，而不是所有控件共用同一个透明度。
//!
//! 观感规则（参考 Apple Liquid Glass / Fluent Acrylic 控件层原则，在 Win32 GDI+ + DWM Acrylic 上落地）：
//! - 背景只叠薄主题色，通透交给 DWM 模糊；容器/面板较薄，按钮/胶囊更实，主操作接近实色——层级一眼可分；
//! - 每个表面 = 底色 + 顶部镜面渐变高光 + 顶部内沿亮边(折射) + 底部内沿暗边 + 外投影 + 发丝边框；
//! - 背景不透明度 25%→95% 对所有层按角色区间连续缩放，而非统一 clamp 到一个尺度。

use core::ffi::c_void;
use core::ptr::null_mut;
use crate::consts::{GLASS_OPACITY_MAX, GLASS_OPACITY_MIN};
use crate::glass::argb_alpha;
use crate::theme::{
    cached_gp_pen, glass_opacity, lerp_color,
    C_ACCENT, C_ACCENT_SOFT, C_BG, C_HOVER_LIGHT, C_INPUT_BG, C_NAV_ACTIVE_BG, C_NAV_HOVER,
    C_PILL_BG, C_PRESS_LIGHT, C_ROW_BG, C_ROW_HOVER, C_SECONDARY_HOVER,
};
use crate::win32::{
    GdipCreateLineBrushFromRectWithAngle, GdipDrawLine, GpRectF,
    GP_CUR, RECT,
};

/// 玻璃表面角色：同一个圆角矩形按语义选材质，状态（悬停/按下/选中）由调用方传入。
#[repr(usize)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GlassKind {
    Auto,
    Panel,
    PanelHover,
    Selected,
    Control,
    ControlHover,
    ControlPressed,
    Subtle,
    SubtleHover,
    Recessed,
    Accent,
    AccentSoft,
    Tinted,
    Solid,
    Knob,
    Track,
    Flat,
}

/// 当前不透明度在 25%..95% 区间的归一化位置（0..1）。
pub fn glass_layer_t() -> f32 {
    let span = (GLASS_OPACITY_MAX - GLASS_OPACITY_MIN).max(1) as f32;
    ((glass_opacity() as f32 - GLASS_OPACITY_MIN as f32) / span).clamp(0.0, 1.0)
}

/// 角色层透明度：低不透明度取 lo，高不透明度取 hi，中间线性插值。
pub fn glass_layer_alpha(lo: u8, hi: u8) -> u8 {
    (lo as f32 + (hi as f32 - lo as f32) * glass_layer_t()).round().clamp(0.0, 255.0) as u8
}

#[inline]
fn sat(c: u32) -> i32 {
    let r = (c & 0xFF) as i32;
    let g = ((c >> 8) & 0xFF) as i32;
    let b = ((c >> 16) & 0xFF) as i32;
    r.max(g).max(b) - r.min(g).min(b)
}

#[inline]
fn blueish(c: u32) -> bool {
    let r = (c & 0xFF) as i32;
    let g = ((c >> 8) & 0xFF) as i32;
    let b = ((c >> 16) & 0xFF) as i32;
    b > r + 4 && b >= g - 2
}

/// 未显式指定角色时的兼容映射：按填充色的语义/饱和度与几何尺寸归类。
pub fn auto_glass_kind(rc: &RECT, radius: i32, fill: u32, border: Option<u32>, fa: Option<u8>) -> GlassKind {
    if fa.is_some() {
        return if sat(fill) >= 44 { GlassKind::Accent } else { GlassKind::Solid };
    }
    if sat(fill) >= 44 { return GlassKind::Accent; }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w < 18 || h < 14 || radius <= 2 { return GlassKind::Flat; }
    if fill == C_NAV_ACTIVE_BG() { return GlassKind::Selected; }
    if fill == C_ACCENT_SOFT() { return GlassKind::AccentSoft; }
    if sat(fill) >= 7 {
        return if blueish(fill) {
            if border.is_some() { GlassKind::Selected } else { GlassKind::AccentSoft }
        } else {
            GlassKind::Tinted
        };
    }
    let hover_fill = fill == C_ROW_HOVER() || fill == C_HOVER_LIGHT() || fill == C_SECONDARY_HOVER() || fill == C_NAV_HOVER();
    // 面板 vs 按钮按「圆角相对高度」区分（尺寸已乘 DPI，不能用固定像素阈值）：矮/圆角占比大的是按钮/胶囊
    if radius * 4 <= h && h >= 36 { return if hover_fill { GlassKind::PanelHover } else { GlassKind::Panel }; }
    if fill == C_PRESS_LIGHT() { return GlassKind::ControlPressed; }
    if hover_fill { return GlassKind::ControlHover; }
    if radius * 2 >= h - 2 { return GlassKind::Subtle; }
    if fill == C_ROW_BG() || fill == C_INPUT_BG() { return GlassKind::Recessed; }
    if fill == C_BG() || fill == C_PILL_BG() { return GlassKind::Subtle; }
    GlassKind::Control
}

#[derive(Clone, Copy)]
pub(super) struct Mat {
    pub(super) a: u8, pub(super) gloss: u8, pub(super) gh: f32,
    pub(super) rim_hi: u8, pub(super) rim_lo: u8, pub(super) shadow: u8,
    pub(super) dy: f32, pub(super) grow: f32, pub(super) border_a: u8, pub(super) tint_shadow: bool,
}

pub(crate) const MAT_KINDS: [GlassKind; 17] = [
    GlassKind::Auto, GlassKind::Panel, GlassKind::PanelHover, GlassKind::Selected,
    GlassKind::Control, GlassKind::ControlHover, GlassKind::ControlPressed, GlassKind::Subtle,
    GlassKind::SubtleHover, GlassKind::Recessed, GlassKind::Accent, GlassKind::AccentSoft,
    GlassKind::Tinted, GlassKind::Solid, GlassKind::Knob, GlassKind::Track, GlassKind::Flat,
];

thread_local! {
    static MAT_BASE: std::cell::RefCell<Option<(bool, u32, [Mat; 17])>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn mat(kind: GlassKind, fill: u32, dark: bool) -> Mat {
    // 仅 Track / Flat 的透明度与高光随填充饱和度变化，其余 15 个角色只取决于 (dark, 全局玻璃不透明度)。
    if matches!(kind, GlassKind::Track | GlassKind::Flat) { return mat_uncached(kind, fill, dark); }
    let op = glass_opacity();
    MAT_BASE.with(|cell| {
        let mut g = cell.borrow_mut();
        let need_build = match g.as_ref() { Some((d, o, _)) => *d != dark || *o != op, None => true };
        if need_build {
            let base = core::array::from_fn(|i| mat_uncached(MAT_KINDS[i], 0, dark));
            *g = Some((dark, op, base));
        }
        g.as_ref().map(|t| t.2[kind as usize]).unwrap_or_else(|| mat_uncached(kind, fill, dark))
    })
}

// 角色材质公式表（亮/暗两套，下标 = GlassKind 判别值）：
// a_lo/a_hi=底透明度随玻璃不透明度区间的上下限，gloss/gh=顶部镜面高光强度与高度占比，
// rim_hi/rim_lo=内沿亮/暗边，shadow/dy/grow=外投影强度与偏移/扩散，border_a=发丝边框透明度，flat_a=Flat 高饱和实色底。
#[derive(Clone, Copy)]
pub(super) struct MatSpec {
    a_lo: u8, a_hi: u8, gloss: u8, gh: f32, rim_hi: u8, rim_lo: u8,
    shadow: u8, dy: f32, grow: f32, border_a: u8, flat_a: u8,
}

const MAT_LIGHT: [MatSpec; 17] = [
    MatSpec { a_lo: 196, a_hi: 236, gloss: 50, gh: 0.58, rim_hi: 190, rim_lo: 24, shadow: 18, dy: 1.5, grow: 0.0, border_a: 150, flat_a: 0 }, // Auto
    MatSpec { a_lo: 146, a_hi: 216, gloss: 38, gh: 0.55, rim_hi: 165, rim_lo: 24, shadow: 26, dy: 2.0, grow: 0.0, border_a: 120, flat_a: 0 }, // Panel
    MatSpec { a_lo: 162, a_hi: 226, gloss: 46, gh: 0.58, rim_hi: 185, rim_lo: 22, shadow: 34, dy: 2.0, grow: 0.0, border_a: 150, flat_a: 0 }, // PanelHover
    MatSpec { a_lo: 198, a_hi: 236, gloss: 40, gh: 0.55, rim_hi: 170, rim_lo: 18, shadow: 26, dy: 1.5, grow: 0.0, border_a: 130, flat_a: 0 }, // Selected
    MatSpec { a_lo: 196, a_hi: 236, gloss: 50, gh: 0.58, rim_hi: 190, rim_lo: 24, shadow: 18, dy: 1.5, grow: 0.0, border_a: 150, flat_a: 0 }, // Control
    MatSpec { a_lo: 214, a_hi: 246, gloss: 62, gh: 0.62, rim_hi: 220, rim_lo: 18, shadow: 26, dy: 1.5, grow: 0.0, border_a: 175, flat_a: 0 }, // ControlHover
    MatSpec { a_lo: 184, a_hi: 226, gloss: 24, gh: 0.42, rim_hi: 90, rim_lo: 34, shadow: 0, dy: 0.0, grow: 0.0, border_a: 150, flat_a: 0 }, // ControlPressed
    MatSpec { a_lo: 84, a_hi: 170, gloss: 16, gh: 0.55, rim_hi: 70, rim_lo: 0, shadow: 0, dy: 0.0, grow: 0.0, border_a: 90, flat_a: 0 }, // Subtle
    MatSpec { a_lo: 126, a_hi: 196, gloss: 30, gh: 0.58, rim_hi: 120, rim_lo: 0, shadow: 0, dy: 0.0, grow: 0.0, border_a: 110, flat_a: 0 }, // SubtleHover
    MatSpec { a_lo: 142, a_hi: 210, gloss: 0, gh: 0.0, rim_hi: 0, rim_lo: 40, shadow: 0, dy: 0.0, grow: 0.0, border_a: 120, flat_a: 0 }, // Recessed
    MatSpec { a_lo: 244, a_hi: 252, gloss: 74, gh: 0.52, rim_hi: 130, rim_lo: 46, shadow: 58, dy: 2.0, grow: 0.6, border_a: 120, flat_a: 0 }, // Accent
    MatSpec { a_lo: 196, a_hi: 236, gloss: 40, gh: 0.55, rim_hi: 155, rim_lo: 16, shadow: 18, dy: 1.5, grow: 0.0, border_a: 130, flat_a: 0 }, // AccentSoft
    MatSpec { a_lo: 196, a_hi: 234, gloss: 22, gh: 0.55, rim_hi: 120, rim_lo: 18, shadow: 10, dy: 1.0, grow: 0.0, border_a: 140, flat_a: 0 }, // Tinted
    MatSpec { a_lo: 255, a_hi: 255, gloss: 18, gh: 0.50, rim_hi: 110, rim_lo: 18, shadow: 0, dy: 0.0, grow: 0.0, border_a: 255, flat_a: 0 }, // Solid
    MatSpec { a_lo: 252, a_hi: 252, gloss: 70, gh: 0.55, rim_hi: 120, rim_lo: 30, shadow: 34, dy: 1.4, grow: 0.0, border_a: 200, flat_a: 0 }, // Knob
    MatSpec { a_lo: 150, a_hi: 212, gloss: 56, gh: 0.55, rim_hi: 120, rim_lo: 44, shadow: 28, dy: 1.5, grow: 0.0, border_a: 130, flat_a: 0 }, // Track
    MatSpec { a_lo: 110, a_hi: 185, gloss: 0, gh: 0.0, rim_hi: 0, rim_lo: 0, shadow: 0, dy: 0.0, grow: 0.0, border_a: 200, flat_a: 238 }, // Flat
];

const MAT_DARK: [MatSpec; 17] = [
    MatSpec { a_lo: 200, a_hi: 240, gloss: 36, gh: 0.58, rim_hi: 110, rim_lo: 44, shadow: 32, dy: 1.5, grow: 0.0, border_a: 150, flat_a: 0 }, // Auto
    MatSpec { a_lo: 160, a_hi: 224, gloss: 32, gh: 0.55, rim_hi: 95, rim_lo: 46, shadow: 46, dy: 2.0, grow: 0.0, border_a: 130, flat_a: 0 }, // Panel
    MatSpec { a_lo: 176, a_hi: 232, gloss: 38, gh: 0.58, rim_hi: 115, rim_lo: 42, shadow: 56, dy: 2.0, grow: 0.0, border_a: 160, flat_a: 0 }, // PanelHover
    MatSpec { a_lo: 200, a_hi: 238, gloss: 34, gh: 0.55, rim_hi: 115, rim_lo: 36, shadow: 42, dy: 1.5, grow: 0.0, border_a: 140, flat_a: 0 }, // Selected
    MatSpec { a_lo: 200, a_hi: 240, gloss: 36, gh: 0.58, rim_hi: 110, rim_lo: 44, shadow: 32, dy: 1.5, grow: 0.0, border_a: 150, flat_a: 0 }, // Control
    MatSpec { a_lo: 216, a_hi: 246, gloss: 46, gh: 0.62, rim_hi: 130, rim_lo: 36, shadow: 40, dy: 1.5, grow: 0.0, border_a: 180, flat_a: 0 }, // ControlHover
    MatSpec { a_lo: 186, a_hi: 228, gloss: 18, gh: 0.42, rim_hi: 70, rim_lo: 54, shadow: 0, dy: 0.0, grow: 0.0, border_a: 150, flat_a: 0 }, // ControlPressed
    MatSpec { a_lo: 100, a_hi: 176, gloss: 12, gh: 0.55, rim_hi: 50, rim_lo: 0, shadow: 0, dy: 0.0, grow: 0.0, border_a: 90, flat_a: 0 }, // Subtle
    MatSpec { a_lo: 140, a_hi: 202, gloss: 24, gh: 0.58, rim_hi: 80, rim_lo: 0, shadow: 0, dy: 0.0, grow: 0.0, border_a: 110, flat_a: 0 }, // SubtleHover
    MatSpec { a_lo: 150, a_hi: 214, gloss: 0, gh: 0.0, rim_hi: 0, rim_lo: 56, shadow: 0, dy: 0.0, grow: 0.0, border_a: 120, flat_a: 0 }, // Recessed
    MatSpec { a_lo: 244, a_hi: 252, gloss: 60, gh: 0.52, rim_hi: 90, rim_lo: 60, shadow: 70, dy: 2.0, grow: 0.6, border_a: 110, flat_a: 0 }, // Accent
    MatSpec { a_lo: 200, a_hi: 238, gloss: 30, gh: 0.55, rim_hi: 95, rim_lo: 36, shadow: 26, dy: 1.5, grow: 0.0, border_a: 130, flat_a: 0 }, // AccentSoft
    MatSpec { a_lo: 196, a_hi: 234, gloss: 18, gh: 0.55, rim_hi: 80, rim_lo: 36, shadow: 14, dy: 1.0, grow: 0.0, border_a: 140, flat_a: 0 }, // Tinted
    MatSpec { a_lo: 255, a_hi: 255, gloss: 14, gh: 0.50, rim_hi: 80, rim_lo: 30, shadow: 0, dy: 0.0, grow: 0.0, border_a: 255, flat_a: 0 }, // Solid
    MatSpec { a_lo: 252, a_hi: 252, gloss: 60, gh: 0.55, rim_hi: 90, rim_lo: 40, shadow: 52, dy: 1.4, grow: 0.0, border_a: 200, flat_a: 0 }, // Knob
    MatSpec { a_lo: 158, a_hi: 216, gloss: 44, gh: 0.55, rim_hi: 100, rim_lo: 56, shadow: 40, dy: 1.5, grow: 0.0, border_a: 130, flat_a: 0 }, // Track
    MatSpec { a_lo: 120, a_hi: 190, gloss: 0, gh: 0.0, rim_hi: 0, rim_lo: 0, shadow: 0, dy: 0.0, grow: 0.0, border_a: 200, flat_a: 236 }, // Flat
];

fn mat_uncached(kind: GlassKind, fill: u32, dark: bool) -> Mat {
    let l = glass_layer_alpha;
    let on = ((sat(fill) - 10) as f32 / 106.0).clamp(0.0, 1.0);
    let s = if dark { MAT_DARK[kind as usize] } else { MAT_LIGHT[kind as usize] };
    let base = l(s.a_lo, s.a_hi);
    let a = if kind == GlassKind::Track {
        (base as f32 + (248.0 - base as f32) * on).round() as u8
    } else if kind == GlassKind::Flat && sat(fill) >= 44 {
        s.flat_a
    } else {
        base
    };
    let (gloss, rim_hi, shadow) = if kind == GlassKind::Track {
        ((s.gloss as f32 * on) as u8, (s.rim_hi as f32 * on) as u8, (s.shadow as f32 * on) as u8)
    } else {
        (s.gloss, s.rim_hi, s.shadow)
    };
    Mat {
        a, gloss, gh: s.gh, rim_hi, rim_lo: s.rim_lo, shadow, dy: s.dy, grow: s.grow, border_a: s.border_a,
        tint_shadow: kind == GlassKind::Accent || (kind == GlassKind::Track && on > 0.45),
    }
}

/// 发丝边框规则（下标 = GlassKind）：mix: 0=无, 1=混白, 2=混强调色, 3=混黑, 4=主题中性色；t_l/t_d=混色比例；a_l/a_d=透明度。
#[derive(Clone, Copy)]
struct BorderRule { mix: u8, t_l: f32, t_d: f32, a_l: u8, a_d: u8 }

const BORDER_RULES: [BorderRule; 17] = [
    BorderRule { mix: 0, t_l: 0.0, t_d: 0.0, a_l: 0, a_d: 0 }, // Auto
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 36, a_d: 26 }, // Panel
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 36, a_d: 26 }, // PanelHover
    BorderRule { mix: 2, t_l: 0.42, t_d: 0.42, a_l: 120, a_d: 120 }, // Selected
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 46, a_d: 34 }, // Control
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 46, a_d: 34 }, // ControlHover
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 46, a_d: 34 }, // ControlPressed
    BorderRule { mix: 0, t_l: 0.0, t_d: 0.0, a_l: 0, a_d: 0 }, // Subtle
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 26, a_d: 26 }, // SubtleHover
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 46, a_d: 34 }, // Recessed
    BorderRule { mix: 1, t_l: 0.30, t_d: 0.30, a_l: 90, a_d: 70 }, // Accent
    BorderRule { mix: 2, t_l: 0.24, t_d: 0.24, a_l: 110, a_d: 110 }, // AccentSoft
    BorderRule { mix: 3, t_l: 0.12, t_d: 0.0, a_l: 70, a_d: 70 }, // Tinted
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 255, a_d: 255 }, // Solid
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 46, a_d: 34 }, // Knob
    BorderRule { mix: 4, t_l: 0.0, t_d: 0.0, a_l: 46, a_d: 34 }, // Track
    BorderRule { mix: 0, t_l: 0.0, t_d: 0.0, a_l: 0, a_d: 0 }, // Flat
];

pub(super) fn derived_border(kind: GlassKind, fill: u32, dark: bool, _m: &Mat) -> (u32, u8) {
    let r = BORDER_RULES[kind as usize];
    if r.mix == 0 { return (0, 0); }
    let t = if dark { r.t_d } else { r.t_l };
    let col = match r.mix {
        1 => lerp_color(fill, 0xFFFFFF, t),
        2 => lerp_color(fill, C_ACCENT(), t),
        3 => lerp_color(fill, 0x000000, t),
        _ => if dark { 0xFFFFFF } else { 0x1C1D28 },
    };
    (col, if dark { r.a_d } else { r.a_l })
}

thread_local! {
    static GRAD_BRUSH_CACHE: std::cell::RefCell<Vec<(u64, *mut c_void)>> = const { std::cell::RefCell::new(Vec::new()) };
}
const GRAD_SLOTS: usize = 1024; // 256 组 × 4 路

fn grad_key(rf: &GpRectF, top: u32, bot: u32) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in rf.x.to_bits().to_le_bytes().into_iter()
        .chain(rf.y.to_bits().to_le_bytes())
        .chain(rf.w.to_bits().to_le_bytes())
        .chain(rf.h.to_bits().to_le_bytes())
        .chain(top.to_le_bytes()).chain(bot.to_le_bytes()) {
        h ^= b as u64; h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

pub(super) fn cached_gradient_brush(rf: &GpRectF, top: u32, bot: u32) -> *mut c_void {
    let key = grad_key(rf, top, bot);
    let set = (((key >> 32) as usize) & 255) * 4;
    GRAD_BRUSH_CACHE.with(|c| {
        let mut v = c.borrow_mut();
        if v.len() != GRAD_SLOTS { v.clear(); v.resize(GRAD_SLOTS, (0, null_mut())); }
        for i in 0..4 {
            if v[set + i].0 == key && !v[set + i].1.is_null() { return v[set + i].1; }
        }
        let mut br: *mut c_void = null_mut();
        unsafe {
            if GdipCreateLineBrushFromRectWithAngle(rf, top, bot, 90.0, 1, 4, &mut br) != 0 || br.is_null() {
                return null_mut();
            }
        }
        let slot = (0..4).map(|i| set + i).find(|&i| v[i].1.is_null()).unwrap_or(set);
        if !v[slot].1.is_null() { unsafe { crate::win32::GdipDeleteBrush(v[slot].1); } }
        v[slot] = (key, br);
        br
    })
}

/// 释放玻璃材质层的渐变画刷与材质底表缓存（隐藏/最小化或换肤清理时调用）。
pub fn clear_material_caches() {
    super::sprite_cache::clear_surface_sprite_cache();
    MAT_BASE.with(|c| { *c.borrow_mut() = None; });
    GRAD_BRUSH_CACHE.with(|c| {
        for (_, b) in c.borrow_mut().drain(..) { if !b.is_null() { unsafe { crate::win32::GdipDeleteBrush(b); } } }
    });
}

/// 半透明发丝线（玻璃画布上的边缘受光/分隔线用，GDI+ 版，支持 alpha）。
pub fn glass_hairline(x1: f32, y1: f32, x2: f32, y2: f32, color: u32, alpha: u8, width: f32) {
    let g = GP_CUR.with(|c| c.get());
    if g.is_null() || alpha == 0 { return; }
    unsafe {
        GdipDrawLine(g, cached_gp_pen(argb_alpha(color, alpha), width.max(0.8), false), x1, y1, x2, y2);
    }
}