use core::ptr::{null, null_mut};
use crate::config::cfg_dword_set;
use crate::consts::{REG_VALUE_GLASS_OPACITY, REG_VALUE_HOVER_DELAY, STEP_BTN, STEP_VAL, WM_SETTINGCHANGE};
use crate::modcfg::{card_cfg_cached, card_cfg_save};
use crate::state::State;
use crate::theme::{is_glass_mode, set_glass_opacity};
use crate::ui_types::{Btn, BtnKind};
use crate::win32::{FindWindowExW, InvalidateRect, PostMessageW, RECT, wide};

/// 设置页「连体步进器 + 量程滑轨」统一抽象：悬停识别延迟、毛玻璃不透明度共用同一套几何/注册/映射/写值逻辑。
/// 交互契约：上方 −/+ 按最小刻度 `step()` 精调；下方滑轨可点击/拖动粗调（线性映射到行程后量化到最小刻度）。
pub(crate) mod spec;
#[repr(usize)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepperKind { HoverDelay, GlassOpacity, CardFont, CardMaxW, CardMaxLines, CardOpacity, CardBorder }

/// 一个步进器的 4 个命中按钮 ID：minus / val / plus 为连体三段，track 为下方整条量程滑轨热区
#[derive(Clone, Copy)]
pub struct StepperIds { pub minus: u32, pub val: u32, pub plus: u32, pub track: u32 }

#[derive(Clone, Copy)]
pub struct StepperRects { pub minus: RECT, pub val: RECT, pub plus: RECT, pub track: RECT }

/// 滑轨可视几何：`bar` 为轨道本体，`x0..x1` 为滑块圆心行程，`r` 为滑块半径，`cy` 为轨道中心线
#[derive(Clone, Copy)]
pub struct TrackGeom { pub bar: RECT, pub cy: i32, pub x0: i32, pub x1: i32, pub r: i32 }

/// 轨道厚度与滑块半径（逻辑像素，按 DPI 缩放）
pub const STEP_TRACK_H: f32 = 4.0;

pub const STEP_KNOB_R: f32 = 4.0;

impl StepperKind {
    pub const ALL: [StepperKind; 7] = [
        StepperKind::HoverDelay, StepperKind::GlassOpacity,
        StepperKind::CardFont, StepperKind::CardMaxW, StepperKind::CardMaxLines,
        StepperKind::CardOpacity, StepperKind::CardBorder,
    ];

    #[inline] pub fn ids(self) -> StepperIds { spec::spec(self).ids }

    pub fn from_minus_id(id: u32) -> Option<StepperKind> {
        StepperKind::ALL.into_iter().find(|k| k.ids().minus == id)
    }

    pub fn from_track_id(id: u32) -> Option<StepperKind> {
        StepperKind::ALL.into_iter().find(|k| k.ids().track == id)
    }

    #[inline] pub fn range(self) -> (u32, u32) { let s = spec::spec(self); (s.lo, s.hi) }

    /// 精调步长 = 显示刻度的最小单位（悬停延迟 1ms、不透明度 1%）
    #[inline] pub fn step(self) -> u32 { spec::spec(self).step }

    #[inline]
    pub fn value(self, st: &State) -> u32 { (spec::spec(self).get)(st) }

    pub fn is_enabled(self, st: &State) -> bool {
        match spec::spec(self).gate { 1 => st.explorer_on, 2 => is_glass_mode(), _ => true }
    }

    pub fn display(self, v: u32) -> String {
        format!("{}{}", v, spec::spec(self).suffix)
    }
}

/// 纯几何：三连按钮首尾紧邻，下方滑轨热区横向跨满整条步进器、纵向从按钮底边到行底边（槽内垂直居中画轨道）。
pub fn rects(minus_x: i32, y_top: i32, sb: i32, sv: i32, row_bottom: i32) -> StepperRects {
    let (sb, sv) = (sb.max(1), sv.max(1));
    let minus = RECT { left: minus_x, top: y_top, right: minus_x + sb, bottom: y_top + sb };
    let val = RECT { left: minus.right, top: y_top, right: minus.right + sv, bottom: minus.bottom };
    let plus = RECT { left: val.right, top: y_top, right: val.right + sb, bottom: minus.bottom };
    let track = RECT { left: minus.left, top: minus.bottom, right: plus.right, bottom: row_bottom.max(minus.bottom) };
    StepperRects { minus, val, plus, track }
}

/// 统一注册入口：调用方只给 minus 左缘 x 与按钮顶边 y，三段按钮与滑轨热区全部由 `rects` 推导。
pub fn push(st: &mut State, kind: StepperKind, minus_x: i32, y_top: i32, row_bottom: i32) {
    let r = rects(minus_x, y_top, st.px(STEP_BTN), st.px(STEP_VAL), row_bottom);
    let ids = kind.ids();
    let mk = |rc: RECT, id: u32, label: &'static str, k: BtnKind| Btn {
        x: rc.left, y: rc.top, w: rc.right - rc.left, h: rc.bottom - rc.top, id, label, kind: k, visible: true,
    };
    st.buttons.push(mk(r.minus, ids.minus, "-", BtnKind::Secondary));
    st.buttons.push(mk(r.val, ids.val, "val", BtnKind::Secondary));
    st.buttons.push(mk(r.plus, ids.plus, "+", BtnKind::Secondary));
    st.buttons.push(mk(r.track, ids.track, "", BtnKind::Slider));
}

/// 已注册的滑轨热区（唯一几何来源；layout 后由 `push` 写入，绘制/拖拽/单测都从这里取）。
pub fn track_rect(st: &State, kind: StepperKind) -> Option<RECT> {
    let id = kind.ids().track;
    st.buttons.iter().find(|b| b.id == id && b.kind == BtnKind::Slider).map(|b| RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h })
}

/// 可视几何：轨道在热区槽内垂直居中，两端各缩进一个滑块半径作为行程，保证圆钮在端点时整圆仍在轨内。
pub fn track_geom(track: &RECT, scale: f32) -> TrackGeom {
    let h = (STEP_TRACK_H * scale).round().max(2.0) as i32;
    let cy = track.top + (track.bottom - track.top) / 2;
    let r = (STEP_KNOB_R * scale).round().max(3.0) as i32;
    let bar = RECT { left: track.left, top: cy - h / 2, right: track.right, bottom: cy - h / 2 + h };
    let x0 = track.left + r;
    let x1 = (track.right - r).max(x0);
    TrackGeom { bar, cy, x0, x1, r }
}

/// 数值 → 行程比例 0..=1
pub fn frac(kind: StepperKind, v: u32) -> f32 {
    let (lo, hi) = kind.range();
    if hi <= lo { return 0.0; }
    ((v as f32 - lo as f32) / (hi - lo) as f32).clamp(0.0, 1.0)
}

/// 行程比例 → 滑块圆心 x（整数像素）
pub fn knob_x(g: &TrackGeom, frac: f32) -> i32 {
    g.x0 + ((g.x1 - g.x0) as f32 * frac.clamp(0.0, 1.0)).round() as i32
}

/// 纯映射：客户区 x → 量程内最近的最小刻度值；两端精确可达，随 x 单调非降。
pub fn value_at(kind: StepperKind, x: i32, x0: i32, x1: i32) -> u32 {
    let (lo, hi) = kind.range();
    let step = kind.step().max(1);
    let steps = ((hi - lo) / step) as i64;
    if steps <= 0 { return lo; }
    let f = ((x - x0) as f32 / (x1 - x0).max(1) as f32).clamp(0.0, 1.0);
    let k = ((f as f64 * steps as f64).round() as i64).clamp(0, steps);
    lo + k as u32 * step
}

fn invalidate(st: &State) {
    unsafe { if !st.hwnd.is_null() { InvalidateRect(st.hwnd, null(), 0); } }
}

fn fail_status(st: &mut State, msg: &str) {
    st.status = msg.to_string();
    st.status_ok = false;
    invalidate(st);
}

/// 统一写值：夹取到量程 → 写注册表 → 同步运行态/状态栏/毛玻璃外观 → 刷新；禁用态只展示提示不写值。
pub fn set_value(st: &mut State, kind: StepperKind, raw: u32) -> bool {
    let spec = spec::spec(kind);
    let (lo, hi) = (spec.lo, spec.hi);
    let v = raw.clamp(lo, hi);
    if !kind.is_enabled(st) {
        fail_status(st, spec.disabled);
        return false;
    }
    if v == (spec.get)(st).clamp(lo, hi) { return false; }
    match spec.store {
        0 => {
            if cfg_dword_set(REG_VALUE_HOVER_DELAY, v) {
                st.hover_delay = v;
                st.status = format!("{}已设为 {}{}", spec.label, v, spec.suffix);
                st.status_ok = true;
                invalidate(st);
                true
            } else {
                fail_status(st, "设置失败：无法写入注册表");
                false
            }
        }
        1 => {
            if cfg_dword_set(REG_VALUE_GLASS_OPACITY, v) {
                st.glass_opacity = v;
                set_glass_opacity(v);
                st.status = format!("{}已设为 {}{}", spec.label, v, spec.suffix);
                st.status_ok = true;
                // 当前窗口立即按新不透明度重绘（主题染色与半透明层都在画布内，无需重挂 Acrylic）。
                unsafe {
                    if !st.hwnd.is_null() { InvalidateRect(st.hwnd, null(), 0); }
                    let wc = wide("FolderRemarkEditorWnd");
                    let mut h = FindWindowExW(null_mut(), null_mut(), wc.as_ptr(), null());
                    while !h.is_null() {
                        PostMessageW(h, WM_SETTINGCHANGE, 0, 0);
                        InvalidateRect(h, null(), 0);
                        h = FindWindowExW(null_mut(), h, wc.as_ptr(), null());
                    }
                }
                true
            } else {
                fail_status(st, "设置失败：无法写入注册表");
                false
            }
        }
        _ => {
            let Some(set_field) = spec.set_card else { return false; };
            let mut c = card_cfg_cached();
            set_field(&mut c, v);
            card_cfg_save(c);
            st.status = format!("{}已设为 {}", spec.label, kind.display(v));
            st.status_ok = true;
            invalidate(st);
            true
        }
    }
}

/// 上方 −/+ 微调：按最小刻度步进；到达量程端点无变化；禁用态只展示提示。
pub fn adjust(st: &mut State, kind: StepperKind, plus: bool) {
    let (lo, hi) = kind.range();
    let cur = kind.value(st).clamp(lo, hi);
    if !kind.is_enabled(st) {
        set_value(st, kind, cur);
        return;
    }
    let step = kind.step().max(1);
    let next = if plus { cur.saturating_add(step).min(hi) } else { cur.saturating_sub(step).max(lo) };
    if next != cur { set_value(st, kind, next); }
}

/// 在滑轨上按下：按 x 立即跳到对应值并进入拖动（SetCapture 由 wnd 层负责）；禁用态返回 false 只提示。
pub fn drag_begin(st: &mut State, kind: StepperKind, x: i32) -> bool {
    let rc = match track_rect(st, kind) { Some(r) => r, None => return false };
    if !kind.is_enabled(st) {
        set_value(st, kind, kind.value(st));
        return false;
    }
    let g = track_geom(&rc, st.scale);
    st.stepper_drag = Some(kind);
    set_value(st, kind, value_at(kind, x, g.x0, g.x1));
    true
}

/// 拖动中（已捕获鼠标，指针可在窗口外）：按现行滑轨几何重算取值；值不变时不写注册表也不重绘。
pub fn drag_to(st: &mut State, kind: StepperKind, x: i32) {
    let rc = match track_rect(st, kind) { Some(r) => r, None => return };
    let g = track_geom(&rc, st.scale);
    let v = value_at(kind, x, g.x0, g.x1);
    if v != kind.value(st) { set_value(st, kind, v); }
}

