//! 新版主界面统一控件库：按钮、开关、步进器、键帽、标签胶囊、分组标题等全部走这里，
//! 页面只描述“是什么控件”，不各自重写配色与圆角。
use crate::stepper;
use crate::consts::{C_WHITE, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, SWITCH_H, SWITCH_W};
use crate::glass::GlassKind;
use crate::state::State;
use crate::stepper::StepperKind;
use crate::theme::{C_ACCENT, C_ACCENT_DARK, C_ACCENT_DARKER, C_ACCENT_SOFT, C_ACCENT_TEXT, C_BG, C_DANGER_BG, C_DANGER_TEXT, C_DIVIDER, C_FAINT, C_MUTED, C_NAV_ACTIVE_BG, C_PILL_BG, C_PRESS_LIGHT, C_ROW_BORDER, C_ROW_HOVER, C_SECONDARY_BORDER, C_SUCCESS_BG, C_SURFACE, C_TEXT2, C_TITLE, draw_switch_pos, lerp_color, line, round_box_g, text_in};
use crate::ui_types::{Btn, BtnKind};
use crate::win32::{HDC, RECT};
use crate::redesign::geom;

#[repr(usize)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillStyle { Primary = 0, Outline, AccentGhost, Ghost, Link, DangerGhost, TabActive, TabIdle, SegOn, SegOff, ChipOn, ChipIdle, Kbd }

type ColorFn = fn() -> u32;
fn c_white() -> u32 { C_WHITE }

/// 胶囊/按钮样式规则：颜色、材质角色与几何全部由这张表驱动（下标 = PillStyle 判别值），
/// 状态优先级统一为 pressed → hovered → normal，不再逐样式写 match。
struct PillRule {
    fill: ColorFn, fill_hover: Option<ColorFn>, fill_press: Option<ColorFn>,
    border: Option<ColorFn>, border_hover: Option<ColorFn>,
    text: ColorFn, text_hover: Option<ColorFn>,
    glass: GlassKind, glass_hover: Option<GlassKind>, glass_press: Option<GlassKind>,
    radius: f32, tiny: bool, only_hover: bool,
}

const PILL_RULES: [PillRule; 13] = [
    PillRule { fill: C_ACCENT, fill_hover: Some(C_ACCENT_DARK), fill_press: Some(C_ACCENT_DARKER), border: None, border_hover: None, text: c_white, text_hover: None, glass: GlassKind::Accent, glass_hover: None, glass_press: None, radius: 9.0, tiny: false, only_hover: false },
    PillRule { fill: C_SURFACE, fill_hover: Some(C_ROW_HOVER), fill_press: Some(C_PRESS_LIGHT), border: Some(C_ROW_BORDER), border_hover: Some(C_SECONDARY_BORDER), text: C_TEXT2, text_hover: Some(C_TITLE), glass: GlassKind::Control, glass_hover: Some(GlassKind::ControlHover), glass_press: Some(GlassKind::ControlPressed), radius: 9.0, tiny: false, only_hover: false },
    PillRule { fill: C_ACCENT_SOFT, fill_hover: Some(C_NAV_ACTIVE_BG), fill_press: None, border: None, border_hover: None, text: C_ACCENT_TEXT, text_hover: None, glass: GlassKind::AccentSoft, glass_hover: Some(GlassKind::Selected), glass_press: None, radius: 9.0, tiny: false, only_hover: false },
    PillRule { fill: C_ACCENT_SOFT, fill_hover: Some(C_NAV_ACTIVE_BG), fill_press: None, border: None, border_hover: None, text: C_ACCENT_TEXT, text_hover: None, glass: GlassKind::AccentSoft, glass_hover: Some(GlassKind::Selected), glass_press: None, radius: 9.0, tiny: false, only_hover: false },
    PillRule { fill: C_BG, fill_hover: None, fill_press: None, border: None, border_hover: None, text: C_ACCENT_TEXT, text_hover: Some(C_ACCENT_DARK), glass: GlassKind::SubtleHover, glass_hover: None, glass_press: None, radius: 7.0, tiny: false, only_hover: true },
    PillRule { fill: C_BG, fill_hover: Some(C_DANGER_BG), fill_press: None, border: None, border_hover: None, text: C_DANGER_TEXT, text_hover: None, glass: GlassKind::Tinted, glass_hover: None, glass_press: None, radius: 9.0, tiny: false, only_hover: true },
    PillRule { fill: C_NAV_ACTIVE_BG, fill_hover: None, fill_press: None, border: None, border_hover: None, text: C_ACCENT_TEXT, text_hover: None, glass: GlassKind::Selected, glass_hover: None, glass_press: None, radius: 9.0, tiny: false, only_hover: false },
    PillRule { fill: C_BG, fill_hover: Some(C_ROW_HOVER), fill_press: None, border: None, border_hover: None, text: C_MUTED, text_hover: Some(C_TEXT2), glass: GlassKind::Subtle, glass_hover: Some(GlassKind::SubtleHover), glass_press: None, radius: 9.0, tiny: false, only_hover: false },
    PillRule { fill: C_SURFACE, fill_hover: None, fill_press: None, border: Some(C_ROW_BORDER), border_hover: None, text: C_ACCENT_TEXT, text_hover: None, glass: GlassKind::Control, glass_hover: None, glass_press: None, radius: 9.0, tiny: false, only_hover: false },
    PillRule { fill: C_BG, fill_hover: Some(C_ROW_HOVER), fill_press: None, border: None, border_hover: None, text: C_MUTED, text_hover: Some(C_TEXT2), glass: GlassKind::Subtle, glass_hover: Some(GlassKind::SubtleHover), glass_press: None, radius: 9.0, tiny: false, only_hover: false },
    PillRule { fill: C_ACCENT_SOFT, fill_hover: None, fill_press: None, border: Some(C_ACCENT), border_hover: None, text: C_ACCENT_TEXT, text_hover: None, glass: GlassKind::AccentSoft, glass_hover: None, glass_press: None, radius: 9.0, tiny: true, only_hover: false },
    PillRule { fill: C_PILL_BG, fill_hover: Some(C_ROW_HOVER), fill_press: None, border: Some(C_ROW_BORDER), border_hover: None, text: C_TEXT2, text_hover: Some(C_TITLE), glass: GlassKind::Subtle, glass_hover: Some(GlassKind::ControlHover), glass_press: None, radius: 9.0, tiny: true, only_hover: false },
    PillRule { fill: C_SURFACE, fill_hover: None, fill_press: None, border: Some(C_ROW_BORDER), border_hover: None, text: C_TEXT2, text_hover: None, glass: GlassKind::Control, glass_hover: None, glass_press: None, radius: 7.0, tiny: true, only_hover: false },
];

#[inline]
fn pick_state(normal: Option<ColorFn>, hovered: bool) -> Option<u32> { if hovered { normal.map(|f| f()) } else { None } }

/// 统一胶囊/按钮绘制：高度由调用方 rect 决定，圆角由样式表定（键帽/链接 7，其余 9），文字统一居中不折行。
/// 玻璃模式下按样式/状态选液态玻璃材质角色（主按钮近实色带光晕、普通按钮更实带镜面高光、页签/幽灵更轻）。
pub fn draw_pill(st: &State, hdc: HDC, rc: RECT, label: &str, style: PillStyle, hovered: bool, pressed: bool) {
    let r = &PILL_RULES[style as usize];
    let fill = if pressed { r.fill_press.map(|f| f()) } else { None }
        .or_else(|| pick_state(r.fill_hover, hovered)).unwrap_or_else(|| (r.fill)());
    let border = pick_state(r.border_hover, hovered).or_else(|| r.border.map(|f| f()));
    let fg = pick_state(r.text_hover, hovered).unwrap_or_else(|| (r.text)());
    let kind = if pressed { r.glass_press } else { None }
        .or(if hovered { r.glass_hover } else { None }).unwrap_or(r.glass);
    let rad = st.px(r.radius);
    if !r.only_hover || hovered {
        round_box_g(hdc, &rc, rad, fill, border, kind);
    }
    let font = if r.tiny { st.font_tiny } else { st.font_btn_sm };
    let mut rt = rc;
    text_in(hdc, label, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, font, fg);
}

/// 普通开关绘制：读取弹簧动画位置，未注册动画的开关按当前布尔值静态显示。
pub fn draw_switch_state(st: &State, hdc: HDC, id: u32, x: i32, y: i32, on: bool) {
    let w = st.px(SWITCH_W);
    let h = st.px(SWITCH_H);
    let (pos, vel) = st.switch_visual(id, on);
    draw_switch_pos(hdc, x, y, w, h, pos, vel);
}

pub fn draw_info(st: &State, hdc: HDC, rc: RECT, hovered: bool) {
    let fill = if hovered { C_ACCENT_SOFT() } else { C_SURFACE() };
    let bd = if hovered { C_ACCENT() } else { C_ROW_BORDER() };
    round_box_g(hdc, &rc, rc.bottom - rc.top, fill, Some(bd), if hovered { GlassKind::AccentSoft } else { GlassKind::Control });
    let mut rt = rc;
    rt.top -= st.px(1.0);
    text_in(hdc, "i", &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, if hovered { C_ACCENT_TEXT() } else { C_MUTED() });
}

/// 分组标题：左侧 6px 强调圆点（外圈柔光）+ 标题，返回标题文字右缘方便放说明/信息按钮。
pub fn draw_group_title(st: &State, hdc: HDC, x: i32, cy: i32, title: &str) -> i32 {
    let s = st.scale;
    let d = (6.0 * s).round().max(3.0) as i32;
    let halo = (11.0 * s).round().max(5.0) as i32;
    let halo_c = lerp_color(C_ACCENT_SOFT(), C_BG(), 0.35);
    let hrc = RECT { left: x, top: cy - halo / 2, right: x + halo, bottom: cy + halo / 2 };
    round_box_g(hdc, &hrc, halo / 2, halo_c, None, GlassKind::Flat);
    let drc = RECT { left: x + (halo - d) / 2, top: cy - d / 2, right: x + (halo + d) / 2, bottom: cy + d / 2 };
    round_box_g(hdc, &drc, d / 2, C_ACCENT(), None, GlassKind::Flat);
    let tx = x + halo + st.px(7.0);
    let mut rt = RECT { left: tx, top: cy - st.px(12.0), right: tx + st.px(360.0), bottom: cy + st.px(12.0) };
    text_in(hdc, title, &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, C_TITLE());
    tx + geom::text_w(st, title, 12.5)
}

pub fn draw_group_meta(st: &State, hdc: HDC, right: i32, cy: i32, meta: &str) {
    let mut rt = RECT { left: right - st.px(300.0), top: cy - st.px(10.0), right, bottom: cy + st.px(10.0) };
    text_in(hdc, meta, &mut rt, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
}

pub fn draw_divider(st: &State, hdc: HDC, x1: i32, x2: i32, y: i32) {
    let inset = st.px(2.0);
    line(hdc, x1 + inset, y, x2 - inset, y, C_DIVIDER(), 1);
}

/// 行标签唯一绘制入口（与 `geom::row_label_band` / `geom::info_btn` 配套）：
/// 所有设置/列表行的主标签都在给定文字带内左对齐、垂直居中；禁用行用 `dim=0.45` 变淡。
/// `band_top/band_h` 必须来自布局的同一文字带（普通行占满行高，步进器行取顶部 28px），
/// 禁止页面自行拼 `bottom = top + 高度` 或二次乘 DPI（会中心下移贴到分隔线）。
#[allow(clippy::too_many_arguments)] // 标签绘制统一签名，参数均为几何/文本样式标量
pub fn draw_row_label(st: &State, hdc: HDC, x: i32, band_top: i32, band_h: i32, right: i32, label: &str, dim: f32) {
    let mut rt = RECT { left: x, top: band_top, right: right.max(x + 1), bottom: band_top + band_h };
    let col = if dim >= 0.999 { C_TITLE() } else { lerp_color(C_TITLE(), C_FAINT(), 1.0 - dim) };
    text_in(hdc, label, &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_label, col);
}

/// 统一连体步进器 + 下方量程滑轨：所有 StepperKind 共用同一绘制，
/// 只读取 `stepper::push` 注册的三段按钮与滑轨几何。
pub fn draw_steppers(st: &State, hdc: HDC) {
    // 单趟建立「StepperKind 下标 × (minus, val, plus, track)」槽位表（首命中保持 iter().find 语义），替代每帧 28 次线性 find
    let mut slots: [Option<&Btn>; 28] = [None; 28];
    for b in &st.buttons {
        for (k, kind) in StepperKind::ALL.iter().enumerate() {
            let ids = kind.ids();
            let cand = [(b.id == ids.minus && b.kind != BtnKind::Slider), b.id == ids.val, b.id == ids.plus, b.id == ids.track];
            for p in 0..4 { if cand[p] && slots[k * 4 + p].is_none() { slots[k * 4 + p] = Some(b); } }
        }
    }
    for kind in StepperKind::ALL {
        let ids = kind.ids();
        let Some(minus) = slots[kind as usize * 4] else { continue; };
        if !minus.visible { continue; }
        let Some(plus) = slots[kind as usize * 4 + 2] else { continue; };
        let Some(val) = slots[kind as usize * 4 + 1] else { continue; };
        let top = RECT { left: minus.x, top: minus.y, right: plus.x + plus.w, bottom: minus.y + minus.h };
        let enabled = kind.is_enabled(st);
        let dim = if enabled { 1.0 } else { 0.45 };
        let bg = lerp_color(C_SURFACE(), C_BG(), 1.0 - dim);
        let fg = lerp_color(C_TITLE(), C_FAINT(), 1.0 - dim);
        let fg2 = lerp_color(C_MUTED(), C_FAINT(), 1.0 - dim);
        round_box_g(hdc, &top, st.px(9.0), bg, Some(C_ROW_BORDER()), if enabled { GlassKind::Control } else { GlassKind::Subtle });
        let hov = |id: u32| geom::hovered_id(st, id);
        if hov(ids.minus) { round_box_g(hdc, &geom::rect(minus.x + 1, minus.y + 1, minus.w - 2, minus.h - 2), st.px(7.0), C_ROW_HOVER(), None, GlassKind::ControlHover); }
        if hov(ids.val) { round_box_g(hdc, &geom::rect(val.x + 1, val.y + 1, val.w - 2, val.h - 2), st.px(2.0), C_ROW_HOVER(), None, GlassKind::SubtleHover); }
        if hov(ids.plus) { round_box_g(hdc, &geom::rect(plus.x + 1, plus.y + 1, plus.w - 2, plus.h - 2), st.px(7.0), C_ROW_HOVER(), None, GlassKind::ControlHover); }
        for sx in [minus.x + minus.w, plus.x] {
            line(hdc, sx, top.top + st.px(5.0), sx, top.bottom - st.px(5.0), C_ROW_BORDER(), 1);
        }
        let mut rm = clone_rect(minus);
        text_in(hdc, "−", &mut rm, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_label, fg2);
        let mut rp = clone_rect(plus);
        text_in(hdc, "+", &mut rp, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_label, fg2);
        let v = kind.value(st).clamp(kind.range().0, kind.range().1);
        let txt = kind.display(v);
        let mut rv = clone_rect(val);
        text_in(hdc, &txt, &mut rv, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, fg);
        // 量程滑轨
        let Some(track_btn) = slots[kind as usize * 4 + 3] else { continue; };
        let track = RECT { left: track_btn.x, top: track_btn.y, right: track_btn.x + track_btn.w, bottom: track_btn.y + track_btn.h };
        draw_track(st, hdc, kind, &track, enabled);
    }
}

fn clone_rect(b: &Btn) -> RECT { RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h } }

fn draw_track(st: &State, hdc: HDC, kind: StepperKind, track: &RECT, enabled: bool) {
    let g = stepper::track_geom(track, st.scale);
    let r = g.r.max(2);
    let bar = RECT { left: g.bar.left, top: g.cy - st.px(2.0), right: g.bar.right, bottom: g.cy + st.px(2.0) };
    let base = if enabled { C_ROW_BORDER() } else { lerp_color(C_ROW_BORDER(), C_BG(), 0.5) };
    round_box_g(hdc, &bar, st.px(2.0), base, None, GlassKind::Flat);
    let kx = stepper::knob_x(&g, stepper::frac(kind, kind.value(st)));
    let fill = if enabled { C_ACCENT() } else { C_FAINT() };
    if kx > g.x0 {
        let fr = RECT { left: g.x0, top: bar.top, right: kx, bottom: bar.bottom };
        round_box_g(hdc, &fr, st.px(2.0), fill, None, GlassKind::Flat);
    }
    let kr = RECT { left: kx - r, top: g.cy - r, right: kx + r, bottom: g.cy + r };
    round_box_g(hdc, &kr, r, if enabled { C_SURFACE() } else { C_PILL_BG() }, Some(if enabled { C_ACCENT() } else { C_SECONDARY_BORDER() }), if enabled { GlassKind::Knob } else { GlassKind::Subtle });
}

pub fn draw_keycap(st: &State, hdc: HDC, rc: RECT, label: &str, hovered: bool) {
    draw_pill(st, hdc, rc, label, PillStyle::Kbd, hovered, false);
}

pub fn draw_pill_text(st: &State, hdc: HDC, rc: RECT, label: &str, bg: u32, fg: u32) {
    let kind = if bg == C_SUCCESS_BG() || bg == C_DANGER_BG() { GlassKind::Tinted } else if bg == C_ROW_BORDER() { GlassKind::SubtleHover } else { GlassKind::Subtle };
    round_box_g(hdc, &rc, (rc.bottom - rc.top) / 2, bg, None, kind);
    let mut rt = rc;
    text_in(hdc, label, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, fg);
}

/// 统一滚动条：内容总高超过视口时在内容区最右侧画细滚动条（仅绘制，不抢滚轮/拖拽交互）。
pub fn draw_scrollbar(st: &State, hdc: HDC, clip_top: i32, clip_h: i32) {
    if st.page_scroll_max <= 0 || clip_h <= 0 { return; }
    let total = clip_h + st.page_scroll_max;
    let bar_w = st.px(4.0).max(2);
    let x = st.cw - st.px(10.0);
    let track = RECT { left: x, top: clip_top + st.px(4.0), right: x + bar_w, bottom: clip_top + clip_h - st.px(4.0) };
    let th = ((track.bottom - track.top) as f32 * clip_h as f32 / total as f32).round().max(st.px(24.0) as f32) as i32;
    let max_off = (track.bottom - track.top - th).max(0);
    let off = (st.page_scroll as f32 / st.page_scroll_max as f32 * max_off as f32).round() as i32;
    let thumb = RECT { left: x, top: track.top + off, right: x + bar_w, bottom: track.top + off + th };
    round_box_g(hdc, &thumb, bar_w / 2, lerp_color(C_SECONDARY_BORDER(), C_FAINT(), 0.35), None, GlassKind::Flat);
}

