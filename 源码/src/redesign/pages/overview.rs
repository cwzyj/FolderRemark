//! 新版备注总览页：统一几何 + 顶部 6 组件/过滤条/列表/底部详情栏的布局与搜索框同步。
use crate::consts::{BTN_OV_CLEAR_TAG, BTN_OV_HEALTH_FILTER, BTN_OV_HISTORY_BACK, BTN_OV_HISTORY_RESTORE_BASE, BTN_OV_IMPORT, BTN_OV_ROW_BASE, BTN_OV_SCAN, BTN_OV_STALE_FILTER, BTN_OV_TAB_NOTES, BTN_OV_TAB_UNDO, BTN_OV_TAGCHIP_BASE};
use crate::i18n::tr;
use crate::noteindex::{note_paths_match, undo_log_len, undo_log_shared};
use crate::overview_actions::BTN_OV_EXPORT_MENU;
use crate::state::State;
use crate::theme::font_line_h;
use crate::ui_types::{Btn, BtnKind, Mode, Page};
use crate::ui_widgets::single_line_edit_rect;
use crate::win32::{GetDC, GetWindowTextLengthW, HDC, RECT, ReleaseDC};
use crate::redesign::geom;
use crate::redesign::pages::overview_draw;
use crate::overview_data::{overview_filtered_items, overview_history_items};
use crate::overview_health::{overview_health_map, overview_health_ready};

#[derive(Clone, Copy)]
pub struct OvMetrics {
    pub cx: i32, pub cw: i32,
    pub row1_y: i32, pub row1_h: i32,
    pub search_y: i32, pub search_h: i32,
    pub filter_y: i32, pub filter_h: i32,
    pub list_top: i32, pub list_bottom: i32,
    pub row_h: i32, pub row_pitch: i32,
    pub vis_slots: usize,
    pub detail_top: i32, pub detail_h: i32,
    pub hist_mode: bool,
}

pub struct TopBtn { pub id: u32, pub label: String, pub x: i32, pub w: i32, pub style: u8, pub badge: usize }

fn top_metrics(st: &State) -> OvMetrics {
    let px = |v: f32| st.px(v);
    let cx = st.content_x();
    let cw = st.content_w();
    let row1_y = geom::content_top(st);
    let row1_h = px(32.0);
    let search_y = row1_y + row1_h + px(8.0);
    let search_h = px(36.0);
    let filter_y = search_y + search_h + px(8.0);
    let filter_h = px(24.0);
    let list_top = filter_y + filter_h + px(8.0);
    let hist_mode = st.ov_history_mode.is_some() && !st.ov_tab_undo;
    let detail_h = if hist_mode { 0 } else { px(46.0) };
    let detail_top = geom::content_bottom(st) - detail_h;
    let list_bottom = if hist_mode { geom::content_bottom(st) } else { detail_top - px(8.0) };
    let (row_h, row_pitch) = if st.ov_tab_undo { (px(66.0), px(72.0)) } else { (px(56.0), px(62.0)) };
    let avail = list_bottom - list_top;
    let vis_slots = if avail >= row_h { (((avail + (row_pitch - row_h)) / row_pitch).max(1) as usize).min(24) } else { 1 };
    OvMetrics { cx, cw, row1_y, row1_h, search_y, search_h, filter_y, filter_h, list_top, list_bottom, row_h, row_pitch, vis_slots, detail_top, detail_h, hist_mode }
}

pub fn ov_metrics(st: &State) -> OvMetrics { top_metrics(st) }

/// 将一排按钮宽度平滑压进预算：优先在各自最小宽之上逐个 -1（从左到右公平压缩），
/// 极端窄窗/长译文下再兜底压到 floor，保证单行永不溢出、相邻间距恒定。
pub(crate) fn fit_widths(ws: &mut [i32], mins: &[i32], budget: i32, floor: i32) {
    let mut total: i32 = ws.iter().sum();
    let mut guard = 0;
    while total > budget && guard < 4000 {
        guard += 1;
        let mut changed = false;
        for i in 0..ws.len() {
            if total <= budget { break; }
            if ws[i] > mins[i] {
                ws[i] -= 1;
                total -= 1;
                changed = true;
            }
        }
        if !changed {
            if let Some((i, _)) = ws.iter().enumerate().filter(|(_, w)| **w > floor).max_by_key(|(_, w)| **w) {
                ws[i] -= 1;
                total -= 1;
            } else {
                break;
            }
        }
    }
}

fn top_plan(st: &State, m: &OvMetrics) -> Vec<TopBtn> {
    let undo_n = undo_log_len();
    let health_map = overview_health_map(st.hwnd);
    let health_n = if overview_health_ready() { health_map.len() } else { 0 };
    let defs: [(u32, String, u8, usize, f32, f32); 6] = [
        (BTN_OV_TAB_NOTES, tr("备注列表").to_string(), 0, 0, 10.0, 56.0),
        (BTN_OV_TAB_UNDO, tr("撤销中心").to_string(), 0, undo_n, 10.0, 56.0),
        (BTN_OV_HEALTH_FILTER, tr("备注体检").to_string(), 0, health_n, 10.0, 56.0),
        (BTN_OV_SCAN, tr("刷新扫描").to_string(), 1, 0, 10.0, 56.0),
        (BTN_OV_EXPORT_MENU, tr("导出备份").to_string(), 2, 0, 10.0, 56.0),
        (BTN_OV_IMPORT, tr("导入备份").to_string(), 2, 0, 10.0, 56.0),
    ];
    let gap = st.px(5.0).max(3);
    let mut ws = Vec::new();
    let mut mins = Vec::new();
    for (_, lbl, _, badge, pad, minw) in &defs {
        // 徽标预留宽度按实际文字实测：英文数字与中文同样按真实胶囊宽度算，极窄宽度下标签才不会被徽标压住
        let res = if *badge > 0 {
            let bs = badge.to_string();
            (geom::text_w(st, &bs, 11.0) + st.px(9.0)).max(st.px(18.0)) + st.px(6.0)
        } else { 0 };
        ws.push(geom::pill_w(st, lbl, 12.5, *pad, *minw) + res);
        mins.push(geom::text_w(st, lbl, 12.5) + st.px(6.0) + res);
    }
    let gaps = gap * (defs.len() as i32 - 1);
    fit_widths(&mut ws, &mins, m.cw - gaps, st.px(14.0));
    let mut x = m.cx;
    let mut out = Vec::new();
    for (i, (id, label, style, badge, _, _)) in defs.into_iter().enumerate() {
        out.push(TopBtn { id, label, x, w: ws[i], style, badge });
        x += ws[i] + gap;
    }
    out
}

pub fn search_has_query(st: &State) -> bool {
    !st.ov_search.is_null() && unsafe { GetWindowTextLengthW(st.ov_search) } > 0
}

fn search_edit_rect(st: &State, m: &OvMetrics) -> RECT {
    let px = |v: f32| st.px(v);
    let line_h = unsafe {
        let hdc = GetDC(st.hwnd);
        let h = if hdc.is_null() { 0 } else { font_line_h(hdc, st.font_ui) };
        if !hdc.is_null() { ReleaseDC(st.hwnd, hdc); }
        if h > 0 { h } else { px(19.0) }
    };
    let card = geom::rect(m.cx, m.search_y, m.cw, m.search_h);
    let right = if search_has_query(st) { px(40.0) } else { px(72.0) };
    single_line_edit_rect(&card, m.cx + px(40.0), m.cx + m.cw - right, line_h + px(4.0))
}

pub fn sync_overview_search_box(st: &mut State) {
    if st.mode != Mode::Config || st.ov_search.is_null() { return; }
    let animating = st.reveal.active();
    if st.page != Page::Overview {
        crate::wnd::place_popup_edit(st.ov_search, st.hwnd, &RECT { left: 0, top: 0, right: 1, bottom: 1 }, 2, false, animating);
        return;
    }
    let m = ov_metrics(st);
    let r = search_edit_rect(st, &m);
    let rad = crate::wnd::overview_search_radius(st.scale);
    // 搜索浮层与导入预览模态打开时隐藏，避免顶层 EDIT 压到浮层/模态之上
    let show = st.ov_import_preview.is_none() && !st.settings_search_open;
    crate::wnd::place_popup_edit(st.ov_search, st.hwnd, &r, rad, show, animating);
}

#[allow(clippy::too_many_arguments)] // 绘制/布局统一签名，参数均为几何或样式标量
fn push_btn(st: &mut State, id: u32, _label: &str, kind: BtnKind, x: i32, y: i32, w: i32, h: i32) {
    st.buttons.push(Btn { id, label: "", kind, x, y, w, h, visible: true });
}

pub fn layout(st: &mut State) {
    let m = ov_metrics(st);
    // 列表/筛选变化后让选中项始终落在可见结果内，保证行高亮与底部详情动作指向同一条备注
    if !st.ov_tab_undo && st.ov_history_mode.is_none() {
        let list = overview_filtered_items(st);
        if let Some(first) = list.first() {
            if !list.iter().any(|it| note_paths_match(&it.path, &st.ov_sel_path)) {
                st.ov_sel_path = first.path.clone();
            }
        }
    }
    let scale = st.scale;
    let px = move |v: f32| (v * scale).round() as i32;
    for b in top_plan(st, &m) {
        let kind = if b.style == 0 { BtnKind::Custom } else if b.style == 1 { BtnKind::Primary } else { BtnKind::Secondary };
        st.buttons.push(Btn { id: b.id, label: "", kind, x: b.x, y: m.row1_y, w: b.w, h: m.row1_h, visible: true });
    }
    if m.hist_mode {
        let hpath = st.ov_history_mode.clone().unwrap_or_default();
        let w = geom::pill_w(st, tr("← 返回列表"), 12.5, 12.0, 92.0);
        push_btn(st, BTN_OV_HISTORY_BACK, "← 返回列表", BtnKind::Secondary, m.cx, m.filter_y, w, m.filter_h);
        let hist = overview_history_items(&hpath, 30);
        let max_off = hist.len().saturating_sub(m.vis_slots.max(1));
        if st.ov_scroll > max_off { st.ov_scroll = max_off; }
        for i in 0..m.vis_slots {
            let idx = st.ov_scroll + i;
            if idx >= hist.len() { break; }
            let y = m.list_top + (i as i32) * m.row_pitch;
            push_btn(st, BTN_OV_ROW_BASE + i as u32, "历史版本", BtnKind::Custom, m.cx, y, m.cw, m.row_h);
            if !hist[idx].is_current {
                let rw = px(72.0);
                push_btn(st, BTN_OV_HISTORY_RESTORE_BASE + i as u32, "恢复此版", BtnKind::Secondary, m.cx + m.cw - px(12.0) - rw, y + px(14.0), rw, px(28.0));
            }
        }
        return;
    }

    // 过滤条：过时筛选 + 当前标签 + 统计（统计只绘制，不注册按钮）
    let stale_w = geom::pill_w(st, tr("只看可能过时"), 12.5, 12.0, 96.0) + st.px(16.0);
    push_btn(st, BTN_OV_STALE_FILTER, "只看可能过时", BtnKind::Custom, m.cx, m.filter_y, stale_w, m.filter_h);
    let mut fx = m.cx + stale_w + px(6.0);
    if !st.ov_filter_tag.is_empty() {
        let lbl = format!("× #{}", st.ov_filter_tag);
        let w = geom::pill_w(st, &lbl, 12.5, 11.0, 64.0).min(px(180.0));
        push_btn(st, BTN_OV_CLEAR_TAG, "清除标签", BtnKind::Custom, fx, m.filter_y, w, m.filter_h);
        fx += w + px(6.0);
    }
    let _ = fx;

    if st.ov_tab_undo {
        let entries = undo_log_shared();
        let max_off = entries.len().saturating_sub(m.vis_slots.max(1));
        if st.ov_scroll > max_off { st.ov_scroll = max_off; }
        for i in 0..m.vis_slots {
            if st.ov_scroll + i >= entries.len() { break; }
            let y = m.list_top + (i as i32) * m.row_pitch;
            push_btn(st, BTN_OV_ROW_BASE + i as u32, "撤销记录", BtnKind::Custom, m.cx, y, m.cw, m.row_h);
        }
    } else {
        let list = overview_filtered_items(st);
        let max_off = list.len().saturating_sub(m.vis_slots.max(1));
        if st.ov_scroll > max_off { st.ov_scroll = max_off; }
        for i in 0..m.vis_slots {
            if st.ov_scroll + i >= list.len() { break; }
            let y = m.list_top + (i as i32) * m.row_pitch;
            push_btn(st, BTN_OV_ROW_BASE + i as u32, "备注条目", BtnKind::Custom, m.cx, y, m.cw, m.row_h);
        }
    }

    // 底部详情栏
    {
        use crate::redesign::pages::overview_detail;
        let plan = overview_detail::build_plan(st, &m);
        for b in &plan.buttons {
            st.buttons.push(Btn { x: b.rc.left, y: b.rc.top, w: b.rc.right - b.rc.left, h: b.rc.bottom - b.rc.top, id: b.id, label: "", kind: if b.primary { BtnKind::Primary } else { BtnKind::Secondary }, visible: true });
        }
        for c in &plan.chips {
            st.buttons.push(Btn { id: BTN_OV_TAGCHIP_BASE + c.tag_idx as u32, label: "", kind: BtnKind::Custom, x: c.rc.left, y: c.rc.top, w: c.rc.right - c.rc.left, h: c.rc.bottom - c.rc.top, visible: true });
        }
    }
}

pub fn draw(st: &State, hdc: HDC) {
    let m = ov_metrics(st);
    overview_draw::draw(st, hdc, &m, &top_plan(st, &m));
}

