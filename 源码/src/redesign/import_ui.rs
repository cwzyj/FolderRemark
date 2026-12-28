//! 导入备份差异预览模态面板：按 新增 / 覆盖 / 无变化 / 跳过 分类列出条目，支持翻页滚动与确认/取消。

use crate::backup::{ImportAction, ImportPlan};
use crate::consts::{
    BTN_IMPORT_CANCEL, BTN_IMPORT_CONFIRM, BTN_IMPORT_DOWN, BTN_IMPORT_UP, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
};
use crate::i18n::{tr, trf};
use crate::redesign::{geom, kit};
use crate::state::State;
use crate::theme::{
    line, round_box, round_box_fa, text_in, text_width_px, C_AMBER, C_AMBER_BG, C_DANGER_BG, C_DANGER_TEXT, C_DIVIDER, C_GREEN_TEXT,
    C_MUTED, C_PILL_BG, C_ROW_BG, C_ROW_BORDER, C_SUCCESS_BG, C_SURFACE, C_TITLE,
};
use crate::ui_types::{Btn, BtnKind};
use crate::win32::{HDC, RECT};

const HEAD_H: f32 = 92.0;
const FOOT_H: f32 = 60.0;
const ROW_H: f32 = 46.0;

pub struct ImportGeom {
    pub modal: RECT,
    pub list: RECT,
    pub row_h: i32,
    pub cancel: RECT,
    pub confirm: RECT,
    pub up: RECT,
    pub down: RECT,
}

pub fn geom(st: &State) -> Option<ImportGeom> {
    st.ov_import_preview.as_ref()?;
    let cx = st.content_x();
    let cw = st.content_w();
    let top = geom::content_top(st);
    let bot = geom::content_bottom(st);
    let ch = (bot - top).max(0);
    let w = (cw - st.px(28.0)).min(st.px(680.0)).max(st.px(300.0));
    let h = (ch - st.px(24.0)).min(st.px(560.0)).max(st.px(220.0));
    let x = cx + (cw - w) / 2;
    let y = top + (ch - h) / 2;
    let modal = geom::rect(x, y, w, h);
    let list = RECT {
        left: modal.left + st.px(14.0), top: modal.top + st.px(HEAD_H),
        right: modal.right - st.px(14.0), bottom: modal.bottom - st.px(FOOT_H),
    };
    let by = modal.bottom - st.px(46.0);
    let bh = st.px(32.0);
    let confirm = RECT { left: modal.right - st.px(18.0) - st.px(140.0), top: by, right: modal.right - st.px(18.0), bottom: by + bh };
    let cancel = RECT { left: confirm.left - st.px(10.0) - st.px(74.0), top: by, right: confirm.left - st.px(10.0), bottom: by + bh };
    let up = RECT { left: modal.left + st.px(18.0), top: by, right: modal.left + st.px(48.0), bottom: by + bh };
    let down = RECT { left: up.right + st.px(6.0), top: by, right: up.right + st.px(6.0) + st.px(30.0), bottom: by + bh };
    Some(ImportGeom { modal, list, row_h: st.px(ROW_H), cancel, confirm, up, down })
}

fn visible_rows(g: &ImportGeom) -> usize {
    (((g.list.bottom - g.list.top) / g.row_h.max(1)).max(1)) as usize
}

pub fn max_scroll(st: &State) -> usize {
    let Some(g) = geom(st) else { return 0 };
    let Some(p) = st.ov_import_preview.as_ref() else { return 0 };
    p.entries.len().saturating_sub(visible_rows(&g))
}

pub fn layout(st: &mut State) {
    let Some(g) = geom(st) else { return };
    let maxs = max_scroll(st);
    if st.ov_import_scroll > maxs { st.ov_import_scroll = maxs; }
    let push = |st: &mut State, rc: RECT, id: u32| {
        st.buttons.push(Btn { x: rc.left, y: rc.top, w: rc.right - rc.left, h: rc.bottom - rc.top, id, label: "", kind: BtnKind::Custom, visible: true });
    };
    push(st, g.cancel, BTN_IMPORT_CANCEL);
    push(st, g.confirm, BTN_IMPORT_CONFIRM);
    if maxs > 0 {
        push(st, g.up, BTN_IMPORT_UP);
        push(st, g.down, BTN_IMPORT_DOWN);
    }
}

pub fn scroll_by(st: &mut State, delta: i32) {
    let maxs = max_scroll(st) as i32;
    let next = (st.ov_import_scroll as i32 + delta).clamp(0, maxs) as usize;
    if next != st.ov_import_scroll {
        st.ov_import_scroll = next;
        if !st.hwnd.is_null() { unsafe { crate::win32::InvalidateRect(st.hwnd, core::ptr::null(), 0); } }
    }
}

fn one_line(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(160));
    for (i, ch) in s.chars().enumerate() {
        if i >= 120 { out.push('…'); break; }
        out.push(if ch == '\n' || ch == '\r' || ch == '\t' { ' ' } else { ch });
    }
    out
}

fn action_style(a: ImportAction) -> (&'static str, u32, u32) {
    match a {
        ImportAction::Create => ("新增", C_SUCCESS_BG(), C_GREEN_TEXT()),
        ImportAction::Overwrite => ("覆盖", C_AMBER_BG(), C_AMBER()),
        ImportAction::Unchanged => ("无变化", C_PILL_BG(), C_MUTED()),
        ImportAction::Missing => ("跳过", C_DANGER_BG(), C_DANGER_TEXT()),
    }
}

fn pressed_id(st: &State, id: u32) -> bool {
    st.pressed.and_then(|i| st.buttons.get(i)).map(|b| b.id == id).unwrap_or(false)
}

fn draw_row(st: &State, hdc: HDC, g: &ImportGeom, plan: &ImportPlan, idx: usize, row: i32) {
    let Some(e) = plan.entries.get(idx) else { return };
    let y = g.list.top + row * g.row_h;
    let rr = geom::rect(g.list.left + st.px(2.0), y + st.px(2.0), g.list.right - g.list.left - st.px(4.0), g.row_h - st.px(4.0));
    round_box(hdc, &rr, st.px(9.0), C_ROW_BG(), None);
    let (label, bg, fg) = action_style(e.action);
    let bw = text_width_px(hdc, st.font_tiny, label) + st.px(18.0);
    let br = RECT { left: rr.left + st.px(10.0), top: rr.top + (rr.bottom - rr.top - st.px(22.0)) / 2, right: rr.left + st.px(10.0) + bw, bottom: rr.top + (rr.bottom - rr.top - st.px(22.0)) / 2 + st.px(22.0) };
    kit::draw_pill_text(st, hdc, br, label, bg, fg);
    let tx = br.right + st.px(10.0);
    let mut rp = RECT { left: tx, top: rr.top + st.px(4.0), right: rr.right - st.px(10.0), bottom: rr.top + st.px(23.0) };
    text_in(hdc, &e.path, &mut rp, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS, st.font_small, C_TITLE());
    let sub = match e.action {
        ImportAction::Create => format!("新备注：{}", one_line(&e.note)),
        ImportAction::Overwrite => format!("{}  →  {}", one_line(&e.old_note), one_line(&e.note)),
        ImportAction::Unchanged => format!("已是此内容，无需写入：{}", one_line(&e.note)),
        ImportAction::Missing => format!("目标文件夹不存在，将跳过：{}", one_line(&e.note)),
    };
    let mut rs = RECT { left: tx, top: rr.top + st.px(22.0), right: rr.right - st.px(10.0), bottom: rr.bottom - st.px(2.0) };
    text_in(hdc, &sub, &mut rs, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS, st.font_tiny, C_MUTED());
}

pub fn draw_overlay(st: &State, hdc: HDC) {
    // 导入预览是实体模态窗，内部按不透明画法绘制（不复用主窗玻璃材质）
    crate::glass::with_glass_draw_off(|| draw_overlay_inner(st, hdc));
}

fn draw_overlay_inner(st: &State, hdc: HDC) {
    let Some(plan) = st.ov_import_preview.as_ref() else { return };
    let Some(g) = geom(st) else { return };
    round_box_fa(hdc, &g.modal, st.px(16.0), C_SURFACE(), Some(C_ROW_BORDER()), Some(255));
    // 标题与来源信息
    let mut rt = RECT { left: g.modal.left + st.px(20.0), top: g.modal.top + st.px(14.0), right: g.modal.right - st.px(200.0), bottom: g.modal.top + st.px(44.0) };
    text_in(hdc, tr("导入备份预览"), &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS, st.font_page, C_TITLE());
    let total_s = plan.entries.len().to_string();
    let meta = trf("{} 格式 · {} · 共 {} 条", &[plan.fmt, plan.source.as_str(), total_s.as_str()]);
    let mut rm = RECT { left: g.modal.left + st.px(150.0), top: g.modal.top + st.px(18.0), right: g.modal.right - st.px(20.0), bottom: g.modal.top + st.px(42.0) };
    text_in(hdc, &meta, &mut rm, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS, st.font_tiny, C_MUTED());
    // 分类统计胶囊
    let (c_s, o_s, u_s, m_s) = (plan.create_n.to_string(), plan.overwrite_n.to_string(), plan.unchanged_n.to_string(), plan.missing_n.to_string());
    let chips: [(String, u32, u32); 4] = [
        (trf("新增 {}", &[c_s.as_str()]), C_SUCCESS_BG(), C_GREEN_TEXT()),
        (trf("覆盖 {}", &[o_s.as_str()]), C_AMBER_BG(), C_AMBER()),
        (trf("无变化 {}", &[u_s.as_str()]), C_PILL_BG(), C_MUTED()),
        (trf("跳过 {}", &[m_s.as_str()]), C_DANGER_BG(), C_DANGER_TEXT()),
    ];
    let mut cx = g.modal.left + st.px(20.0);
    for (label, bg, fg) in chips.iter() {
        let w = text_width_px(hdc, st.font_tiny, label) + st.px(18.0);
        let rc = RECT { left: cx, top: g.modal.top + st.px(48.0), right: cx + w, bottom: g.modal.top + st.px(72.0) };
        kit::draw_pill_text(st, hdc, rc, label, *bg, *fg);
        cx += w + st.px(8.0);
    }
    line(hdc, g.modal.left + st.px(16.0), g.modal.top + st.px(HEAD_H) - st.px(8.0), g.modal.right - st.px(16.0), g.modal.top + st.px(HEAD_H) - st.px(8.0), C_DIVIDER(), st.px(1.0).max(1));
    // 条目列表
    let vis = visible_rows(&g);
    let start = st.ov_import_scroll.min(plan.entries.len().saturating_sub(1));
    for r in 0..vis {
        let idx = start + r;
        if idx >= plan.entries.len() { break; }
        draw_row(st, hdc, &g, plan, idx, r as i32);
    }
    // 底栏
    line(hdc, g.modal.left + st.px(16.0), g.modal.bottom - st.px(FOOT_H), g.modal.right - st.px(16.0), g.modal.bottom - st.px(FOOT_H), C_DIVIDER(), st.px(1.0).max(1));
    let maxs = max_scroll(st);
    if maxs > 0 {
        kit::draw_pill(st, hdc, g.up, "↑", kit::PillStyle::Outline, geom::hovered_id(st, BTN_IMPORT_UP), pressed_id(st, BTN_IMPORT_UP));
        kit::draw_pill(st, hdc, g.down, "↓", kit::PillStyle::Outline, geom::hovered_id(st, BTN_IMPORT_DOWN), pressed_id(st, BTN_IMPORT_DOWN));
    }
    let end = (start + vis).min(plan.entries.len());
    let (a_s, b_s, n_s) = ((start + 1).to_string(), end.to_string(), plan.entries.len().to_string());
    let page = trf("第 {}–{} 条 / 共 {} 条", &[a_s.as_str(), b_s.as_str(), n_s.as_str()]);
    let px0 = if maxs > 0 { g.down.right + st.px(10.0) } else { g.modal.left + st.px(20.0) };
    let mut rf = RECT { left: px0, top: g.cancel.top, right: g.cancel.left - st.px(10.0), bottom: g.cancel.bottom };
    text_in(hdc, &page, &mut rf, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS, st.font_tiny, C_MUTED());
    kit::draw_pill(st, hdc, g.cancel, tr("取消"), kit::PillStyle::Outline, geom::hovered_id(st, BTN_IMPORT_CANCEL), pressed_id(st, BTN_IMPORT_CANCEL));
    let w_s = plan.writable.to_string();
    let confirm_label = trf("确认导入 {} 条", &[w_s.as_str()]);
    if plan.writable > 0 {
        kit::draw_pill(st, hdc, g.confirm, &confirm_label, kit::PillStyle::Primary, geom::hovered_id(st, BTN_IMPORT_CONFIRM), pressed_id(st, BTN_IMPORT_CONFIRM));
    } else {
        kit::draw_pill_text(st, hdc, g.confirm, tr("没有可写入项"), C_PILL_BG(), C_MUTED());
    }
}