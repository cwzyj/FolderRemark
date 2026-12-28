//! 交互与快捷键页：顶部悬停/双击 Ctrl 分组（interaction_hover）+ 全局快捷键分组行/键帽/录制反馈/恢复默认/规则条。
use crate::consts::{BTN_ROW_SC_ACTIVE, BTN_ROW_SC_CANCEL, BTN_ROW_SC_DELETE, BTN_ROW_SC_QUICK, BTN_ROW_SC_SAVE, BTN_SC_RESET, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER};
use crate::i18n::{tr, trf};
use crate::modcfg::mod_visible_ordered;
use crate::shortcuts::{draw_keycaps, ScSlot, shortcut_parts, slot_of_row_id, state_shortcut};
use crate::state::State;
use crate::glass::GlassKind;
use crate::theme::{C_ACCENT, C_ACCENT_SOFT, C_ACCENT_TEXT, C_AMBER, C_DANGER_TEXT, C_FAINT, C_GREEN_TEXT, C_MUTED, C_ROW_HOVER, C_SUCCESS_BG, C_SUCCESS_BORDER, round_box_g, text_in};
use crate::ui_types::{row_title, Btn, BtnKind};
use crate::ui_widgets::est_text_px;
use crate::win32::{HDC, RECT};
use crate::redesign::{geom, kit};
use super::interaction_hover::{self, HoverPlan};

struct RowPlan { id: u32, y: i32, h: i32, slot: ScSlot, feedback: bool }
pub struct Plan { hover: HoverPlan, sc_head_y: i32, rows: Vec<RowPlan>, reset_y: i32, rule_y: i32, end_y: i32 }

fn sc_key_to_slot(key: &str) -> Option<u32> {
    match key {
        "sc_save" => Some(BTN_ROW_SC_SAVE),
        "sc_cancel" => Some(BTN_ROW_SC_CANCEL),
        "sc_delete" => Some(BTN_ROW_SC_DELETE),
        "sc_quick" => Some(BTN_ROW_SC_QUICK),
        "sc_active" => Some(BTN_ROW_SC_ACTIVE),
        _ => None,
    }
}

pub fn build_plan(st: &State) -> Plan {
    let hover = interaction_hover::build(st, 0);
    let sc_head_y = hover.end_y + st.px(24.0);
    let mut y = sc_head_y + st.px(30.0);
    let mut rows = Vec::new();
    let now = st.now_ms();
    for key in mod_visible_ordered(&["sc_save", "sc_cancel", "sc_delete", "sc_quick", "sc_active"]) {
        let Some(id) = sc_key_to_slot(&key) else { continue };
        let Some(slot) = slot_of_row_id(id) else { continue };
        let flash = st.rec_flash_slot == Some(slot) && now < st.rec_flash_until;
        let recording = st.recording == Some(slot);
        let feedback = flash || recording;
        let h = st.px(if feedback { 66.0 } else { 48.0 });
        rows.push(RowPlan { id, y, h, slot, feedback });
        y += h;
    }
    y += st.px(14.0);
    let reset_y = y;
    y += st.px(40.0);
    let rule_y = y;
    let end_y = y + st.px(44.0) + st.px(16.0);
    Plan { hover, sc_head_y, rows, reset_y, rule_y, end_y }
}

pub fn layout(st: &mut State) {
    let plan = build_plan(st);
    let start = st.buttons.len();
    let top = geom::content_top(st);
    let cx = st.content_x();
    let cw = st.content_w();
    interaction_hover::layout(st, &plan.hover, top);
    for r in &plan.rows {
        st.buttons.push(Btn { x: cx, y: top + r.y, w: cw, h: r.h, id: r.id, label: "", kind: BtnKind::Row, visible: true });
    }
    let bw = geom::pill_w(st, tr("恢复默认"), 12.5, 14.0, 84.0);
    st.buttons.push(Btn {
        x: cx, y: top + plan.reset_y, w: bw, h: st.px(30.0),
        id: BTN_SC_RESET, label: "恢复默认", kind: BtnKind::Secondary, visible: true,
    });
    let end_abs = top + plan.end_y;
    geom::finish_scroll(st, start, geom::content_top(st), end_abs);
}

fn set_shortcut_msg(st: &State, slot: ScSlot) -> String {
    let lab = state_shortcut(st, slot).label();
    trf("已设为 {}", &[&lab])
}

fn feedback_text(st: &State, slot: ScSlot, flash: bool, recording: bool) -> (String, u32, u8) {
    if flash && st.rec_state == 3 {
        let msg = if st.rec_msg.is_empty() { set_shortcut_msg(st, slot) } else { st.rec_msg.clone() };
        return (msg, C_GREEN_TEXT(), 4);
    }
    if recording || flash {
        match st.rec_state {
            1 => (if st.rec_msg.is_empty() { tr("普通按键需搭配 Ctrl 或 Alt（Esc、F1–F12 可单按）").to_string() } else { st.rec_msg.clone() }, C_DANGER_TEXT(), 2),
            2 => (if st.rec_msg.is_empty() { tr("与已有快捷键冲突，请换一个组合").to_string() } else { st.rec_msg.clone() }, C_AMBER(), 3),
            3 => (if st.rec_msg.is_empty() { set_shortcut_msg(st, slot) } else { st.rec_msg.clone() }, C_GREEN_TEXT(), 4),
            _ => (tr("正在录制：按下组合键（按 Esc 取消）").to_string(), C_ACCENT_TEXT(), 1),
        }
    } else {
        (String::new(), C_MUTED(), 0)
    }
}

pub fn draw(st: &State, hdc: HDC) {
    let plan = build_plan(st);
    let top = geom::content_top(st) - st.page_scroll;
    let cx = st.content_x();
    let cw = st.content_w();
    let now = st.now_ms();
    interaction_hover::draw(st, hdc, &plan.hover, top);
    kit::draw_group_title(st, hdc, cx, top + plan.sc_head_y + st.px(15.0), tr("全局快捷键"));
    kit::draw_group_meta(st, hdc, geom::row_right(st, cx, cw), top + plan.sc_head_y + st.px(15.0), tr("点击右侧键帽即可改键"));

    for (i, r) in plan.rows.iter().enumerate() {
        let y = top + r.y;
        let hovered = geom::hovered_id(st, r.id);
        if hovered { round_box_g(hdc, &geom::rect(cx, y, cw, r.h), st.px(9.0), C_ROW_HOVER(), None, GlassKind::SubtleHover); }
        let title = row_title(r.id);
        // 标签文字带：r.h 已是物理像素，禁止再 px(r.h) 二次缩放（会把文字中心压到分隔线上）
        let (band_top, band_h) = geom::row_label_band(st, y, if r.feedback { st.px(46.0) } else { r.h }, false);
        let rcx = geom::row_right(st, cx, cw);
        kit::draw_row_label(st, hdc, geom::row_left(st, cx), band_top, band_h, rcx - st.px(168.0), title, 1.0);

        let recording = st.recording == Some(r.slot);
        let flash = st.rec_flash_slot == Some(r.slot) && now < st.rec_flash_until;
        let (parts, style) = if flash && (st.rec_state == 1 || st.rec_state == 2) {
            let pts = st.rec_bad_key.as_ref().map(shortcut_parts).unwrap_or_else(|| shortcut_parts(&state_shortcut(st, r.slot)));
            (pts, if st.rec_state == 1 { 2u8 } else { 3u8 })
        } else if flash && st.rec_state == 3 {
            (shortcut_parts(&state_shortcut(st, r.slot)), 4u8)
        } else if recording {
            let pts = match &st.rec_preview {
                Some(pk) => { let p = shortcut_parts(pk); if p.is_empty() { vec![tr("按下快捷键…").to_string()] } else { p } }
                None => vec![tr("按下快捷键…").to_string()],
            };
            (pts, 1u8)
        } else {
            (shortcut_parts(&state_shortcut(st, r.slot)), 0u8)
        };
        let cy = y + st.px(if r.feedback { 23.0 } else { 24.0 });
        if recording {
            let gw = parts.iter().map(|p| {
                if p.contains('…') { st.px(104.0) } else { ((est_text_px(p, 12.5 * st.scale) + 22.0 * st.scale) as i32).max(st.px(34.0)) }
            }).sum::<i32>() + st.px(22.0) * (parts.len() as i32 - 1).max(0);
            let box_rc = geom::rect(rcx - gw - st.px(12.0), cy - st.px(18.0), gw + st.px(24.0), st.px(36.0));
            round_box_g(hdc, &box_rc, st.px(10.0), C_ACCENT_SOFT(), Some(C_ACCENT()), GlassKind::AccentSoft);
        }
        draw_keycaps(st, hdc, &parts, rcx, cy, style);

        if r.feedback {
            let (txt, col, _) = feedback_text(st, r.slot, flash, recording);
            let mut rf = RECT { left: geom::row_left(st, cx), top: y + st.px(44.0), right: rcx, bottom: y + r.h - st.px(2.0) };
            text_in(hdc, &txt, &mut rf, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, col);
        }
        if i + 1 < plan.rows.len() {
            let sep_y = if r.feedback { y + st.px(46.0) - st.px(1.0) } else { y + r.h - st.px(1.0) };
            kit::draw_divider(st, hdc, geom::row_left(st, cx), rcx, sep_y);
        }
    }

    // 恢复默认 + 保存说明
    let ry = top + plan.reset_y;
    if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_SC_RESET && b.visible) {
        let rc = geom::rect(b.x, b.y, b.w, b.h);
        let hovered = geom::hovered_id(st, BTN_SC_RESET);
        if st.sc_reset_until > now {
            round_box_g(hdc, &rc, st.px(9.0), C_SUCCESS_BG(), Some(C_SUCCESS_BORDER()), GlassKind::Tinted);
            let mut rt = rc;
            text_in(hdc, tr("✓ 已恢复默认"), &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, C_GREEN_TEXT());
        } else {
            kit::draw_pill(st, hdc, rc, tr("恢复默认"), kit::PillStyle::Outline, hovered, false);
        }
        let mut rm = RECT { left: rc.right + st.px(12.0), top: ry, right: cx + cw, bottom: ry + st.px(30.0) };
        text_in(hdc, tr("更改即时保存到本机"), &mut rm, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
    }

    // 规则条
    let bar = geom::rect(cx, top + plan.rule_y, cw, st.px(40.0));
    round_box_g(hdc, &bar, st.px(11.0), C_ROW_HOVER(), None, GlassKind::Subtle);
    let d = st.px(5.0).max(3);
    let dot = geom::rect(bar.left + st.px(14.0), (bar.top + bar.bottom) / 2 - d / 2, d, d);
    round_box_g(hdc, &dot, d / 2, C_ACCENT(), None, GlassKind::Flat);
    let mut rr = RECT { left: bar.left + st.px(28.0), top: bar.top, right: bar.right - st.px(12.0), bottom: bar.bottom };
    text_in(hdc, tr("规则：普通按键需搭配 Ctrl 或 Alt，F1–F12 可单按；录制中按 Esc 取消"), &mut rr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, C_MUTED());
}
