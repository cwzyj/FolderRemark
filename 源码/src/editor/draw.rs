use crate::consts::{BTN_COPY_ED_PATH, BTN_ED_HIST_BASE, BTN_ED_LINK_ADD, BTN_ED_LINK_OPEN_BASE, BTN_ED_UNDO, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_PATH_ELLIPSIS, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, MAX_NOTE_CHARS};
use crate::i18n::tr;
use crate::modcfg::mod_is_hidden;
use crate::state::State;
use crate::theme::{C_ACCENT, C_ACCENT_SOFT, C_ACCENT_TEXT, C_AMBER, C_AMBER_ACCENT, C_DANGER, C_FAINT, C_FOCUS_HALO, C_GREEN_TEXT, C_INPUT_BG, C_INPUT_BORDER, C_MUTED, C_PILL_BG, C_ROW_BORDER, C_SWITCH_OFF, C_TITLE, round_box, round_box_ring, text_in};
use crate::ui_widgets::btn_rect;
use crate::util::folder_title_name;
use crate::win32::{HDC, RECT};

pub fn short_link_label(p: &str) -> String {
    let t = p.trim_end_matches('\\');
    if let Some((_, last)) = t.rsplit_once('\\') {
        if !last.is_empty() && last.len() <= 24 { return last.to_string(); }
    }
    t.chars().take(14).collect()
}

/// 历史/常用胶囊显示文本：压平换行与多余空白，最多 6 字 + 省略号，布局量宽与绘制共用同一字符串。
pub fn ed_hist_chip_label(txt: &str) -> String {
    let clean: String = txt.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = clean.chars().take(6).collect();
    if clean.chars().count() > 6 { out.push('…'); }
    out
}

pub fn draw_editor_compact(st: &State, hdc: HDC) {
    let w = st.cw;
    let cx = st.px(14.0);
    // 输入卡片：聚焦时画柔光蓝晕 + 主色描边（EDIT 子窗口嵌在卡片内，底部 22px 元信息底条）
    let card = st.editor_card;
    if st.edit_focused {
        let halo = RECT { left: card.left - st.px(3.0), top: card.top - st.px(3.0), right: card.right + st.px(3.0), bottom: card.bottom + st.px(3.0) };
        round_box(hdc, &halo, st.px(12.0), C_FOCUS_HALO(), None);
        round_box_ring(hdc, &card, st.px(10.0), C_INPUT_BG(), C_ACCENT(), st.px(2.0));
    } else {
        round_box_ring(hdc, &card, st.px(10.0), C_INPUT_BG(), C_INPUT_BORDER(), st.px(1.0));
    }
    // 主标题直接显示文件夹名
    let mut rt = RECT { left: cx, top: st.px(5.0), right: w - st.px(96.0), bottom: st.px(31.0) };
    text_in(hdc, &folder_title_name(&st.folder), &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_page, C_TITLE());
    let copy_x = st.buttons.iter().find(|b| b.id == BTN_COPY_ED_PATH).map(|b| b.x).unwrap_or(w - st.px(52.0));
    let mut rp = RECT { left: cx, top: st.px(40.0), right: (copy_x - st.px(8.0)).max(cx + st.px(40.0)), bottom: st.px(59.0) };
    text_in(hdc, &st.folder, &mut rp, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | DT_PATH_ELLIPSIS, st.font_small, C_MUTED());

    // 底条（位于 EDIT 子控件下方，不会被原生输入框遮挡）
    let meta_top = card.bottom - st.px(21.0);
    let cnt_right = card.right - st.px(10.0);
    let cnt_w = st.px(56.0);
    let mut rcc = RECT { left: cnt_right - cnt_w, top: meta_top, right: cnt_right, bottom: meta_top + st.px(14.0) };
    let (cnt_color, bar_color) = if st.note_len > MAX_NOTE_CHARS {
        (C_DANGER(), C_DANGER())
    } else if st.note_len >= MAX_NOTE_CHARS - 52 {
        (C_AMBER(), C_AMBER_ACCENT())
    } else {
        (C_MUTED(), C_ACCENT())
    };
    text_in(hdc, &format!("{} / {}", st.note_len, MAX_NOTE_CHARS), &mut rcc, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, cnt_color);
    if !mod_is_hidden("ed_meter") {
        let pb_t = meta_top + st.px(15.0);
        let pb = RECT { left: cnt_right - cnt_w, top: pb_t, right: cnt_right, bottom: pb_t + st.px(2.0) };
        round_box(hdc, &pb, st.px(1.0), C_SWITCH_OFF(), None);
        let mut fw = (cnt_w as f32 * (st.note_len as f32 / MAX_NOTE_CHARS as f32).clamp(0.0, 1.0)).round() as i32;
        if st.note_len > 0 { fw = fw.max(st.px(4.0)); }
        if fw >= 2 {
            let fr = RECT { left: pb.left, top: pb.top, right: pb.left + fw.min(cnt_w), bottom: pb.bottom };
            round_box(hdc, &fr, st.px(1.0), bar_color, None);
        }
    }
    let undo_btn_x = st.buttons.iter().find(|b| b.id == BTN_ED_UNDO && b.visible).map(|b| b.x);
    let left_limit = match undo_btn_x {
        Some(ux) => ux - st.px(4.0),
        None => cnt_right - cnt_w - st.px(8.0),
    };
    if !st.status.is_empty() {
        let mut rcs = RECT { left: card.left + st.px(10.0), top: meta_top, right: left_limit.max(card.left + st.px(50.0)), bottom: meta_top + st.px(16.0) };
        let scol = if st.status_ok {
            if st.status.starts_with("已保存") || st.status.starts_with("已撤销") || st.status.starts_with("已复制") || st.status.starts_with("已回滚") { C_GREEN_TEXT() } else { C_ACCENT_TEXT() }
        } else { C_DANGER() };
        text_in(hdc, &st.status, &mut rcs, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, scol);
    }

    // 辅助行位置公式与 state.rs layout_inner 严格一致
    let btn_y = st.ch - st.px(10.0) - st.px(28.0);
    let links_vis = !mod_is_hidden("ed_links");
    let hist_vis = !mod_is_hidden("ed_history");
    let links_top = btn_y - st.px(32.0);
    let hist_top = if links_vis { links_top - st.px(27.0) } else { links_top };

    if links_vis {
        let mut rlbl = RECT { left: cx, top: links_top, right: cx + st.px(30.0), bottom: links_top + st.px(22.0) };
        text_in(hdc, tr("关联"), &mut rlbl, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, C_MUTED());
        for b in st.buttons.iter().filter(|b| b.id >= BTN_ED_LINK_OPEN_BASE && b.id < BTN_ED_LINK_OPEN_BASE + 10 && b.visible) {
            let j = (b.id - BTN_ED_LINK_OPEN_BASE) as usize;
            if let Some(p) = st.ed_links_parsed.get(j) {
                let r = btn_rect(b);
                let hov = st.hover.map(|hi| st.buttons.get(hi).map(|x| x.id == b.id).unwrap_or(false)).unwrap_or(false);
                if hov {
                    round_box(hdc, &r, st.px(7.0), C_ACCENT_SOFT(), None);
                }
                let lbl = short_link_label(p);
                let mut rt = r;
                text_in(hdc, &lbl, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_ACCENT_TEXT());
            }
        }
        if st.ed_links_parsed.is_empty() {
            let hint_r = st.buttons.iter().find(|b| b.id == BTN_ED_LINK_ADD).map(|b| b.x).unwrap_or(cx + st.px(140.0));
            let mut rh = RECT { left: cx + st.px(32.0), top: links_top, right: (hint_r - st.px(8.0)).max(cx + st.px(60.0)), bottom: links_top + st.px(22.0) };
            if rh.right - rh.left > st.px(40.0) {
                text_in(hdc, tr("用 @路径 或 #标签 串联备注"), &mut rh, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
            }
        }
    }

    if hist_vis {
        let mut rl = RECT { left: cx, top: hist_top, right: cx + st.px(68.0), bottom: hist_top + st.px(22.0) };
        text_in(hdc, tr("历史/常用"), &mut rl, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
        for b in st.buttons.iter().filter(|b| b.id >= BTN_ED_HIST_BASE && b.id < BTN_ED_HIST_BASE + 10 && b.visible) {
            let j = (b.id - BTN_ED_HIST_BASE) as usize;
            if let Some(txt) = st.ed_hist_chips.get(j) {
                let r = btn_rect(b);
                let hov = st.hover.map(|hi| st.buttons.get(hi).map(|x| x.id == b.id).unwrap_or(false)).unwrap_or(false);
                round_box(hdc, &r, st.px(11.0), if hov { C_ACCENT_SOFT() } else { C_PILL_BG() }, Some(if hov { C_ACCENT() } else { C_ROW_BORDER() }));
                let lbl = ed_hist_chip_label(txt);
                let mut rt = RECT { left: r.left + st.px(9.0), top: r.top, right: r.right - st.px(8.0), bottom: r.bottom };
                text_in(hdc, &lbl, &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_ACCENT_TEXT());
            }
        }
    }
}

