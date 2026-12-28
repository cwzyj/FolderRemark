use crate::ui_types::Btn;
use crate::win32::RECT;

pub fn btn_rect(b: &Btn) -> RECT { RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h } }

// ---------- 统一相对布局原语：所有页面/控件用实际 RECT 推导，不重复写死绝对坐标 ----------

/// 在容器矩形内垂直居中的定高矩形（保留容器的左右边界）。
pub fn rect_center_v(outer: &RECT, h: i32) -> RECT {
    let oh = (outer.bottom - outer.top).max(0);
    let hh = h.clamp(0, oh);
    let top = outer.top + (oh - hh) / 2;
    RECT { left: outer.left, top, right: outer.right, bottom: top + hh }
}

/// 单行 EDIT 的规范矩形：按字体真实行高定高并在卡片容器内垂直居中。
/// 原生单行 EDIT 文字顶对齐，直接拿整张卡片高度会导致点击后光标贴在顶部。
pub fn single_line_edit_rect(outer: &RECT, left: i32, right: i32, line_h: i32) -> RECT {
    let row = RECT { left, top: outer.top, right, bottom: outer.bottom };
    let mut r = rect_center_v(&row, line_h.max(1));
    r.left = left;
    r.right = right;
    r
}

pub fn est_text_px(label: &str, font_px: f32) -> f32 {
    label.chars().map(|c| if c == ' ' { 0.35 } else if c.is_ascii() { 0.62 } else { 1.0 }).sum::<f32>() * font_px
}