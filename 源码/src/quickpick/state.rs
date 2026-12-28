use core::ptr::{null, null_mut};
use crate::consts::{DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_PATH_ELLIPSIS, DT_SINGLELINE, DT_VCENTER};
use crate::editor::get_edit_text;
use crate::i18n::tr;
use crate::noteindex::{extract_tags, fuzzy_score_parts, NoteItem, tag_color};
use crate::quickpick::{quick_entries, QuickResult};
use crate::theme::{fill_rect_color, lerp_color, line, round_box, round_box_ring, text_in, C_ACCENT, C_ACCENT_TEXT, C_BG, C_MUTED, C_NAV_ACTIVE_BG, C_ROW_BORDER, C_SECONDARY_BORDER, C_SURFACE, C_TEXT};
use crate::win32::{CreatePen, DeleteObject, Ellipse, GetClientRect, GetStockObject, HDC, HFONT, HINSTANCE, HWND, InvalidateRect, RECT, SelectObject, ShellExecuteW, wide};
use std::sync::atomic::AtomicIsize;
use std::sync::OnceLock;
use std::time::Instant;

pub struct QPState {
    pub hwnd: HWND,
    pub edit: HWND,
    pub inst: HINSTANCE,
    pub scale: f32,
    pub results: Vec<QuickResult>,
    pub sel: usize,
    pub scroll: usize,
    pub font_ui: HFONT,
    pub font_small: HFONT,
    pub font_btn: HFONT,
    pub exe: String,
    pub t0: Instant,
    pub anim_from_h: f32,
    pub anim_to_h: f32,
    pub anim_t0: Option<Instant>,
    pub row_fx: crate::redesign::row_fx::RowFx,
}

pub static QP_HWND: AtomicIsize = AtomicIsize::new(0);
pub static QP_OLD_EDIT_PROC: AtomicIsize = AtomicIsize::new(0);
pub static QP_CLASS_INIT: OnceLock<bool> = OnceLock::new();

pub const QP_ROW_H: f32 = 50.0;
pub const QP_HEAD_H: f32 = 56.0;
pub const QP_FOOT_H: f32 = 32.0;
pub const QP_PAD: f32 = 8.0;
pub const QP_MAX_ROWS: usize = 7;
pub const QP_W: f32 = 640.0;

pub fn qp_rows_visible(res_len: usize) -> usize { res_len.clamp(1, QP_MAX_ROWS) }

pub fn qp_window_size(scale: f32, res_len: usize) -> (i32, i32) {
    let w = (QP_W * scale).round() as i32;
    let vis = qp_rows_visible(res_len) as f32;
    let h = ((QP_HEAD_H + QP_PAD + vis * QP_ROW_H + QP_FOOT_H + QP_PAD) * scale).round() as i32;
    (w, h)
}

pub fn qp_list_top(scale: f32) -> i32 { ((QP_HEAD_H + QP_PAD) * scale).round() as i32 }

pub fn qp_row_index_at(qp: &QPState, x: i32, y: i32) -> Option<usize> {
    let lt = qp_list_top(qp.scale);
    let row_h = (QP_ROW_H * qp.scale).round() as i32;
    if x < 0 || x >= (QP_W * qp.scale).round() as i32 || y < lt || y >= lt + row_h * qp_rows_visible(qp.results.len()) as i32 {
        return None;
    }
    let slot = (y - lt) / row_h;
    let idx = qp.scroll + slot as usize;
    if idx < qp.results.len() { Some(idx) } else { None }
}

pub fn qp_keep_sel_visible(qp: &mut QPState) {
    let vis = QP_MAX_ROWS;
    if qp.sel < qp.scroll {
        qp.scroll = qp.sel;
    } else if qp.sel >= qp.scroll + vis {
        qp.scroll = qp.sel + 1 - vis;
    }
    let max_scroll = qp.results.len().saturating_sub(QP_MAX_ROWS);
    qp.scroll = qp.scroll.min(max_scroll);
}

pub fn qp_refresh_results(qp: &mut QPState) {
    let raw = get_edit_text(qp.edit);
    let q = raw.trim().to_lowercase();
    let entries = quick_entries();
    let mut res: Vec<QuickResult> = Vec::new();
    let t = raw.trim();
    let tag_only = t.starts_with('#') && !t.trim_start_matches('#').trim().is_empty();
    if q.is_empty() {
        for e in entries.iter().filter(|e| e.has_note).take(120) {
            res.push(QuickResult { item: NoteItem { path: e.path.clone(), note: e.note.clone() }, has_note: true, score: 0 });
        }
    } else {
        for e in entries.iter() {
            if let Some(sc) = fuzzy_score_parts(&e.note_lc, &e.path_lc, &e.py_note, &e.py_path, &q) {
                // 有备注项在相同匹配下优先展示，避免无备注目录盖过已整理内容
                let score = sc + if e.has_note { 12 } else { 0 };
                res.push(QuickResult { item: NoteItem { path: e.path.clone(), note: e.note.clone() }, has_note: e.has_note, score });
                if res.len() >= 220 { break; }
            }
        }
        // #标签 精确筛选兜底：仅按标签匹配有备注项
        if res.is_empty() && tag_only {
            let tg = t.trim_start_matches('#').trim().to_lowercase();
            for e in entries.iter().filter(|e| e.has_note) {
                if extract_tags(&e.note).iter().any(|x| x.to_lowercase() == tg) {
                    res.push(QuickResult { item: NoteItem { path: e.path.clone(), note: e.note.clone() }, has_note: true, score: 100 });
                    if res.len() >= 120 { break; }
                }
            }
        }
        res.sort_by(|a, b| b.score.cmp(&a.score).then(b.has_note.cmp(&a.has_note)).then_with(|| a.item.path.cmp(&b.item.path)));
        res.truncate(120);
    }
    qp.results = res;
    qp.sel = qp.sel.min(qp.results.len().saturating_sub(1));
    qp_keep_sel_visible(qp);
    qp.row_fx.reset();
    if !qp.hwnd.is_null() {
        let (_, h) = qp_window_size(qp.scale, qp.results.len());
        super::anim::qp_animate_height(qp, h);
        unsafe { InvalidateRect(qp.hwnd, null(), 0); }
    }
}

pub fn open_folder_in_explorer(path: &str) {
    if path.trim().is_empty() { return; }
    unsafe {
        let w = wide(path);
        ShellExecuteW(null_mut(), null(), w.as_ptr(), null(), null(), 1);
    }
}

pub fn qp_activate(qp: &mut QPState, open_folder: bool) {
    let r = match qp.results.get(qp.sel) {
        Some(r) => r.clone(),
        None => return,
    };
    super::anim::qp_hide_window(qp);
    if open_folder {
        open_folder_in_explorer(&r.item.path);
    } else {
        // 有备注进入编辑；无备注目录同样打开编辑小窗直接写第一条备注
        let _ = std::process::Command::new(&qp.exe).arg(&r.item.path).spawn();
    }
}

pub fn qp_draw(qp: &mut QPState, hdc: HDC) {
    let now = qp.t0.elapsed().as_millis() as u64;
    let sc = qp.scale;
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(qp.hwnd, &mut rc); }
    let w = rc.right.max(1);
    let h = rc.bottom.max(1);
    let full = RECT { left: 0, top: 0, right: w, bottom: h };
    fill_rect_color(hdc, &full, C_BG());
    let card = RECT { left: 1, top: 1, right: w - 2, bottom: h - 2 };
    round_box_ring(hdc, &card, (12.0 * sc) as i32, C_SURFACE(), C_ACCENT(), (1.4 * sc).round() as i32);

    // 左侧放大镜图标
    let cx = (24.0 * sc).round() as i32;
    let cy = (27.0 * sc).round() as i32;
    let r = (7.0 * sc).round() as i32;
    unsafe { icon_ring_placeholder(hdc, cx, cy, r, sc); }

    // 分隔线
    let head_bot = (QP_HEAD_H * sc).round() as i32;
    line(hdc, (14.0 * sc) as i32, head_bot, w - (14.0 * sc) as i32, head_bot, C_ROW_BORDER(), 1);

    // 结果列表
    let row_h = (QP_ROW_H * sc).round() as i32;
    let list_top = qp_list_top(sc);
    let vis = qp_rows_visible(qp.results.len());
    for slot in 0..vis {
        let idx = qp.scroll + slot;
        if idx >= qp.results.len() { break; }
        let r = &qp.results[idx];
        let it = &r.item;
        let selected = idx == qp.sel;
        let y = list_top + slot as i32 * row_h;
        let rr = RECT { left: (10.0 * sc) as i32, top: y + (2.0 * sc) as i32, right: w - (10.0 * sc) as i32, bottom: y + row_h - (2.0 * sc) as i32 };
        let tags = if r.has_note { extract_tags(&it.note) } else { Vec::new() };
        let (sel_t, _) = qp.row_fx.observe(idx as u64, selected, false, now);
        if sel_t > 0.01 {
            round_box(hdc, &rr, (9.0 * sc) as i32, lerp_color(C_SURFACE(), C_NAV_ACTIVE_BG(), sel_t), None);
        }
        if sel_t > 0.05 {
            let accent = tags.first().map(|t| tag_color(t).1).unwrap_or_else(C_ACCENT);
            let strip = RECT { left: rr.left + (4.0 * sc) as i32, top: rr.top + (9.0 * sc) as i32, right: rr.left + (7.0 * sc) as i32, bottom: rr.bottom - (9.0 * sc) as i32 };
            round_box(hdc, &strip, (1.5 * sc) as i32, lerp_color(C_SURFACE(), accent, sel_t), None);
        } else if !tags.is_empty() {
            let accent = tag_color(&tags[0]).0;
            let strip = RECT { left: rr.left + (4.0 * sc) as i32, top: rr.top + (12.0 * sc) as i32, right: rr.left + (7.0 * sc) as i32, bottom: rr.bottom - (12.0 * sc) as i32 };
            round_box(hdc, &strip, (1.5 * sc) as i32, accent, None);
        } else if !r.has_note {
            let strip = RECT { left: rr.left + (4.0 * sc) as i32, top: rr.top + (14.0 * sc) as i32, right: rr.left + (6.0 * sc) as i32, bottom: rr.bottom - (14.0 * sc) as i32 };
            round_box(hdc, &strip, (1.0 * sc) as i32, C_SECONDARY_BORDER(), None);
        }
        let (title, title_col) = if r.has_note { (it.note.as_str(), C_TEXT()) } else { ("＋ 新建备注", C_ACCENT_TEXT()) };
        let mut rn = RECT { left: rr.left + (16.0 * sc) as i32, top: rr.top + (3.0 * sc) as i32, right: rr.right - (90.0 * sc) as i32, bottom: rr.top + (26.0 * sc) as i32 };
        text_in(hdc, title, &mut rn, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, qp.font_ui, title_col);
        let mut rp = RECT { left: rr.left + (16.0 * sc) as i32, top: rr.top + (24.0 * sc) as i32, right: rr.right - (12.0 * sc) as i32, bottom: rr.bottom - (2.0 * sc) as i32 };
        text_in(hdc, &it.path, &mut rp, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS | DT_NOPREFIX, qp.font_small, C_MUTED());

        if !r.has_note {
            let lbl = "无备注";
            let pw = (lbl.chars().count() as f32 * 12.0 * sc) + (16.0 * sc);
            let pr = RECT { left: rr.right - (12.0 * sc) as i32 - pw as i32, top: rr.top + (12.0 * sc) as i32, right: rr.right - (12.0 * sc) as i32, bottom: rr.top + (32.0 * sc) as i32 };
            round_box(hdc, &pr, (8.0 * sc) as i32, C_NAV_ACTIVE_BG(), None);
            let mut rtxt = pr;
            text_in(hdc, lbl, &mut rtxt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, qp.font_small, C_ACCENT_TEXT());
        } else {
            // 右侧标签胶囊（最多 2 个）
            let mut tx = rr.right - (12.0 * sc) as i32;
            for t in tags.iter().take(2).rev() {
                let lbl = format!("#{}", t);
                let pw = (lbl.chars().count() as f32 * 12.0 * sc) + (16.0 * sc);
                let pr = RECT { left: (tx as f32 - pw) as i32, top: rr.top + (12.0 * sc) as i32, right: tx, bottom: rr.top + (32.0 * sc) as i32 };
                let (bg, fg) = tag_color(t);
                round_box(hdc, &pr, (8.0 * sc) as i32, bg, None);
                let mut rtxt = pr;
                text_in(hdc, &lbl, &mut rtxt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, qp.font_small, fg);
                tx = pr.left - (6.0 * sc) as i32;
            }
        }
    }

    if qp.results.is_empty() {
        let empty_top = list_top + (10.0 * sc) as i32;
        let mut re = RECT { left: (28.0 * sc) as i32, top: empty_top, right: w - (20.0 * sc) as i32, bottom: empty_top + (30.0 * sc) as i32 };
        text_in(hdc, tr("还没有匹配的备注。可直接输入目录路径片段给无备注文件夹新建备注，或在文件夹右键「备注」添加。"), &mut re, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, qp.font_small, C_MUTED());
    }

    // 底部提示行
    let foot_top = h - (QP_FOOT_H * sc).round() as i32;
    let mut rf = RECT { left: (20.0 * sc) as i32, top: foot_top, right: w - (16.0 * sc) as i32, bottom: h - 2 };
    let foot = format!("{} 条结果   ·   ↑↓ 选择   Enter 编辑/新建备注   Ctrl+Enter 打开文件夹   Esc 关闭", qp.results.len());
    text_in(hdc, &foot, &mut rf, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, qp.font_small, C_MUTED());
}

/// 画放大镜圆圈（用 GDI Ellipse，圆角抗锯齿外框由 GDI+ 卡片保证）
unsafe fn icon_ring_placeholder(hdc: HDC, cx: i32, cy: i32, r: i32, sc: f32) {
    let pen = CreatePen(0, (1.8 * sc).round() as i32, C_ACCENT());
    let old_p = SelectObject(hdc, pen);
    let old_b = SelectObject(hdc, GetStockObject(5)); // NULL_BRUSH = 5
    Ellipse(hdc, cx - r, cy - r, cx + r, cy + r);
    line(hdc, cx + r - 1, cy + r - 1, cx + r + (5.0 * sc) as i32, cy + r + (5.0 * sc) as i32, C_ACCENT(), (2.0 * sc).round() as i32);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(pen);
}

