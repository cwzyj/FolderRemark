//! 步进器声明式规则表：id / 量程 / 步长 / 单位 / 启用条件 / 取值器 / 写值器全部收进一张静态表，
//! `StepperKind` 只负责表索引，取值、显示、写值、禁用提示、状态文案都按表统一调度，不再逐 kind 写 match。
use crate::consts::{
    BTN_AP_CB_MINUS, BTN_AP_CB_PLUS, BTN_AP_CB_TRACK, BTN_AP_CB_VAL, BTN_AP_CF_MINUS, BTN_AP_CF_PLUS,
    BTN_AP_CF_TRACK, BTN_AP_CF_VAL, BTN_AP_CL_MINUS, BTN_AP_CL_PLUS, BTN_AP_CL_TRACK, BTN_AP_CL_VAL,
    BTN_AP_CO_MINUS, BTN_AP_CO_PLUS, BTN_AP_CO_TRACK, BTN_AP_CO_VAL, BTN_AP_CW_MINUS, BTN_AP_CW_PLUS,
    BTN_AP_CW_TRACK, BTN_AP_CW_VAL, BTN_GLASS_OPACITY_MINUS, BTN_GLASS_OPACITY_PLUS,
    BTN_GLASS_OPACITY_TRACK, BTN_GLASS_OPACITY_VAL, BTN_HOVER_MINUS, BTN_HOVER_PLUS, BTN_HOVER_TRACK,
    BTN_ROW_HOVERDELAY, GLASS_OPACITY_MAX, GLASS_OPACITY_MIN, GLASS_OPACITY_STEP, HOVER_DELAY_MAX,
    HOVER_DELAY_MIN, HOVER_DELAY_STEP,
};
use crate::modcfg::{card_cfg_cached, CardAppearance};
use crate::state::State;
use super::{StepperIds, StepperKind};

pub(crate) struct StepperSpec {
    pub ids: StepperIds,
    pub lo: u32,
    pub hi: u32,
    pub step: u32,
    pub suffix: &'static str,
    pub gate: u8, // 0=常开, 1=需开启悬停显示, 2=需开启毛玻璃
    pub store: u8, // 0=st.hover_delay, 1=st.glass_opacity, 2=卡片外观字段
    pub get: fn(&State) -> u32,
    pub set_card: Option<fn(&mut CardAppearance, u32)>,
    pub label: &'static str,
    pub disabled: &'static str,
}

fn get_hover(st: &State) -> u32 { st.hover_delay }
fn get_glass(st: &State) -> u32 { st.glass_opacity }
fn get_card_font(_st: &State) -> u32 { card_cfg_cached().font_px }
fn get_card_max_w(_st: &State) -> u32 { card_cfg_cached().max_w }
fn get_card_max_lines(_st: &State) -> u32 { card_cfg_cached().max_lines }
fn get_card_opacity(_st: &State) -> u32 { card_cfg_cached().opacity }
fn get_card_border(_st: &State) -> u32 { card_cfg_cached().border }

fn set_card_font(c: &mut CardAppearance, v: u32) { c.font_px = v; }
fn set_card_max_w(c: &mut CardAppearance, v: u32) { c.max_w = v; }
fn set_card_max_lines(c: &mut CardAppearance, v: u32) { c.max_lines = v; }
fn set_card_opacity(c: &mut CardAppearance, v: u32) { c.opacity = v; }
fn set_card_border(c: &mut CardAppearance, v: u32) { c.border = v; }

const DEFAULT_DISABLED: &str = "当前不可调整该数值";

pub(crate) const SPECS: [StepperSpec; 7] = [
    StepperSpec {
        ids: StepperIds { minus: BTN_HOVER_MINUS, val: BTN_ROW_HOVERDELAY, plus: BTN_HOVER_PLUS, track: BTN_HOVER_TRACK },
        lo: HOVER_DELAY_MIN, hi: HOVER_DELAY_MAX, step: HOVER_DELAY_STEP, suffix: " ms", gate: 1, store: 0,
        get: get_hover, set_card: None, label: "悬停识别延迟",
        disabled: "悬停显示备注当前已关闭：请先开启第一行「资源管理器悬停显示备注」再调整延迟",
    },
    StepperSpec {
        ids: StepperIds { minus: BTN_GLASS_OPACITY_MINUS, val: BTN_GLASS_OPACITY_VAL, plus: BTN_GLASS_OPACITY_PLUS, track: BTN_GLASS_OPACITY_TRACK },
        lo: GLASS_OPACITY_MIN, hi: GLASS_OPACITY_MAX, step: GLASS_OPACITY_STEP, suffix: "%", gate: 2, store: 1,
        get: get_glass, set_card: None, label: "毛玻璃不透明度",
        disabled: "毛玻璃当前已关闭：请先开启「毛玻璃半透明界面」再调整不透明度",
    },
    StepperSpec {
        ids: StepperIds { minus: BTN_AP_CF_MINUS, val: BTN_AP_CF_VAL, plus: BTN_AP_CF_PLUS, track: BTN_AP_CF_TRACK },
        lo: 11, hi: 24, step: 1, suffix: " px", gate: 0, store: 2,
        get: get_card_font, set_card: Some(set_card_font), label: "正文字号", disabled: DEFAULT_DISABLED,
    },
    StepperSpec {
        ids: StepperIds { minus: BTN_AP_CW_MINUS, val: BTN_AP_CW_VAL, plus: BTN_AP_CW_PLUS, track: BTN_AP_CW_TRACK },
        lo: 260, hi: 680, step: 20, suffix: " px", gate: 0, store: 2,
        get: get_card_max_w, set_card: Some(set_card_max_w), label: "卡片宽度上限", disabled: DEFAULT_DISABLED,
    },
    StepperSpec {
        ids: StepperIds { minus: BTN_AP_CL_MINUS, val: BTN_AP_CL_VAL, plus: BTN_AP_CL_PLUS, track: BTN_AP_CL_TRACK },
        lo: 3, hi: 24, step: 1, suffix: " 行", gate: 0, store: 2,
        get: get_card_max_lines, set_card: Some(set_card_max_lines), label: "最大行数", disabled: DEFAULT_DISABLED,
    },
    StepperSpec {
        ids: StepperIds { minus: BTN_AP_CO_MINUS, val: BTN_AP_CO_VAL, plus: BTN_AP_CO_PLUS, track: BTN_AP_CO_TRACK },
        lo: 80, hi: 100, step: 5, suffix: "%", gate: 0, store: 2,
        get: get_card_opacity, set_card: Some(set_card_opacity), label: "卡片不透明度", disabled: DEFAULT_DISABLED,
    },
    StepperSpec {
        ids: StepperIds { minus: BTN_AP_CB_MINUS, val: BTN_AP_CB_VAL, plus: BTN_AP_CB_PLUS, track: BTN_AP_CB_TRACK },
        lo: 0, hi: 100, step: 20, suffix: "%", gate: 0, store: 2,
        get: get_card_border, set_card: Some(set_card_border), label: "卡片边框强度", disabled: DEFAULT_DISABLED,
    },
];

#[inline]
pub(crate) fn spec(k: StepperKind) -> &'static StepperSpec { &SPECS[k as usize] }