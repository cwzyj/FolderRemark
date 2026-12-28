//! 备注总览底部详情栏：左侧动作按钮（编辑/打开/复制/仍有效/历史/反链或撤销），随后是标签胶囊，右侧轻量元信息。
use crate::consts::{BTN_OV_BACKLINKS, BTN_OV_COPY_SEL, BTN_OV_EDIT_SEL, BTN_OV_HISTORY, BTN_OV_OPEN_SEL, BTN_OV_SNAP_RESET, BTN_OV_TAGCHIP_BASE, BTN_OV_UNDO_BATCH, BTN_OV_UNDO_SEL, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER};
use crate::i18n::{tr, trf};
use crate::noteindex::{extract_tags, mono_ms, stale_info_for, tag_color, undo_log_len, undo_log_shared};
use crate::state::State;
use crate::glass::GlassKind;
use crate::theme::{C_BG, C_FAINT, C_GREEN_TEXT, C_MUTED, C_ROW_BORDER, C_SUCCESS_BG, C_SUCCESS_BORDER, C_SURFACE, lerp_color, round_box_g, text_in};
use crate::win32::{HDC, RECT};
use crate::redesign::{geom, kit};
use crate::redesign::pages::overview::{fit_widths, OvMetrics};
use crate::overview_data::{overview_filtered_items, overview_selected_item, overview_query};

#[derive(Clone)]
pub struct DButton { pub id: u32, pub label: String, pub primary: bool, pub rc: RECT }
#[derive(Clone)]
pub struct DChip { pub tag_idx: usize, pub tag: String, pub rc: RECT }
pub struct DetailPlan { pub bar: RECT, pub buttons: Vec<DButton>, pub chips: Vec<DChip>, pub summary: String, pub meta: String, pub meta_rc: RECT, pub enabled: bool }

/// 底部动作条宽度：复用顶部同一套逐 1px 压缩，保留左右内边距与等距 gap，窄窗/长译文也不越过右边界。
pub(crate) fn fit_detail_widths(ws: &mut [i32], mins: &[i32], inner_w: i32, gap: i32, floor: i32) {
    let gaps = gap * (ws.len() as i32 - 1).max(0);
    fit_widths(ws, mins, inner_w - gaps, floor);
}

pub fn build_plan(st: &State, m: &OvMetrics) -> DetailPlan {
    let px = |v: f32| st.px(v);
    let bar = geom::rect(m.cx, m.detail_top, m.cw, m.detail_h);
    let bh = px(28.0);
    let by = bar.top + (bar.bottom - bar.top - bh) / 2;
    let gap = px(6.0);
    let mut buttons = Vec::new();
    let mut chips = Vec::new();
    let mut summary = String::new();
    let mut meta = String::new();
    if m.detail_h <= 0 {
        return DetailPlan { bar, buttons, chips, summary, meta, meta_rc: geom::rect(0, 0, 0, 0), enabled: false };
    }
    if st.ov_tab_undo {
        let enabled = undo_log_len() > 0;
        let mut x = bar.left + px(10.0);
        for (id, key, primary, pad) in [(BTN_OV_UNDO_SEL, "撤销这条", true, 14.0), (BTN_OV_UNDO_BATCH, "整批撤销", false, 14.0)] {
            let lbl = tr(key).to_string();
            let w = geom::pill_w(st, &lbl, 12.5, pad, 76.0);
            buttons.push(DButton { id, label: lbl, primary, rc: geom::rect(x, by, w, bh) });
            x += w + gap;
        }
        summary = match st.ov_undo_sel_idx {
            Some(idx) => {
                let entries = undo_log_shared();
                match entries.get(idx) {
                    Some(e) => {
                        let batch_cnt = entries.iter().filter(|x| x.batch == e.batch).count();
                        let batch_s = e.batch.to_string();
                        let cnt_s = batch_cnt.to_string();
                        trf("已选 #批次 {}（同批共 {} 条）· 仅回滚备注，不碰文件", &[&batch_s, &cnt_s])
                    }
                    None => tr("选择一条记录后撤销 · 仅回滚备注，不碰文件").to_string(),
                }
            }
            None => tr("选择一条记录后撤销 · 仅回滚备注，不碰文件").to_string(),
        };
        return DetailPlan { bar, buttons, chips, summary, meta, meta_rc: geom::rect(0, 0, 0, 0), enabled };
    }

    let list = overview_filtered_items(st);
    let sel = overview_selected_item(st, &list);
    let sel_enabled = sel.is_some();
    let sel_stale = sel.as_ref().map(|it| stale_info_for(&it.path).is_some()).unwrap_or(false);
    let mut defs: Vec<(u32, String, bool, f32)> = vec![
        (BTN_OV_EDIT_SEL, tr("编辑备注").to_string(), true, 13.0),
        (BTN_OV_OPEN_SEL, tr("打开目录").to_string(), false, 12.0),
        (BTN_OV_COPY_SEL, tr("复制备注").to_string(), false, 12.0),
    ];
    if sel_stale { defs.push((BTN_OV_SNAP_RESET, tr("仍有效").to_string(), false, 11.0)); }
    defs.push((BTN_OV_HISTORY, tr("历史").to_string(), false, 12.0));
    let back_lbl = if st.ov_backlinks_mode.is_some() { tr("返回全部").to_string() } else { tr("查反向引用").to_string() };
    defs.push((BTN_OV_BACKLINKS, back_lbl, false, 12.0));

    let mut ws: Vec<i32> = Vec::with_capacity(defs.len());
    let mut mins: Vec<i32> = Vec::with_capacity(defs.len());
    for (_, lbl, _, pad) in &defs {
        ws.push(geom::pill_w(st, lbl, 12.5, *pad, 56.0));
        mins.push(geom::text_w(st, lbl, 12.5) + px(6.0));
    }
    fit_detail_widths(&mut ws, &mins, bar.right - bar.left - px(20.0), gap, px(14.0));
    let mut x = bar.left + px(10.0);
    for (i, (id, lbl, primary, _)) in defs.iter().enumerate() {
        let w = ws[i];
        buttons.push(DButton { id: *id, label: lbl.clone(), primary: *primary, rc: geom::rect(x, by, w, bh) });
        x += w + gap;
    }
    let last_right = x - gap;
    let total_tags = sel.as_ref().map(|it| extract_tags(&it.note).len()).unwrap_or(0);
    let tag_w = |txt: &str| geom::pill_w(st, txt, 11.5, 8.0, 42.0);
    let mut chips_x = last_right + px(10.0);
    if let Some(it) = sel.as_ref() {
        let tags = extract_tags(&it.note);
        meta = tr("存放于 desktop.ini").to_string();
        let meta_w = geom::text_w(st, &meta, 11.5);
        let right_in = bar.right - px(12.0);
        let reserve_meta = right_in - chips_x > px(160.0);
        let limit = if reserve_meta { right_in - meta_w - px(12.0) } else { right_in };
        for (j, t) in tags.iter().take(3).enumerate() {
            let lbl = format!("#{}", t);
            let w = tag_w(&lbl);
            if chips_x + w > limit { break; }
            chips.push(DChip { tag_idx: j, tag: t.clone(), rc: geom::rect(chips_x, by, w, bh) });
            chips_x += w + px(5.0);
        }
        if reserve_meta {
            let mrc = geom::rect(right_in - meta_w, by, meta_w, bh);
            return DetailPlan { bar, buttons, chips, summary, meta, meta_rc: mrc, enabled: sel_enabled };
        }
    }
    let _ = total_tags;
    DetailPlan { bar, buttons, chips, summary, meta, meta_rc: geom::rect(0, 0, 0, 0), enabled: sel_enabled }
}

pub fn draw(st: &State, hdc: HDC, m: &OvMetrics) {
    let plan = build_plan(st, m);
    if m.detail_h <= 0 { return; }
    round_box_g(hdc, &plan.bar, st.px(13.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);
    let now = mono_ms();
    for b in &plan.buttons {
        let rc = b.rc;
        let hov = geom::hovered_id(st, b.id);
        let copied = b.id == BTN_OV_COPY_SEL && st.ov_copy_until > now;
        if copied {
            round_box_g(hdc, &rc, st.px(9.0), C_SUCCESS_BG(), Some(C_SUCCESS_BORDER()), GlassKind::Tinted);
            let mut rt = rc;
            text_in(hdc, tr("✓ 已复制"), &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, C_GREEN_TEXT());
        } else if !plan.enabled {
            round_box_g(hdc, &rc, st.px(9.0), lerp_color(C_SURFACE(), C_BG(), 0.4), Some(C_ROW_BORDER()), GlassKind::Subtle);
            let mut rt = rc;
            text_in(hdc, &b.label, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, C_FAINT());
        } else if b.primary {
            kit::draw_pill(st, hdc, rc, &b.label, kit::PillStyle::Primary, hov, false);
        } else {
            kit::draw_pill(st, hdc, rc, &b.label, kit::PillStyle::Outline, hov, false);
        }
    }
    for c in &plan.chips {
        let hov = geom::hovered_id(st, BTN_OV_TAGCHIP_BASE + c.tag_idx as u32);
        let active = st.ov_filter_tag.eq_ignore_ascii_case(&c.tag);
        let (bg, fg) = tag_color(&c.tag);
        round_box_g(hdc, &c.rc, st.px(9.0), bg, if hov || active { Some(fg) } else { None }, GlassKind::Tinted);
        let mut rt = c.rc;
        text_in(hdc, &format!("#{}", c.tag), &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, fg);
    }
    if !plan.summary.is_empty() {
        let last_right = plan.buttons.last().map(|b| b.rc.right).unwrap_or(plan.bar.left);
        let mut rs = RECT { left: last_right + st.px(12.0), top: plan.bar.top, right: plan.bar.right - st.px(12.0), bottom: plan.bar.bottom };
        text_in(hdc, &plan.summary, &mut rs, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
    }
    if !plan.meta.is_empty() && plan.meta_rc.right > plan.meta_rc.left {
        let mut rm = plan.meta_rc;
        text_in(hdc, &plan.meta, &mut rm, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, C_FAINT());
    }
    let _ = overview_query(st);
}