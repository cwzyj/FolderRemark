//! 外观与卡片页外壳：顶部 3 个文字页签 + 220ms 滑动下划线指示器 + 按页签分发到 tab0 / 模块列表。
use crate::consts::{BTN_AP_TAB_BASE, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER};
use crate::i18n::tr;
use crate::state::State;
use crate::glass::GlassKind;
use crate::theme::{C_ACCENT, C_ACCENT_TEXT, C_MUTED, C_ROW_BORDER, C_TITLE, gp_clip_reset, gp_clip_set, line, round_box_g, text_in};
use crate::ui_types::{Btn, BtnKind};
use crate::win32::{HDC, IntersectClipRect, RECT, RestoreDC, SaveDC};
use crate::redesign::geom;
use crate::redesign::pages::{appearance_mod, appearance_tab0};

pub const TABBAR_H: f32 = 42.0;
fn tab_labels() -> [&'static str; 3] { ["界面与外观", "主界面模块", "卡片与小窗"] }

pub type TabRects = [(u32, RECT, &'static str, i32); 3];

/// 页签几何：原型 `.tab { padding: 4px 1px; gap: 26px }`，点击区在文字两侧各留 7px 热区。
/// 固定 3 页签栈数组，零堆分配，不再每次 layout/draw 新建 Vec。
fn tab_rects(st: &State) -> TabRects {
    let cx = st.content_x();
    let y = geom::content_top(st);
    let h = st.px(34.0);
    let gap = st.px(26.0) - st.px(14.0);
    let pad = st.px(7.0);
    let labels = tab_labels();
    let mut x = cx - pad;
    std::array::from_fn(|i| {
        let lbl = labels[i];
        let tw = geom::text_w(st, tr(lbl), 13.5);
        let rc = geom::rect(x, y, tw + pad * 2, h);
        x += tw + pad * 2 + gap;
        (BTN_AP_TAB_BASE + i as u32, rc, lbl, tw)
    })
}

#[inline]
fn tab_indicator(st: &State, tabs: &TabRects) -> (f32, f32) {
    if let Some((_, rc, _, tw)) = tabs.get(st.ap_tab as usize) {
        let w = (*tw).max(st.px(14.0));
        let x = rc.left + ((rc.right - rc.left - w) / 2).max(0);
        (x as f32, w as f32)
    } else {
        (st.content_x() as f32, 0.0)
    }
}

/// 当前选中页签下划线目标位置（布局逻辑像素）；切换页签前由事件层取旧值作为动画起点。
pub fn indicator_geom(st: &State) -> (f32, f32) { tab_indicator(st, &tab_rects(st)) }
pub fn base_top(st: &State) -> i32 { geom::content_top(st) + st.px(TABBAR_H) + st.px(4.0) }

pub fn layout(st: &mut State) {
    st.ap_scroll = 0;
    if st.ap_tab == 0 { appearance_tab0::layout(st, base_top(st) + st.px(2.0)); }
    else { appearance_mod::layout(st, base_top(st) + st.px(2.0)); }
    for (id, rc, lbl, _) in tab_rects(st) {
        st.buttons.push(Btn { id, x: rc.left, y: rc.top, w: rc.right - rc.left, h: rc.bottom - rc.top, label: lbl, kind: BtnKind::Custom, visible: true });
    }
}

pub fn draw(st: &State, hdc: HDC) {
    let cx = st.content_x();
    let cw = st.content_w();
    let ty = geom::content_top(st);
    let tabs = tab_rects(st);
    for (i, (id, rc, lbl, _)) in tabs.iter().enumerate() {
        let on = st.ap_tab == i as u8;
        let hov = geom::hovered_id(st, *id);
        let mut rt = *rc;
        text_in(hdc, tr(lbl), &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm,
            if on { C_ACCENT_TEXT() } else if hov { C_TITLE() } else { C_MUTED() });
    }
    // 底部分隔线 + 当前页签下划线（按 220ms 缓动从旧页签滑到新页签）
    let line_y = ty + st.px(37.0);
    line(hdc, cx, line_y, cx + cw, line_y, C_ROW_BORDER(), 1);
    let (tx, tw) = tab_indicator(st, &tabs);
    let (ax, aw) = st.ap_ind.at(tx, tw);
    let uh = st.px(2.5).max(2);
    let ur = geom::rect(ax.round() as i32, line_y - uh / 2, aw.round() as i32, uh);
    round_box_g(hdc, &ur, uh / 2, C_ACCENT(), None, GlassKind::Flat);
    // 页签栏吸顶：滚动内容裁剪到页签栏下方，避免设置行从页签/标题下面穿出来叠字
    let base = base_top(st) + st.px(2.0);
    let clip = RECT { left: st.sidebar_px(), top: base_top(st), right: st.cw, bottom: geom::content_bottom(st) };
    unsafe {
        let saved = SaveDC(hdc);
        IntersectClipRect(hdc, clip.left, clip.top, clip.right, clip.bottom);
        gp_clip_set(&clip);
        if st.ap_tab == 0 { appearance_tab0::draw(st, hdc, base); }
        else { appearance_mod::draw(st, hdc, base); }
        gp_clip_reset();
        if saved != 0 { RestoreDC(hdc, saved); }
    }
}