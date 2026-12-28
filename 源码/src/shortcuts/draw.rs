use crate::consts::{BTN_ROW_SC_ACTIVE, BTN_ROW_SC_CANCEL, BTN_ROW_SC_DELETE, BTN_ROW_SC_QUICK, BTN_ROW_SC_SAVE, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER};
use crate::shortcuts::ScSlot;
use crate::state::State;
use crate::theme::{C_ACCENT, C_ACCENT_SOFT, C_ACCENT_TEXT, C_AMBER, C_AMBER_ACCENT, C_AMBER_BG, C_DANGER, C_DANGER_BG, C_DANGER_TEXT, C_GREEN, C_GREEN_TEXT, C_KEYCAP_SHADOW, C_MUTED, C_SECONDARY_BORDER, C_SUCCESS_BG, C_SURFACE, C_TEXT2, round_box, text_in};
use crate::ui_widgets::est_text_px;
use crate::win32::{HDC, RECT};

/// 绘制多个独立键帽（带底部轻阴影与「+」连接），返回整组左边界 x；style: 0 普通 1 录制蓝 2 错误红 3 冲突琥珀 4 成功绿
pub fn draw_keycaps(st: &State, hdc: HDC, parts: &[String], right_x: i32, cy: i32, style: u8) -> i32 {
    let (bg, border, txt) = match style {
        1 => (C_ACCENT_SOFT(), C_ACCENT(), C_ACCENT_TEXT()),
        2 => (C_DANGER_BG(), C_DANGER(), C_DANGER_TEXT()),
        3 => (C_AMBER_BG(), C_AMBER_ACCENT(), C_AMBER()),
        4 => (C_SUCCESS_BG(), C_GREEN(), C_GREEN_TEXT()),
        _ => (C_SURFACE(), C_SECONDARY_BORDER(), C_TEXT2()),
    };
    let h = st.px(28.0);
    let sep = st.px(22.0);
    let mut widths: Vec<i32> = parts.iter().map(|p| {
        if p.contains('…') { st.px(104.0) } else { ((est_text_px(p, 12.5 * st.scale) + 22.0 * st.scale) as i32).max(st.px(34.0)) }
    }).collect();
    if widths.is_empty() { widths.push(st.px(80.0)); }
    let total_w: i32 = widths.iter().sum::<i32>() + sep * (widths.len() as i32 - 1).max(0);
    let mut x = right_x - total_w;
    let leftmost = x;
    for (i, p) in parts.iter().enumerate() {
        let w = widths[i];
        if style == 0 {
            let sh = RECT { left: x, top: cy - h / 2 + st.px(2.0), right: x + w, bottom: cy + h / 2 + st.px(2.0) };
            round_box(hdc, &sh, st.px(6.0), C_KEYCAP_SHADOW(), None);
        }
        let rc = RECT { left: x, top: cy - h / 2, right: x + w, bottom: cy + h / 2 };
        round_box(hdc, &rc, st.px(6.0), bg, Some(border));
        let mut rt = rc;
        rt.left += st.px(4.0);
        rt.right -= st.px(4.0);
        text_in(hdc, p, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_small, txt);
        x += w;
        if i + 1 < widths.len() {
            let mut rp = RECT { left: x, top: cy - h / 2, right: x + sep, bottom: cy + h / 2 };
            text_in(hdc, "+", &mut rp, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_small, C_MUTED());
            x += sep;
        }
    }
    leftmost
}

pub fn slot_of_row_id(id: u32) -> Option<ScSlot> {
    match id {
        BTN_ROW_SC_SAVE => Some(ScSlot::Save),
        BTN_ROW_SC_CANCEL => Some(ScSlot::Cancel),
        BTN_ROW_SC_DELETE => Some(ScSlot::Delete),
        BTN_ROW_SC_QUICK => Some(ScSlot::Quick),
        BTN_ROW_SC_ACTIVE => Some(ScSlot::ActiveNote),
        _ => None,
    }
}