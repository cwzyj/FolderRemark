//! 交互与快捷键页 · 悬停与快捷搜索组：悬停显示备注、识别延迟、双击 Ctrl 快捷搜索。
use std::sync::atomic::Ordering;
use crate::consts::{BTN_AP_DBLCTRL, BTN_ROW_EXPLORER, BTN_ROW_HOVERDELAY, STEP_BTN, STEP_VAL, SWITCH_H, SWITCH_W};
use crate::glass::GlassKind;
use crate::i18n::tr;
use crate::modcfg::mod_visible_ordered;
use crate::quickpick::DOUBLE_CTRL_ON;
use crate::redesign::{geom, kit};
use crate::state::State;
use crate::stepper::{self, StepperKind};
use crate::theme::{C_ROW_HOVER, round_box_g};
use crate::ui_types::{row_has_info, row_title, Btn, BtnKind};
use crate::win32::HDC;

#[derive(Clone, Copy, PartialEq)]
pub enum HoverCtl { Switch, Delay, DblCtrl }

pub struct HoverRow { pub key: &'static str, pub id: u32, pub y: i32, pub h: i32, pub ctl: HoverCtl }
pub struct HoverPlan { pub head_y: i32, pub rows: Vec<HoverRow>, pub end_y: i32 }

pub fn build(st: &State, start_y: i32) -> HoverPlan {
    let head_y = start_y;
    let mut y = start_y + st.px(30.0);
    let mut rows = Vec::new();
    for key in mod_visible_ordered(&["gen_explorer", "gen_delay"]) {
        let (key, id, ctl, lh): (&'static str, u32, HoverCtl, f32) = match key.as_str() {
            "gen_explorer" => ("gen_explorer", BTN_ROW_EXPLORER, HoverCtl::Switch, 46.0),
            "gen_delay" => ("gen_delay", BTN_ROW_HOVERDELAY, HoverCtl::Delay, 62.0),
            _ => continue,
        };
        let h = st.px(lh);
        rows.push(HoverRow { key, id, y, h, ctl });
        y += h;
    }
    let dh = st.px(46.0);
    rows.push(HoverRow { key: "dblctrl", id: BTN_AP_DBLCTRL, y, h: dh, ctl: HoverCtl::DblCtrl });
    y += dh;
    HoverPlan { head_y, rows, end_y: y }
}

pub fn label(_st: &State, r: &HoverRow) -> &'static str {
    match r.ctl {
        HoverCtl::Delay => row_title(BTN_ROW_HOVERDELAY),
        HoverCtl::Switch => row_title(BTN_ROW_EXPLORER),
        HoverCtl::DblCtrl => tr("双击 Ctrl 呼出快捷搜索"),
    }
}

fn stepper_minus_x(st: &State) -> i32 {
    let total = st.px(STEP_BTN) * 2 + st.px(STEP_VAL);
    geom::row_right(st, st.content_x(), st.content_w()) - total
}

pub fn layout(st: &mut State, plan: &HoverPlan, top: i32) {
    let cx = st.content_x();
    let cw = st.content_w();
    for r in &plan.rows {
        let y = top + r.y;
        match r.ctl {
            HoverCtl::Switch | HoverCtl::DblCtrl => {
                st.buttons.push(Btn { x: cx, y, w: cw, h: r.h, id: r.id, label: "", kind: BtnKind::Row, visible: true });
            }
            HoverCtl::Delay => {
                stepper::push(st, StepperKind::HoverDelay, stepper_minus_x(st), y + st.px(5.0), y + r.h);
            }
        }
        if (r.ctl == HoverCtl::Switch || r.ctl == HoverCtl::Delay) && row_has_info(r.id) {
            let lbl = label(st, r);
            let (band_top, band_h) = geom::row_label_band(st, y, r.h, r.ctl == HoverCtl::Delay);
            st.buttons.push(geom::info_btn(st, r.id, lbl, geom::row_left(st, cx), band_top, band_h));
        }
    }
}

pub fn draw(st: &State, hdc: HDC, plan: &HoverPlan, top: i32) {
    let cx = st.content_x();
    let cw = st.content_w();
    let sx = geom::row_right(st, cx, cw) - st.px(SWITCH_W);
    let sh = st.px(SWITCH_H);
    kit::draw_group_title(st, hdc, cx, top + plan.head_y + st.px(15.0), tr("悬停与快捷搜索"));
    for (i, r) in plan.rows.iter().enumerate() {
        let y = top + r.y;
        if matches!(r.ctl, HoverCtl::Switch | HoverCtl::DblCtrl) && geom::hovered_id(st, r.id) {
            round_box_g(hdc, &geom::rect(cx, y, cw, r.h), st.px(9.0), C_ROW_HOVER(), None, GlassKind::SubtleHover);
        }
        let lbl = label(st, r);
        let with_stepper = r.ctl == HoverCtl::Delay;
        let (band_top, band_h) = geom::row_label_band(st, y, r.h, with_stepper);
        let dim = if with_stepper && !st.explorer_on { 0.45 } else { 1.0 };
        let label_r = if with_stepper { stepper_minus_x(st) - st.px(12.0) } else { sx - st.px(12.0) };
        kit::draw_row_label(st, hdc, geom::row_left(st, cx), band_top, band_h, label_r, lbl, dim);
        match r.ctl {
            HoverCtl::Switch => {
                kit::draw_switch_state(st, hdc, BTN_ROW_EXPLORER, sx, y + r.h / 2 - sh / 2, st.explorer_on);
            }
            HoverCtl::DblCtrl => {
                kit::draw_switch_state(st, hdc, BTN_AP_DBLCTRL, sx, y + r.h / 2 - sh / 2, DOUBLE_CTRL_ON.load(Ordering::Relaxed));
            }
            HoverCtl::Delay => {}
        }
        if i + 1 < plan.rows.len() {
            kit::draw_divider(st, hdc, geom::row_left(st, cx), geom::row_right(st, cx, cw), y + r.h);
        }
    }
}
