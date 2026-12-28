//! 新版主界面统一几何/滚动工具：所有页面共用同一组页头、页脚、内容区与整页滚动规则。
use core::ptr::null;
use crate::state::State;
use crate::ui_types::{Btn, BtnKind, info_id_for_row, Mode, Page, page_index};
use crate::ui_widgets::est_text_px;
use crate::win32::{InvalidateRect, RECT};

/// ⓘ 提示统一标准：尺寸 16 逻辑像素、与标签文字的真实右缘间距 6 逻辑像素。
pub const INFO_SIZE: f32 = 16.0;
pub const INFO_GAP: f32 = 6.0;

/// 设置页行卡片水平内边距统一标准（逻辑像素）：
/// 行卡片铺满内容宽，行内文字、开关、步进器、ⓘ、分隔线距卡片左右外缘一律 12px。
/// 页面必须通过 `row_left/row_right` 取行内左右界线，禁止再写 `cx + 2 / cx + cw - 2`（悬停卡片出现时会贴边）。
pub const ROW_PAD_X: f32 = 12.0;

pub fn row_left(st: &State, row_x: i32) -> i32 { row_x + st.px(ROW_PAD_X) }

pub fn row_right(st: &State, row_x: i32, row_w: i32) -> i32 {
    (row_x + row_w - st.px(ROW_PAD_X)).max(row_left(st, row_x) + 1)
}

/// 设置行标签文字带（top, height）：普通行占满整行、文字居中；带步进器的行只占上方 28px 控件带
/// （top = row_y + 5px），与连体步进器同一中线，标签与 ⓘ 都不得按整行高度或自带偏移摆放。
pub fn row_label_band(st: &State, row_y: i32, row_h: i32, with_stepper: bool) -> (i32, i32) {
    if with_stepper { (row_y + st.px(5.0), st.px(28.0)) } else { (row_y, row_h) }
}

/// 行内 ⓘ 按钮几何唯一构造函数（页面只允许走这里，不许各自用估算宽度/固定偏移 push）。
/// `label_x`/`band_top`/`band_h` 必须与该行标签 `text_in` 的矩形左缘与上下缘完全一致：
/// 水平 = 标签真实 GDI+ 测宽右缘 + 6px；垂直 = 标签文字带垂直中线，保证 ⓘ 紧跟文字且与文字同一水平线。
pub fn info_btn(st: &State, row_id: u32, label: &str, label_x: i32, band_top: i32, band_h: i32) -> Btn {
    let tw = crate::theme::text_width_font(st.font_label, label);
    let iw = st.px(INFO_SIZE);
    let ix = label_x + tw + st.px(INFO_GAP);
    let iy = band_top + (band_h - iw) / 2;
    Btn { x: ix, y: iy, w: iw, h: iw, id: info_id_for_row(row_id), label: "i", kind: BtnKind::Info, visible: true }
}

/// 页头下方内容区起点（逻辑像素）。
pub fn content_top(st: &State) -> i32 { st.px(68.0) }

/// 页脚顶边 y：底部固定状态栏高约 30。
pub fn footer_y(st: &State) -> i32 { st.ch - st.px(30.0) }

/// 内容区可绘制/可点击的下边界（页脚上方留 8px）。
pub fn content_bottom(st: &State) -> i32 { footer_y(st) - st.px(8.0) }

/// 统一按钮测宽：真实文字估算宽 + 左右内边距（最少 min_w）。
pub fn text_w(st: &State, s: &str, font_px: f32) -> i32 {
    // 估算值对半粗体（500/600）与中文字形略偏窄，统一加 8% 安全余量，避免胶囊/标签文字被省略号误截。
    ((est_text_px(s, font_px * st.scale) * 1.08).ceil() as i32) + 1
}

pub fn pill_w(st: &State, s: &str, font_px: f32, pad_x: f32, min_w: f32) -> i32 {
    (st.px(min_w)).max(text_w(st, s, font_px) + st.px(pad_x * 2.0))
}

pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w.max(0), bottom: y + h.max(0) }
}

pub fn r(right: i32, bottom: i32) -> RECT { RECT { left: right, top: bottom, right, bottom } }

/// 整页滚动收尾：按内容总底边夹取 `page_scroll`，再把本页新注册的按钮整体上移，
/// 同时把完全滚出内容视口的按钮标为不可见，避免页头/页脚下方出现“幽灵命中区”。
pub fn finish_scroll(st: &mut State, start_idx: usize, clip_top: i32, content_end: i32) {
    finish_scroll_to(st, start_idx, clip_top, content_end, content_bottom(st));
}

/// 同 finish_scroll，但可指定列表视口下界（如模块页底部固定动作栏上方）。
pub fn finish_scroll_to(st: &mut State, start_idx: usize, clip_top: i32, content_end: i32, view_bottom: i32) {
    let max = (content_end - view_bottom).max(0);
    st.page_scroll_max = max;
    st.page_scroll = st.page_scroll.clamp(0, max);
    let off = -st.page_scroll;
    for b in st.buttons.iter_mut().skip(start_idx) {
        b.y += off;
        if b.y < clip_top || b.y + b.h > view_bottom {
            b.visible = false;
        }
    }
}

/// 滚轮：设置页整页滚动（总览页仍走列表翻页逻辑，返回 false 交回旧分支）。
pub fn on_wheel(st: &mut State, delta: i32) -> bool {
    if st.mode != Mode::Config || st.page == Page::Overview || delta == 0 {
        return false;
    }
    if st.page_scroll_max <= 0 { return true; }
    let step = st.px(52.0);
    let next = (st.page_scroll - delta.signum() * step).clamp(0, st.page_scroll_max);
    if next != st.page_scroll {
        st.page_scroll = next;
        st.layout();
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
    }
    true
}

pub fn find_btn_idx(st: &State, id: u32) -> Option<usize> {
    st.buttons.iter().position(|b| b.id == id && b.visible)
}

pub fn hovered_id(st: &State, id: u32) -> bool {
    match (st.hover, find_btn_idx(st, id)) {
        (Some(hi), Some(bi)) => hi == bi,
        _ => false,
    }
}

pub fn pressed_id(st: &State, id: u32) -> bool {
    match (st.pressed, find_btn_idx(st, id)) {
        (Some(pi), Some(bi)) => pi == bi,
        _ => false,
    }
}

// ---------- 侧栏统一几何（layout 注册按钮与 shell 绘制共用，禁止两处各写一套） ----------
pub const NAV_TOP_LOGICAL: f32 = 76.0;
pub const NAV_H_LOGICAL: f32 = 40.0;
pub const NAV_GAP_LOGICAL: f32 = 2.0;
pub const NAV_X_LOGICAL: f32 = 12.0;

pub fn nav_rect(st: &State, p: Page) -> RECT {
    let sw = st.sidebar_px();
    let x = st.px(NAV_X_LOGICAL);
    let w = (sw - x * 2).max(10);
    let h = st.px(NAV_H_LOGICAL);
    let step = h + st.px(NAV_GAP_LOGICAL);
    let y = st.px(NAV_TOP_LOGICAL) + page_index(p) as i32 * step;
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn dark_mode_rect(st: &State) -> RECT {
    let sw = st.sidebar_px();
    let x = st.px(12.0);
    let w = (sw - x * 2).max(10);
    let h = st.px(34.0);
    let y = st.ch - st.px(48.0) - h;
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}
