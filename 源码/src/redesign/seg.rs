//! 统一分段选择器（界面语言、卡片主题等共用）：等宽文字按钮组 + 轨道底。
//! 布局阶段调用 `plan` 生成几何，`layout` 注册按钮，`draw` 绘制；页面不得再各自实现一套。
use crate::glass::GlassKind;
use crate::redesign::geom;
use crate::state::State;
use crate::theme::{C_ACCENT_TEXT, C_MUTED, C_ROW_BG, C_ROW_BORDER, C_ROW_HOVER, C_SURFACE, C_TITLE, round_box_g, text_in};
use crate::ui_types::{Btn, BtnKind};
use crate::win32::{HDC, RECT};

pub const TRACK_H: f32 = 30.0;
const PAD_X: f32 = 3.0;
const GAP_X: f32 = 2.0;
const PIECE_PAD_X: f32 = 14.0;
const PIECE_MIN_W: f32 = 42.0;

pub struct Piece { pub id: u32, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub label: String }
pub struct Plan { pub track: RECT, pub pieces: Vec<Piece> }

/// `right` 为控件右缘（通常为内容右界减 2px），`row_y/row_h` 为相对内容区顶部的行几何；
/// 分段器垂直居中于行内，水平按文字实际宽度从右往左排布。
pub fn plan(st: &State, right: i32, row_y: i32, row_h: i32, items: &[(u32, String)]) -> Plan {
    let pad = st.px(PAD_X);
    let gap = st.px(GAP_X);
    let widths: Vec<i32> = items.iter().map(|(_, l)| (geom::text_w(st, l, 12.5) + st.px(PIECE_PAD_X)).max(st.px(PIECE_MIN_W))).collect();
    let gap_n = items.len().saturating_sub(1) as i32;
    let total: i32 = widths.iter().sum::<i32>() + gap * gap_n + pad * 2;
    let tx = right - total;
    let th = st.px(TRACK_H);
    let ty = row_y + (row_h - th) / 2;
    let mut pieces = Vec::new();
    let mut sx = tx + pad;
    for (i, (id, label)) in items.iter().enumerate() {
        pieces.push(Piece { id: *id, x: sx, y: ty + pad, w: widths[i], h: th - pad * 2, label: label.clone() });
        sx += widths[i] + gap;
    }
    Plan { track: RECT { left: tx, top: ty, right: tx + total, bottom: ty + th }, pieces }
}

pub fn layout(st: &mut State, seg: &Plan, top: i32) {
    for p in &seg.pieces {
        st.buttons.push(Btn { x: p.x, y: top + p.y, w: p.w, h: p.h, id: p.id, label: "", kind: BtnKind::Custom, visible: true });
    }
}

pub fn draw(st: &State, hdc: HDC, seg: &Plan, top: i32, active_idx: i32) {
    let track = RECT { left: seg.track.left, top: seg.track.top + top, right: seg.track.right, bottom: seg.track.bottom + top };
    round_box_g(hdc, &track, st.px(10.0), C_ROW_BG(), None, GlassKind::Recessed);
    for (i, p) in seg.pieces.iter().enumerate() {
        let rc = geom::rect(p.x, p.y + top, p.w, p.h);
        let hov = geom::hovered_id(st, p.id);
        let on = i as i32 == active_idx;
        if on {
            round_box_g(hdc, &rc, st.px(7.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Control);
        } else if hov {
            round_box_g(hdc, &rc, st.px(7.0), C_ROW_HOVER(), None, GlassKind::SubtleHover);
        }
        let mut rt = rc;
        text_in(hdc, &p.label, &mut rt,
            crate::consts::DT_CENTER | crate::consts::DT_VCENTER | crate::consts::DT_SINGLELINE | crate::consts::DT_END_ELLIPSIS | crate::consts::DT_NOPREFIX,
            st.font_btn_sm, if on { C_ACCENT_TEXT() } else if hov { C_TITLE() } else { C_MUTED() });
    }
}