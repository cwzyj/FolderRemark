use crate::consts::{C_WHITE, DT_CALCRECT, DT_LEFT, DT_NOPREFIX, DT_WORDBREAK};
use crate::state::State;
use crate::theme::{C_TIP_DARK, C_WINDOW_BORDER, line, round_box, text_in};
use crate::ui_types::{Btn, info_row_id, row_desc};
use crate::ui_widgets::est_text_px;
use crate::win32::{HDC, RECT};

/// 绘制设置行的按需信息气泡：宽度按文案自适应，限制在内容区内，优先显示在 ⓘ 上方
pub fn draw_info_tooltip(st: &State, hdc: HDC, b: &Btn) {
    let Some(row_id) = info_row_id(b.id) else { return; };
    let desc = row_desc(st, row_id);
    if desc.trim().is_empty() { return; }
    let pad_x = st.px(11.0);
    let pad_y = st.px(8.0);
    let est = est_text_px(desc, 12.5 * st.scale).ceil() as i32;
    let tip_w = (est + pad_x * 2).clamp(st.px(140.0), st.px(300.0)).min(st.content_w().max(st.px(80.0)));
    let inner_w = (tip_w - pad_x * 2).max(st.px(40.0));
    let mut mr = RECT { left: 0, top: 0, right: inner_w, bottom: 0 };
    text_in(hdc, desc, &mut mr, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT, st.font_small, C_WHITE);
    let th = (mr.bottom - mr.top).max(st.px(16.0));
    let tip_h = th + pad_y * 2;
    let left_min = st.sidebar_px() + st.px(10.0);
    let right_max = st.cw - st.px(10.0);
    let anchor = b.x + b.w / 2;
    let tip_l = (anchor - tip_w / 2).clamp(left_min, (right_max - tip_w).max(left_min));
    let above = b.y - tip_h - st.px(7.0);
    let mut top = if above >= st.px(8.0) { above } else { b.y + b.h + st.px(7.0) };
    if top + tip_h > st.ch - st.px(8.0) {
        top = (st.ch - st.px(8.0) - tip_h).max(st.px(8.0));
    }
    let tip = RECT { left: tip_l, top, right: tip_l + tip_w, bottom: top + tip_h };
    round_box(hdc, &tip, st.px(8.0), C_TIP_DARK(), None);
    let mut tr = RECT { left: tip.left + pad_x, top: tip.top + pad_y, right: tip.right - pad_x, bottom: tip.bottom - pad_y };
    text_in(hdc, desc, &mut tr, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX, st.font_small, C_WHITE);
}

/// 无系统标题栏：主界面自绘 1px 窗口边框。
pub(crate) fn draw_window_border(hdc: HDC, w: i32, h: i32) {
    line(hdc, 0, 0, w - 1, 0, C_WINDOW_BORDER(), 1);
    line(hdc, 0, h - 1, w - 1, h - 1, C_WINDOW_BORDER(), 1);
    line(hdc, 0, 0, 0, h - 1, C_WINDOW_BORDER(), 1);
    line(hdc, w - 1, 0, w - 1, h - 1, C_WINDOW_BORDER(), 1);
}
