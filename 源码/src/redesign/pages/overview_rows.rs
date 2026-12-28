//! 新版备注总览页行绘制：历史时间线、备注列表、撤销记录与空态卡片。
use crate::consts::{BTN_OV_HISTORY_RESTORE_BASE, BTN_OV_ROW_BASE, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_PATH_ELLIPSIS, DT_SINGLELINE, DT_TOP, DT_VCENTER, DT_WORDBREAK};
use crate::i18n::{tr, trf, trl};
use crate::noteindex::{extract_tags, format_epoch_md_hm, note_path_key, note_paths_match, stale_info_for, tag_color, undo_log_len, undo_log_shared, undo_src_label};
use crate::state::State;
use crate::glass::GlassKind;
use crate::theme::{C_ACCENT, C_ACCENT_TEXT, C_AMBER, C_AMBER_BG, C_GREEN_TEXT, C_MUTED, C_NAV_ACTIVE_BG, C_ROW_BORDER, C_ROW_HOVER, C_SECONDARY_BORDER, C_SUCCESS_BG, C_SURFACE, C_TITLE, lerp_color, round_box_g, text_in};
use crate::redesign::row_fx::observe_overview;
use crate::ui_widgets::btn_rect;
use crate::util::{fmt_epoch_utc8, folder_title_name};
use crate::win32::{HDC, RECT};
use crate::redesign::{geom, kit};
use crate::redesign::pages::overview::OvMetrics;
use crate::overview_data::{overview_filtered_items, overview_history_items};
use crate::overview_health::{overview_health_map, overview_health_ready};

pub fn draw_history(st: &State, hdc: HDC, m: &OvMetrics) {
    let hpath = st.ov_history_mode.clone().unwrap_or_default();
    let hist = overview_history_items(&hpath, 30);
    let now = st.now_ms();
    for i in 0..m.vis_slots {
        let idx = st.ov_scroll + i;
        if idx >= hist.len() { break; }
        let v = &hist[idx];
        let y = m.list_top + (i as i32) * m.row_pitch;
        let r = geom::rect(m.cx, y, m.cw, m.row_h);
        let id = BTN_OV_ROW_BASE + i as u32;
        let hov = geom::hovered_id(st, id);
        let (_, hov_t) = observe_overview(2, idx, false, hov, now);
        let bg = lerp_color(C_SURFACE(), C_ROW_HOVER(), hov_t);
        round_box_g(hdc, &r, st.px(11.0), bg, Some(C_ROW_BORDER()), if hov_t > 0.5 { GlassKind::PanelHover } else { GlassKind::Panel });
        let strip = RECT { left: r.left + st.px(6.0), top: r.top + st.px(12.0), right: r.left + st.px(9.0), bottom: r.bottom - st.px(12.0) };
        round_box_g(hdc, &strip, st.px(1.5), if v.is_current { C_ACCENT() } else { C_SECONDARY_BORDER() }, None, GlassKind::Flat);
        let right_pad = st.px(96.0);
        let title = if v.is_current { tr("当前备注").to_string() } else { trf("{}  ·  {}  ·  {}", &[&format_epoch_md_hm(v.ts), tr(undo_src_label(v.src)), tr("修改前")]) };
        let mut rt = RECT { left: r.left + st.px(20.0), top: r.top + st.px(6.0), right: r.right - right_pad, bottom: r.top + st.px(29.0) };
        text_in(hdc, &title, &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn, if v.is_current { C_ACCENT_TEXT() } else { C_TITLE() });
        let body = if v.note.trim().is_empty() { tr("（空备注）").to_string() } else { v.note.replace(['\r', '\n'], " ") };
        let mut rb = RECT { left: r.left + st.px(20.0), top: r.top + st.px(30.0), right: r.right - right_pad, bottom: r.bottom - st.px(5.0) };
        text_in(hdc, &body, &mut rb, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, C_MUTED());
        if v.is_current {
            let pr = geom::rect(r.right - st.px(80.0), r.top + st.px(18.0), st.px(66.0), st.px(22.0));
            round_box_g(hdc, &pr, st.px(11.0), C_SUCCESS_BG(), None, GlassKind::Tinted);
            let mut rp = pr;
            text_in(hdc, tr("当前版本"), &mut rp, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, C_GREEN_TEXT());
        } else if let Some(rb) = st.buttons.iter().find(|b| b.id == BTN_OV_HISTORY_RESTORE_BASE + i as u32 && b.visible).map(btn_rect) {
            kit::draw_pill(st, hdc, rb, tr("恢复此版"), kit::PillStyle::Outline, geom::hovered_id(st, BTN_OV_HISTORY_RESTORE_BASE + i as u32), false);
        }
    }
}

pub fn draw_note_list(st: &State, hdc: HDC, m: &OvMetrics) {
    let list = overview_filtered_items(st);
    let hmap = if st.ov_health_only { Some(overview_health_map(st.hwnd)) } else { None };
    let now = st.now_ms();
    for i in 0..m.vis_slots {
        let idx = st.ov_scroll + i;
        if idx >= list.len() { break; }
        let it = &list[idx];
        let y = m.list_top + (i as i32) * m.row_pitch;
        let r = geom::rect(m.cx, y, m.cw, m.row_h);
        let id = BTN_OV_ROW_BASE + i as u32;
        let hov = geom::hovered_id(st, id);
        let sel = !st.ov_sel_path.is_empty() && note_paths_match(&st.ov_sel_path, &it.path);
        let (sel_t, hov_t) = observe_overview(0, idx, sel, hov, now);
        let bg = if sel_t > 0.001 { lerp_color(C_SURFACE(), C_NAV_ACTIVE_BG(), sel_t) } else { lerp_color(C_SURFACE(), C_ROW_HOVER(), hov_t) };
        let border = lerp_color(C_ROW_BORDER(), C_ACCENT(), sel_t);
        let kind = if sel_t > 0.5 { GlassKind::Selected } else if hov_t > 0.5 { GlassKind::PanelHover } else { GlassKind::Panel };
        round_box_g(hdc, &r, st.px(11.0), bg, Some(border), kind);
        if sel_t > 0.05 {
            let strip = RECT { left: r.left + st.px(5.0), top: r.top + st.px(11.0), right: r.left + st.px(8.0), bottom: r.bottom - st.px(11.0) };
            round_box_g(hdc, &strip, st.px(1.5), lerp_color(bg, C_ACCENT(), sel_t), None, GlassKind::Flat);
        }
        let tags = extract_tags(&it.note);
        let stale = stale_info_for(&it.path);
        let health_msg = hmap.as_ref().and_then(|hm| hm.get(&note_path_key(&it.path)).cloned());
        // 右侧胶囊：从右向左排布，先量宽再决定标题可用宽度
        struct Pill { label: String, w: i32, bg: u32, fg: u32 }
        let mut pills: Vec<Pill> = Vec::new();
        if st.ov_health_only {
            if let Some(msg) = health_msg.as_ref() {
                let parts: Vec<String> = msg.split(" · ").map(trl).collect();
                let msg = parts.join(" · ");
                let w = (geom::text_w(st, &msg, 11.5) + st.px(16.0)).min(st.px(156.0)).max(st.px(60.0));
                pills.push(Pill { label: msg, w, bg: C_AMBER_BG(), fg: C_AMBER() });
            }
        } else if let Some((base, cur)) = stale {
            let lbl = trf("可能过时 {}→{}", &[&base.to_string(), &cur.to_string()]);
            let w = (geom::text_w(st, &lbl, 11.5) + st.px(16.0)).min(st.px(132.0)).max(st.px(76.0));
            pills.push(Pill { label: lbl, w, bg: C_AMBER_BG(), fg: C_AMBER() });
        }
        for t in tags.iter().skip(2) { let _ = t; }
        for t in tags.iter().take(2).rev() {
            let lbl = format!("#{}", t);
            let w = (geom::text_w(st, &lbl, 11.5) + st.px(16.0)).min(st.px(96.0)).max(st.px(36.0));
            let (bgp, fgp) = tag_color(t);
            pills.push(Pill { label: lbl, w, bg: bgp, fg: fgp });
        }
        let reserve: i32 = pills.iter().map(|p| p.w + st.px(5.0)).sum::<i32>() + if pills.is_empty() { st.px(4.0) } else { st.px(6.0) };
        let mut rn = RECT { left: r.left + st.px(20.0), top: r.top + st.px(7.0), right: r.right - reserve, bottom: r.top + st.px(29.0) };
        text_in(hdc, &it.note, &mut rn, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_label, C_TITLE());
        let mut rp = RECT { left: r.left + st.px(20.0), top: r.top + st.px(30.0), right: r.right - st.px(12.0), bottom: r.bottom - st.px(5.0) };
        text_in(hdc, &it.path, &mut rp, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS | DT_NOPREFIX, st.font_mono, C_MUTED());
        let ph = st.px(20.0);
        let py = r.top + (r.bottom - r.top - ph) / 2;
        let mut tx = r.right - st.px(10.0);
        for p in pills.iter() {
            let pr = geom::rect(tx - p.w, py, p.w, ph);
            round_box_g(hdc, &pr, st.px(8.0), p.bg, None, GlassKind::Tinted);
            let mut rt = pr;
            text_in(hdc, &p.label, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, p.fg);
            tx = pr.left - st.px(5.0);
        }
    }
}

pub fn draw_undo_list(st: &State, hdc: HDC, m: &OvMetrics) {
    let entries = undo_log_shared();
    let now = st.now_ms();
    for i in 0..m.vis_slots {
        let idx = st.ov_scroll + i;
        if idx >= entries.len() { break; }
        let e = &entries[idx];
        let y = m.list_top + (i as i32) * m.row_pitch;
        let r = geom::rect(m.cx, y, m.cw, m.row_h);
        let id = BTN_OV_ROW_BASE + i as u32;
        let hov = geom::hovered_id(st, id);
        let sel = st.ov_undo_sel_idx == Some(idx);
        let (sel_t, hov_t) = observe_overview(1, idx, sel, hov, now);
        let bg = if sel_t > 0.001 { lerp_color(C_SURFACE(), C_NAV_ACTIVE_BG(), sel_t) } else { lerp_color(C_SURFACE(), C_ROW_HOVER(), hov_t) };
        let border = lerp_color(C_ROW_BORDER(), C_ACCENT(), sel_t);
        let kind = if sel_t > 0.5 { GlassKind::Selected } else if hov_t > 0.5 { GlassKind::PanelHover } else { GlassKind::Panel };
        round_box_g(hdc, &r, st.px(11.0), bg, Some(border), kind);
        if sel_t > 0.05 {
            let strip = RECT { left: r.left + st.px(5.0), top: r.top + st.px(12.0), right: r.left + st.px(8.0), bottom: r.bottom - st.px(12.0) };
            round_box_g(hdc, &strip, st.px(1.5), lerp_color(bg, C_ACCENT(), sel_t), None, GlassKind::Flat);
        }
        let title = trf("{}  ·  #批次 {} · {} · {}", &[&folder_title_name(&e.dir), &e.batch.to_string(), tr(undo_src_label(e.src)), &fmt_epoch_utc8(e.ts as i64)]);
        let mut rt = RECT { left: r.left + st.px(20.0), top: r.top + st.px(4.0), right: r.right - st.px(16.0), bottom: r.top + st.px(23.0) };
        text_in(hdc, &title, &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, C_TITLE());
        let old_show = if e.old_note.is_empty() { tr("(删除备注 / 原无备注)").to_string() } else { e.old_note.replace(['\r', '\n'], " ") };
        let mut ro = RECT { left: r.left + st.px(20.0), top: r.top + st.px(23.0), right: r.right - st.px(16.0), bottom: r.top + st.px(41.0) };
        text_in(hdc, &trf("{}：{}", &[tr("撤销后恢复为"), &old_show]), &mut ro, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, C_GREEN_TEXT());
        let cur_show = if e.new_note.is_empty() { tr("（空）").to_string() } else { e.new_note.replace(['\r', '\n'], " ") };
        let mut rp = RECT { left: r.left + st.px(20.0), top: r.top + st.px(42.0), right: r.right - st.px(16.0), bottom: r.bottom - st.px(2.0) };
        text_in(hdc, &trf("{}：{}  ·  {}：{}", &[tr("路径"), &e.dir, tr("当前"), &cur_show]), &mut rp, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
    }
}

pub fn draw_empty(st: &State, hdc: HDC, m: &OvMetrics) {
    let list_len = if st.ov_tab_undo { undo_log_len() } else { overview_filtered_items(st).len() };
    if list_len > 0 { return; }
    let h = (m.list_bottom - m.list_top).max(st.px(60.0)).min(st.px(110.0));
    let card = geom::rect(m.cx, m.list_top, m.cw, h);
    round_box_g(hdc, &card, st.px(13.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);
    let msg = if st.ov_tab_undo {
        tr("撤销中心还是空的。\n以后每次新增、修改、删除或导入备注都会自动记一笔，重启后也能随时撤销（只回滚备注内容，不碰任何文件）。")
    } else if st.ov_health_only {
        if overview_health_ready() {
            tr("体检没有发现需要关注的备注。\n（或当前搜索/标签筛选范围内没有过时、失效链接、空壳、孤立标签、重复相似的条目）")
        } else {
            tr("正在后台体检备注，请稍候…\n体检在后台线程完成，不会阻塞界面，完成后会自动刷新结果。")
        }
    } else {
        tr("索引里还没有匹配备注。\n点击右上角「刷新扫描」扫描桌面、文档与本地磁盘目录；或给文件夹右键「备注」写一条备注试试。")
    };
    let mut re = RECT { left: card.left + st.px(18.0), top: card.top + st.px(14.0), right: card.right - st.px(18.0), bottom: card.bottom - st.px(10.0) };
    text_in(hdc, msg, &mut re, DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX, st.font_ui, C_MUTED());
}
