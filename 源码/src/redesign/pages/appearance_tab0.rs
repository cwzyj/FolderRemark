//! 外观与卡片页 · tab0「界面与外观」：左列压缩设置（毛玻璃 + 悬停卡片），右列常驻真实悬停卡片预览。
use crate::consts::{BTN_AP_CTHEME_BASE, BTN_AP_GHOST, BTN_AP_HOVER_PREVIEW, BTN_ROW_GLASS, STEP_BTN, STEP_VAL, SWITCH_H, SWITCH_W};
use crate::i18n::tr;
use crate::modcfg::{card_cfg_cached, ghost_hint_on, mod_is_hidden};
use crate::redesign::{geom, kit, seg};
use crate::state::State;
use crate::stepper::{self, StepperKind};
use crate::theme::{C_ROW_HOVER, is_glass_mode, round_box_g};
use crate::ui_types::{row_title, Btn, BtnKind};
use crate::win32::HDC;
use super::appearance_preview::draw_preview_panel;

const HEAD_H: f32 = 26.0;
const ROW_H: f32 = 42.0;
const STEP_ROW_H: f32 = 54.0;
const BTN_H: f32 = 30.0;
const PANEL_MIN_W: f32 = 248.0;
const PANEL_MAX_W: f32 = 288.0;
const PANEL_MIN_H: f32 = 240.0;
const PANEL_MAX_H: f32 = 392.0;

pub struct Plan {
    pub x: i32, pub w: i32,
    pub glass_vis: bool,
    pub iface_head_y: i32, pub glass_y: i32, pub glassop_y: i32,
    pub card_head_y: i32, pub cf_y: i32, pub cw_y: i32, pub cl_y: i32,
    pub ct_y: i32, pub seg_theme: seg::Plan, pub co_y: i32, pub cb_y: i32, pub ghost_y: i32,
    pub preview_y: i32, pub panel: (i32, i32, i32, i32), pub end_y: i32,
}

fn theme_items() -> Vec<(u32, String)> {
    vec![(BTN_AP_CTHEME_BASE, tr("跟随界面").to_string()), (BTN_AP_CTHEME_BASE + 1, tr("浅色").to_string()), (BTN_AP_CTHEME_BASE + 2, tr("深色").to_string())]
}

pub fn build_plan(st: &State) -> Plan {
    let cx = st.content_x();
    let cw = st.content_w();
    // 始终双列：右列预览按窗口宽度收放并固定在内容右侧；左列压缩行距，窄窗也不把预览挤到页面底部。
    let panel_w = (((cw as f32) * 0.44).round() as i32).clamp(st.px(PANEL_MIN_W), st.px(PANEL_MAX_W));
    let gap = st.px(12.0);
    let left_w = (cw - panel_w - gap).max(st.px(200.0));
    let right = geom::row_right(st, cx, left_w);
    let glass_vis = !mod_is_hidden("gen_glass");
    let mut y = 0i32;
    let iface_head_y = y;
    y += st.px(HEAD_H);
    let mut glass_y = y;
    let mut glassop_y = y;
    if glass_vis {
        glass_y = y;
        y += st.px(ROW_H);
        glassop_y = y;
        y += st.px(STEP_ROW_H);
    }
    let card_head_y = y;
    y += st.px(HEAD_H);
    let cf_y = y; y += st.px(STEP_ROW_H);
    let cw_y = y; y += st.px(STEP_ROW_H);
    let cl_y = y; y += st.px(STEP_ROW_H);
    let ct_y = y;
    let seg_theme = seg::plan(st, right, ct_y, st.px(ROW_H), &theme_items());
    y += st.px(ROW_H);
    let co_y = y; y += st.px(STEP_ROW_H);
    let cb_y = y; y += st.px(STEP_ROW_H);
    let ghost_y = y;
    y += st.px(ROW_H);
    let preview_y = y + st.px(4.0);
    let left_end = preview_y + st.px(BTN_H);

    // 预览面板固定贴内容区右上（纵向按视口高度适配），滚动只滚左列，预览始终留在原位。
    let base_top = geom::content_top(st) + st.px(42.0) + st.px(4.0) + st.px(2.0);
    let sticky_top = base_top + st.px(2.0);
    let avail_h = geom::content_bottom(st) - sticky_top - st.px(8.0);
    let panel_h = avail_h.clamp(st.px(PANEL_MIN_H), st.px(PANEL_MAX_H));
    let panel = (cx + cw - panel_w, st.px(2.0), panel_w, panel_h);
    let end_y = left_end.max(st.px(2.0) + panel_h) + st.px(16.0);
    Plan { x: cx, w: left_w, glass_vis, iface_head_y, glass_y, glassop_y, card_head_y, cf_y, cw_y, cl_y, ct_y, seg_theme, co_y, cb_y, ghost_y, preview_y, panel, end_y }
}

pub fn layout(st: &mut State, base_top: i32) {
    let plan = build_plan(st);
    let start = st.buttons.len();
    let cx = plan.x;
    let rc = geom::row_right(st, cx, plan.w);
    seg::layout(st, &plan.seg_theme, base_top);
    if plan.glass_vis {
        st.buttons.push(Btn { x: cx, y: base_top + plan.glass_y, w: plan.w, h: st.px(ROW_H), id: BTN_ROW_GLASS, label: "", kind: BtnKind::Row, visible: true });
        let glbl = row_title(BTN_ROW_GLASS);
        let (band_top, band_h) = geom::row_label_band(st, base_top + plan.glass_y, st.px(ROW_H), false);
        st.buttons.push(geom::info_btn(st, BTN_ROW_GLASS, glbl, geom::row_left(st, cx), band_top, band_h));
        let step_x = rc - (st.px(STEP_BTN) * 2 + st.px(STEP_VAL));
        stepper::push(st, StepperKind::GlassOpacity, step_x, base_top + plan.glassop_y + st.px(5.0), base_top + plan.glassop_y + st.px(STEP_ROW_H));
    }
    st.buttons.push(Btn { x: cx, y: base_top + plan.ghost_y, w: plan.w, h: st.px(ROW_H), id: BTN_AP_GHOST, label: "", kind: BtnKind::Row, visible: true });
    let step_x = rc - (st.px(STEP_BTN) * 2 + st.px(STEP_VAL));
    for (kind, ry) in [
        (StepperKind::CardFont, plan.cf_y), (StepperKind::CardMaxW, plan.cw_y), (StepperKind::CardMaxLines, plan.cl_y),
        (StepperKind::CardOpacity, plan.co_y), (StepperKind::CardBorder, plan.cb_y),
    ] {
        stepper::push(st, kind, step_x, base_top + ry + st.px(5.0), base_top + ry + st.px(STEP_ROW_H));
    }
    let pw = geom::pill_w(st, tr("预览悬停卡片"), 12.5, 16.0, 110.0);
    st.buttons.push(Btn { x: cx, y: base_top + plan.preview_y, w: pw, h: st.px(BTN_H), id: BTN_AP_HOVER_PREVIEW, label: "预览悬停卡片", kind: BtnKind::Primary, visible: true });
    geom::finish_scroll(st, start, base_top, base_top + plan.end_y);
}

fn draw_label(st: &State, hdc: HDC, row_x: i32, row_y: i32, right: i32, label: &str, dim: bool) {
    let (band_top, band_h) = geom::row_label_band(st, row_y, st.px(ROW_H), false);
    kit::draw_row_label(st, hdc, geom::row_left(st, row_x), band_top, band_h, right, label, if dim { 0.45 } else { 1.0 });
}

/// 步进器行标签：统一取 `row_label_band` 的顶部 28px 控件带，与数字框同一中线。
fn draw_step_label(st: &State, hdc: HDC, row_x: i32, row_y: i32, right: i32, label: &str, dim: f32) {
    let (band_top, band_h) = geom::row_label_band(st, row_y, st.px(STEP_ROW_H), true);
    kit::draw_row_label(st, hdc, geom::row_left(st, row_x), band_top, band_h, right, label, dim);
}

pub fn draw(st: &State, hdc: HDC, base_top: i32) {
    let plan = build_plan(st);
    let top = base_top - st.page_scroll;
    let cx = plan.x;
    let right = geom::row_right(st, cx, plan.w);
    let left = geom::row_left(st, cx);
    let sw = st.px(SWITCH_W);
    let sh = st.px(SWITCH_H);
    let step_x = right - (st.px(STEP_BTN) * 2 + st.px(STEP_VAL));
    let cfg = card_cfg_cached();

    // 界面外观组
    if plan.glass_vis {
        kit::draw_group_title(st, hdc, cx, top + plan.iface_head_y + st.px(HEAD_H / 2.0), tr("界面外观"));
        let gy = top + plan.glass_y;
        if geom::hovered_id(st, BTN_ROW_GLASS) { round_box_g(hdc, &geom::rect(cx, gy, plan.w, st.px(ROW_H)), st.px(9.0), C_ROW_HOVER(), None, crate::glass::GlassKind::SubtleHover); }
        let glbl = row_title(BTN_ROW_GLASS);
        draw_label(st, hdc, cx, gy, right - sw - st.px(12.0), glbl, false);
        kit::draw_switch_state(st, hdc, BTN_ROW_GLASS, right - sw, gy + (st.px(ROW_H) - sh) / 2, is_glass_mode());
        kit::draw_divider(st, hdc, left, right, gy + st.px(ROW_H));
        let goy = top + plan.glassop_y;
        draw_step_label(st, hdc, cx, goy, step_x - st.px(12.0), tr("背景不透明度"), if is_glass_mode() { 1.0 } else { 0.45 });
    }

    // 悬停卡片组
    kit::draw_group_title(st, hdc, cx, top + plan.card_head_y + st.px(HEAD_H / 2.0), tr("悬停卡片"));
    for (ry, lbl) in [
        (plan.cf_y, tr("正文字号")), (plan.cw_y, tr("宽度上限")), (plan.cl_y, tr("最大行数")),
        (plan.co_y, tr("不透明度")), (plan.cb_y, tr("边框强度")),
    ] {
        draw_step_label(st, hdc, cx, top + ry, step_x - st.px(12.0), lbl, 1.0);
    }
    let cty = top + plan.ct_y;
    draw_label(st, hdc, cx, cty, plan.seg_theme.track.left - st.px(12.0), tr("主题"), false);
    seg::draw(st, hdc, &plan.seg_theme, top, cfg.theme as i32);

    let ghy = top + plan.ghost_y;
    if geom::hovered_id(st, BTN_AP_GHOST) { round_box_g(hdc, &geom::rect(cx, ghy, plan.w, st.px(ROW_H)), st.px(9.0), C_ROW_HOVER(), None, crate::glass::GlassKind::SubtleHover); }
    draw_label(st, hdc, cx, ghy, right - sw - st.px(12.0), tr("无备注轻提示"), false);
    kit::draw_switch_state(st, hdc, BTN_AP_GHOST, right - sw, ghy + (st.px(ROW_H) - sh) / 2, ghost_hint_on());

    if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_AP_HOVER_PREVIEW && b.visible) {
        let rc = geom::rect(b.x, b.y, b.w, b.h);
        kit::draw_pill(st, hdc, rc, tr("预览悬停卡片"), kit::PillStyle::Primary, geom::hovered_id(st, BTN_AP_HOVER_PREVIEW), false);
    }
    let (px_x, px_y, px_w, px_h) = plan.panel;
    // 预览固定贴右列顶部：左列滚动时位置不动，调整任意参数都能在同一位置看到实时变化。
    let py = (top + px_y).max(base_top + st.px(2.0));
    draw_preview_panel(st, hdc, geom::rect(px_x, py, px_w, px_h), &cfg);
}
