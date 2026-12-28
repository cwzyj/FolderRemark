//! 设置搜索浮层：Ctrl+F 打开，中文/英文/拼音首字母匹配，↑↓ 选择，Enter 跳转页面/页签并滚动高亮目标控件。

use core::ptr::null;
use crate::consts::{BTN_SEARCH_RES_BASE, SW_HIDE, SW_SHOW, WM_SETTEXT};
use crate::editor::get_edit_text;
use crate::i18n::{tr, trf};
use crate::redesign::{geom, settings_index::{search, Hit}};
use crate::state::State;
use crate::theme::{line, round_box, round_box_fa, text_in, C_ACCENT, C_MUTED, C_NAV_ACTIVE_BG, C_ROW_BORDER, C_ROW_HOVER, C_SURFACE, C_TITLE};
use crate::ui_types::{Btn, BtnKind};
use crate::win32::{HDC, InvalidateRect, RECT, SendMessageW, SetFocus, ShowWindow};

const ROW_H: f32 = 50.0;
const FOOT_H: f32 = 26.0;

pub struct SearchGeom { pub palette: RECT, pub edit: RECT, pub rows_top: i32, pub row_h: i32, pub inner_w: i32, pub max_rows: usize }

pub fn query(st: &State) -> String {
    if st.settings_search.is_null() { String::new() } else { get_edit_text(st.settings_search) }
}

pub fn results(st: &State) -> Vec<&'static Hit> {
    search(&query(st))
}

pub fn geom_for(st: &State, q: &str, n_rows: usize) -> SearchGeom {
    let cx = st.content_x();
    let cw = st.content_w();
    let w = cw.min(st.px(540.0)).max(st.px(260.0));
    let x = cx + (cw - w) / 2;
    let top = geom::content_top(st) + st.px(14.0);
    let edit = geom::rect(x + st.px(14.0), top + st.px(12.0), w - st.px(28.0), st.px(34.0));
    let rows = if q.trim().is_empty() { 1 } else { n_rows.max(1) as i32 };
    let row_h = st.px(ROW_H);
    let rows_top = edit.bottom + st.px(8.0);
    let base_h = (rows_top - top) + st.px(6.0) + st.px(FOOT_H);
    let avail = (geom::content_bottom(st) - top - st.px(6.0)).max(st.px(160.0));
    let max_rows = (((avail - base_h) / row_h.max(1)).max(1)) as usize;
    let h = (base_h + rows * row_h).min(avail.max(base_h + row_h));
    let palette = geom::rect(x, top, w, h);
    SearchGeom { palette, edit, rows_top, row_h, inner_w: w - st.px(16.0), max_rows }
}

/// 浮层布局：按结果数注册按钮，并把原生 EDIT 移动到搜索框位置/按打开状态显隐。
pub fn layout(st: &mut State) {
    if !st.settings_search_open {
        if !st.settings_search.is_null() {
            unsafe { ShowWindow(st.settings_search, SW_HIDE); }
        }
        return;
    }
    let q = query(st);
    let list = search(&q);
    let g = geom_for(st, &q, list.len());
    st.hover = None;
    if !st.settings_search.is_null() {
        crate::wnd::place_popup_edit(st.settings_search, st.hwnd, &g.edit, crate::wnd::settings_search_radius(st.scale), true, st.reveal.active());
    }
    for i in 0..list.len().min(g.max_rows) {
        let y = g.rows_top + i as i32 * g.row_h;
        st.buttons.push(Btn {
            x: g.palette.left + st.px(8.0), y, w: g.inner_w, h: g.row_h - st.px(4.0),
            id: BTN_SEARCH_RES_BASE + i as u32, label: "", kind: BtnKind::Custom, visible: true,
        });
    }
}

pub fn open(st: &mut State) {
    if st.hwnd.is_null() || st.settings_search.is_null() || st.ov_import_preview.is_some() { return; }
    if unsafe { crate::win32::IsWindowVisible(st.hwnd) == 0 } { return; }
    if st.settings_search_open {
        unsafe { SetFocus(st.settings_search); }
        return;
    }
    st.settings_search_open = true;
    st.settings_search_sel = 0;
    st.settings_search_highlight = None;
    unsafe {
        let e = crate::win32::wide("");
        SendMessageW(st.settings_search, WM_SETTEXT, 0, e.as_ptr() as isize);
    }
    st.layout();
    unsafe {
        crate::win32::ShowWindow(st.settings_search, SW_SHOW);
        SetFocus(st.settings_search);
        InvalidateRect(st.hwnd, null(), 0);
    }
}

pub fn close(st: &mut State, refocus: bool) {
    if !st.settings_search_open { return; }
    st.settings_search_open = false;
    if !st.settings_search.is_null() {
        unsafe { ShowWindow(st.settings_search, SW_HIDE); }
    }
    if refocus && !st.hwnd.is_null() {
        unsafe { SetFocus(st.hwnd); }
    }
    st.layout();
    if !st.hwnd.is_null() {
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
    }
}

pub fn move_sel(st: &mut State, delta: i32) {
    let q = query(st);
    let list = search(&q);
    let g = geom_for(st, &q, list.len());
    let n = list.len().min(g.max_rows);
    if n == 0 { return; }
    let cur = st.settings_search_sel.min(n - 1) as i32;
    st.settings_search_sel = (cur + delta).rem_euclid(n as i32) as usize;
    if !st.hwnd.is_null() {
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
    }
}

pub fn jump_selected(st: &mut State) {
    let q = query(st);
    let list = search(&q);
    let g = geom_for(st, &q, list.len());
    let n = list.len().min(g.max_rows);
    if n == 0 { return; }
    let idx = st.settings_search_sel.min(n - 1);
    apply_hit(st, list[idx]);
}

/// 关闭浮层后切换页面/页签，滚动页面让目标控件进入视口并给出短暂定位反馈。
pub fn apply_hit(st: &mut State, hit: &Hit) {
    st.settings_search_open = false;
    if !st.settings_search.is_null() {
        unsafe { ShowWindow(st.settings_search, SW_HIDE); }
    }
    if !st.hwnd.is_null() {
        unsafe { SetFocus(st.hwnd); }
    }
    if st.page != hit.page {
        crate::actions_kernel::switch_page(st, hit.page);
    } else {
        st.page_scroll = 0;
        st.ap_scroll = 0;
        st.layout();
    }
    if let Some(tab) = hit.ap_tab {
        if st.ap_tab != tab {
            let (ox, ow) = crate::redesign::pages::appearance::indicator_geom(st);
            st.ap_ind.start(ox, ow);
            st.ap_tab = tab;
            st.ap_scroll = 0;
            st.page_scroll = 0;
            st.ensure_timer();
            st.layout();
        }
    }
    let target = hit.target;
    if let Some(rc) = st.buttons.iter().find(|b| b.id == target).map(|b| RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h }) {
        let top = geom::content_top(st);
        let desired = (rc.top - top - st.px(86.0)).clamp(0, st.page_scroll_max);
        if desired != st.page_scroll {
            st.page_scroll = desired;
            st.layout();
        }
        st.settings_search_highlight = Some(target);
    }
    st.status = trf("已定位到设置：{}", &[hit.title]);
    st.status_ok = true;
    st.pressed = None;
    st.hover = None;
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

pub fn draw_highlight(st: &State, hdc: HDC) {
    let Some(id) = st.settings_search_highlight else { return };
    let Some(b) = st.buttons.iter().find(|b| b.id == id && b.visible) else { return };
    let pad = st.px(3.0);
    let l = b.x - pad;
    let t = b.y - pad;
    let r = b.x + b.w + pad;
    let bt = b.y + b.h + pad;
    let col = C_ACCENT();
    let th = st.px(2.0).max(2);
    line(hdc, l, t, r, t, col, th);
    line(hdc, l, bt, r, bt, col, th);
    line(hdc, l, t, l, bt, col, th);
    line(hdc, r, t, r, bt, col, th);
}

pub fn draw_overlay(st: &State, hdc: HDC) {
    // 快捷搜索面板是覆盖全窗的实体浮层，内部按不透明画法绘制（不复用主窗玻璃材质）
    crate::glass::with_glass_draw_off(|| draw_overlay_inner(st, hdc));
}

fn draw_overlay_inner(st: &State, hdc: HDC) {
    if !st.settings_search_open { return; }
    let q = query(st);
    let list = search(&q);
    let g = geom_for(st, &q, list.len());
    round_box_fa(hdc, &g.palette, st.px(14.0), C_SURFACE(), Some(C_ROW_BORDER()), Some(255));
    let input_outline = RECT { left: g.edit.left - st.px(2.0), top: g.edit.top - st.px(2.0), right: g.edit.right + st.px(2.0), bottom: g.edit.bottom + st.px(2.0) };
    round_box_fa(hdc, &input_outline, st.px(10.0), C_SURFACE(), Some(C_ACCENT()), Some(255));
    let vis_n = list.len().min(g.max_rows);
    let sel = st.settings_search_sel.min(vis_n.saturating_sub(1));
    if q.trim().is_empty() {
        let mut rt = geom::rect(g.palette.left + st.px(16.0), g.rows_top + st.px(4.0), g.inner_w - st.px(8.0), g.row_h - st.px(8.0));
        text_in(hdc, tr("输入设置名称、英文别名或拼音首字母（如 glass、mbl、kjss）"), &mut rt, crate::consts::DT_LEFT | crate::consts::DT_VCENTER | crate::consts::DT_SINGLELINE | crate::consts::DT_END_ELLIPSIS | crate::consts::DT_NOPREFIX, st.font_small, C_MUTED());
    } else if list.is_empty() {
        let mut rt = geom::rect(g.palette.left + st.px(16.0), g.rows_top + st.px(4.0), g.inner_w - st.px(8.0), g.row_h - st.px(8.0));
        text_in(hdc, tr("没有匹配的设置项，换个关键词或拼音首字母试试"), &mut rt, crate::consts::DT_LEFT | crate::consts::DT_VCENTER | crate::consts::DT_SINGLELINE | crate::consts::DT_END_ELLIPSIS | crate::consts::DT_NOPREFIX, st.font_small, C_MUTED());
    } else {
        for (i, h) in list.iter().take(g.max_rows).enumerate() {
            let y = g.rows_top + i as i32 * g.row_h;
            let rr = geom::rect(g.palette.left + st.px(8.0), y, g.inner_w, g.row_h - st.px(4.0));
            if y + g.row_h > g.rows_top + g.max_rows as i32 * g.row_h { break; }
            let on = i == sel;
            if on {
                round_box(hdc, &rr, st.px(9.0), C_NAV_ACTIVE_BG(), None);
                let strip = geom::rect(rr.left + st.px(4.0), rr.top + st.px(11.0), st.px(3.0), (rr.bottom - rr.top) - st.px(22.0));
                round_box(hdc, &strip, st.px(1.5), C_ACCENT(), None);
            } else if geom::hovered_id(st, BTN_SEARCH_RES_BASE + i as u32) {
                round_box(hdc, &rr, st.px(9.0), C_ROW_HOVER(), None);
            }
            let mut rt = RECT { left: rr.left + st.px(16.0), top: rr.top + st.px(4.0), right: rr.right - st.px(10.0), bottom: rr.top + st.px(27.0) };
            text_in(hdc, h.title, &mut rt, crate::consts::DT_LEFT | crate::consts::DT_VCENTER | crate::consts::DT_SINGLELINE | crate::consts::DT_END_ELLIPSIS | crate::consts::DT_NOPREFIX, st.font_btn_sm, C_TITLE());
            let mut rg = RECT { left: rr.left + st.px(16.0), top: rr.top + st.px(25.0), right: rr.right - st.px(10.0), bottom: rr.bottom - st.px(3.0) };
            text_in(hdc, h.group, &mut rg, crate::consts::DT_LEFT | crate::consts::DT_VCENTER | crate::consts::DT_SINGLELINE | crate::consts::DT_END_ELLIPSIS | crate::consts::DT_NOPREFIX, st.font_tiny, C_MUTED());
        }
    }
    let foot_y = (g.palette.bottom - st.px(FOOT_H)).max(g.rows_top);
    let mut rf = RECT { left: g.palette.left + st.px(16.0), top: foot_y, right: g.palette.right - st.px(16.0), bottom: g.palette.bottom - st.px(2.0) };
    let hint = if list.is_empty() { tr("Esc 关闭").to_string() } else {
        let n = list.len().to_string();
        trf("共 {} 项 · ↑↓ 选择 · Enter 定位 · Esc 关闭", &[n.as_str()])
    };
    text_in(hdc, &hint, &mut rf, crate::consts::DT_LEFT | crate::consts::DT_VCENTER | crate::consts::DT_SINGLELINE | crate::consts::DT_END_ELLIPSIS | crate::consts::DT_NOPREFIX, st.font_tiny, C_MUTED());
}

/// 供点击结果行时调用：命中则选中并跳转。
pub fn click_result(st: &mut State, id: u32) -> bool {
    if !(BTN_SEARCH_RES_BASE..BTN_SEARCH_RES_BASE + 7).contains(&id) { return false; }
    st.settings_search_sel = (id - BTN_SEARCH_RES_BASE) as usize;
    jump_selected(st);
    true
}