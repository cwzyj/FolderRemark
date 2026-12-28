//! 新版备注总览页绘制：顶部 6 组件、搜索卡片、过滤条与统计、备注/撤销/历史列表、空态，底部详情栏委托 overview_detail。
use crate::consts::{BTN_OV_CLEAR_TAG, BTN_OV_HISTORY_BACK, BTN_OV_STALE_FILTER, BTN_OV_TAB_NOTES, BTN_OV_TAB_UNDO, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER};
use crate::i18n::{tr, trf};
use crate::noteindex::{index_stats_cached, note_paths_match, tag_color, undo_log_len};
use crate::state::State;
use crate::glass::GlassKind;
use crate::theme::{C_ACCENT, C_ACCENT_TEXT, C_AMBER, C_AMBER_ACCENT, C_AMBER_BG, C_AMBER_BORDER, C_BG, C_HOVER_LIGHT, C_INPUT_BG, C_INPUT_BORDER, C_MUTED, C_NAV_ACTIVE_BG, C_ROW_BORDER, C_ROW_HOVER, C_SECONDARY_BG, C_SURFACE, is_glass_mode, line_f, round_box, round_box_fa, round_box_g, round_box_ring, text_in, THEME_PERMILLE};
use crate::ui_widgets::btn_rect;
use crate::win32::{HDC, InvalidateRect, RECT};
use crate::redesign::{geom, kit};
use crate::redesign::pages::overview::{OvMetrics, TopBtn, search_has_query};
use crate::redesign::pages::overview_detail;
use crate::redesign::pages::overview_rows;
use crate::overview_data::{overview_filtered_items, overview_history_items};
use crate::overview_health::{overview_health_map, overview_health_ready};

pub fn draw(st: &State, hdc: HDC, m: &OvMetrics, top: &[TopBtn]) {
    draw_top(st, hdc, m, top);
    draw_search(st, hdc, m);
    draw_filter(st, hdc, m);
    if m.hist_mode {
        overview_rows::draw_history(st, hdc, m);
    } else {
        if st.ov_tab_undo { overview_rows::draw_undo_list(st, hdc, m); } else { overview_rows::draw_note_list(st, hdc, m); }
        overview_rows::draw_empty(st, hdc, m);
        overview_detail::draw(st, hdc, m);
    }
}

fn draw_top(st: &State, hdc: HDC, m: &OvMetrics, top: &[TopBtn]) {
    for b in top {
        let rc = geom::rect(b.x, m.row1_y, b.w, m.row1_h);
        let hov = geom::hovered_id(st, b.id);
        let pressed = geom::pressed_id(st, b.id);
        let sty = match b.style {
            0 => {
                let active = match b.id { BTN_OV_TAB_NOTES => !st.ov_tab_undo && st.ov_history_mode.is_none() && !st.ov_health_only,
                    BTN_OV_TAB_UNDO => st.ov_tab_undo, _ => st.ov_health_only && !st.ov_tab_undo };
                if active { kit::PillStyle::TabActive } else { kit::PillStyle::TabIdle }
            }
            1 => kit::PillStyle::AccentGhost,
            _ => kit::PillStyle::Outline,
        };
        let _reserve = if b.badge > 0 { st.px(20.0) } else { 0 };
        if b.style == 0 && b.badge > 0 {
            // 先画整颗胶囊底（选中态柔紫底 / 未选中透明或悬停浅底），再把「标签 + 计数」作为一组居中
            let active = sty == kit::PillStyle::TabActive;
            let fill = if active { C_NAV_ACTIVE_BG() } else if hov { C_ROW_HOVER() } else { C_BG() };
            if active { round_box_g(hdc, &rc, st.px(9.0), fill, None, GlassKind::Selected); }
            else if hov { round_box_g(hdc, &rc, st.px(9.0), fill, None, GlassKind::SubtleHover); }
            else if crate::glass::glass_draw_on() { round_box_g(hdc, &rc, st.px(9.0), C_ROW_HOVER(), None, GlassKind::Subtle); }
            else { round_box(hdc, &rc, st.px(9.0), fill, None); }
            // 空间不足时文本省略而不挤压徽标：标签可用宽度按当前胶囊宽减去徽标与间距实时裁剪
            let lbl_full = geom::text_w(st, &b.label, 12.5) + st.px(4.0);
            let bs = b.badge.to_string();
            let bw = (geom::text_w(st, &bs, 11.0) + st.px(9.0)).max(st.px(18.0));
            let avail = (rc.right - rc.left - st.px(8.0) - bw - st.px(6.0)).max(st.px(10.0));
            let lbl_w = lbl_full.min(avail);
            let total = lbl_w + st.px(6.0) + bw;
            let start = rc.left + ((rc.right - rc.left - total) / 2).max(4);
            let bg = if sty == kit::PillStyle::TabActive { C_SURFACE() } else { C_INPUT_BG() };
            let rl = geom::rect(start, rc.top, lbl_w, rc.bottom - rc.top);
            let mut rt = rl;
            text_in(hdc, &b.label, &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, if sty == kit::PillStyle::TabActive { C_ACCENT_TEXT() } else { C_MUTED() });
            let br = geom::rect(start + lbl_w + st.px(6.0), rc.top + (rc.bottom - rc.top - st.px(16.0)) / 2, bw, st.px(16.0));
            let bgc = if sty == kit::PillStyle::TabActive { C_ACCENT() } else { C_SECONDARY_BG() };
            let fgc = if sty == kit::PillStyle::TabActive { 0xFFFFFF } else { C_MUTED() };
            round_box_g(hdc, &br, st.px(8.0), bgc, None, if sty == kit::PillStyle::TabActive { GlassKind::Accent } else { GlassKind::Subtle });
            let mut rb = br;
            text_in(hdc, &bs, &mut rb, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, fgc);
            let _ = bg;
        } else {
            kit::draw_pill(st, hdc, rc, &b.label, sty, hov, pressed);
        }
    }
}

fn draw_search(st: &State, hdc: HDC, m: &OvMetrics) {
    let card = geom::rect(m.cx, m.search_y, m.cw, m.search_h);
    let focused = st.ov_search_focused;
    let border = if focused { C_ACCENT() } else { C_INPUT_BORDER() };
    // 原生 EDIT 无法透出玻璃底：卡片同样用不透明输入底色，让内嵌控件与圆角卡片无缝融合
    round_box_fa(hdc, &card, st.px(12.0), C_INPUT_BG(), Some(border), Some(255));
    let icon_cx = m.cx + st.px(20.0);
    let icon_cy = m.search_y + m.search_h / 2;
    let r = st.px(4.8).max(3);
    let rc = RECT { left: icon_cx - r, top: icon_cy - r, right: icon_cx + r, bottom: icon_cy + r };
    round_box_ring(hdc, &rc, r, C_INPUT_BG(), C_MUTED(), 1);
    line_f(hdc, icon_cx as f32 + 3.2 * st.scale, icon_cy as f32 + 3.4 * st.scale, icon_cx as f32 + 6.6 * st.scale, icon_cy as f32 + 6.8 * st.scale, C_MUTED(), 1.6 * st.scale);
    let has_q = search_has_query(st);
    if has_q {
        // 有搜索词时：右侧显示圆形清空按钮（点击后清空并保持焦点），替代 Ctrl K 键帽
        let cr = st.px(9.0);
        let ccx = m.cx + m.cw - st.px(19.0);
        let ccy = m.search_y + m.search_h / 2;
        let btn = geom::rect(ccx - cr, ccy - cr, cr * 2, cr * 2);
        round_box_g(hdc, &btn, cr, C_ROW_HOVER(), None, GlassKind::Flat);
        let d = st.px(3.0).max(2);
        line_f(hdc, (ccx - d) as f32, (ccy - d) as f32, (ccx + d) as f32, (ccy + d) as f32, C_MUTED(), 1.5 * st.scale);
        line_f(hdc, (ccx + d) as f32, (ccy - d) as f32, (ccx - d) as f32, (ccy + d) as f32, C_MUTED(), 1.5 * st.scale);
    } else {
        let kw = st.px(46.0);
        let kh = st.px(22.0);
        let krc = geom::rect(m.cx + m.cw - st.px(10.0) - kw, m.search_y + (m.search_h - kh) / 2, kw, kh);
        kit::draw_keycap(st, hdc, krc, "Ctrl K", false);
    }
    if !st.ov_search.is_null() {
        static OV_SEARCH_LAST_PERM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
        let perm = THEME_PERMILLE.load(std::sync::atomic::Ordering::Relaxed);
        if OV_SEARCH_LAST_PERM.swap(perm, std::sync::atomic::Ordering::Relaxed) != perm {
            unsafe { InvalidateRect(st.ov_search, std::ptr::null(), 1); }
        }
    }
}

fn draw_filter(st: &State, hdc: HDC, m: &OvMetrics) {
    let mut left_used = m.cx;
    if m.hist_mode {
        let hist = overview_history_items(st.ov_history_mode.as_deref().unwrap_or(""), 30);
        let back = st.buttons.iter().find(|b| b.id == BTN_OV_HISTORY_BACK && b.visible).map(btn_rect);
        if let Some(r) = back {
            let active = st.ov_history_mode.as_deref().map(|p| note_paths_match(p, p)).unwrap_or(false);
            let _ = active;
            kit::draw_pill(st, hdc, r, tr("← 返回列表"), kit::PillStyle::Outline, geom::hovered_id(st, BTN_OV_HISTORY_BACK), false);
            left_used = r.right;
        }
        let stats = trf("历史时间线 · 共 {} 个版本", &[&hist.len().to_string()]);
        draw_stats(st, hdc, m, left_used, &stats, C_MUTED());
        return;
    }
    // 过时筛选胶囊
    let on = st.ov_stale_only;
    let sr = st.buttons.iter().find(|b| b.id == BTN_OV_STALE_FILTER && b.visible).map(btn_rect).unwrap_or(geom::rect(m.cx, m.filter_y, 0, m.filter_h));
    let hov = geom::hovered_id(st, BTN_OV_STALE_FILTER);
    let bg = if on { C_AMBER_BG() } else if hov { C_HOVER_LIGHT() } else { C_INPUT_BG() };
    let border = if on { C_AMBER_BORDER() } else { C_ROW_BORDER() };
    let kind = if on { GlassKind::Tinted } else if hov { GlassKind::ControlHover } else { GlassKind::Control };
    // 非玻璃模式默认实色浅底；玻璃模式交给材质层按角色处理
    if is_glass_mode() { round_box_g(hdc, &sr, st.px(12.0), bg, Some(border), kind); } else { round_box(hdc, &sr, st.px(12.0), bg, Some(border)); }
    let dot_c = if on { C_AMBER_ACCENT() } else { C_MUTED() };
    let dr = st.px(5.0);
    let dcx = sr.left + st.px(11.0);
    let dcy = sr.top + (sr.bottom - sr.top) / 2;
    let dx = geom::rect(dcx - dr, dcy - dr, dr * 2, dr * 2);
    round_box_g(hdc, &dx, dr, dot_c, None, GlassKind::Flat);
    let mut rt = RECT { left: dcx + dr + st.px(6.0), top: sr.top, right: sr.right - st.px(8.0), bottom: sr.bottom };
    text_in(hdc, tr("只看可能过时"), &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, if on { C_AMBER() } else { C_MUTED() });
    left_used = sr.right;
    // 当前标签
    if !st.ov_filter_tag.is_empty() {
        if let Some(r) = st.buttons.iter().find(|b| b.id == BTN_OV_CLEAR_TAG && b.visible).map(btn_rect) {
            let (bgc, fgc) = tag_color(&st.ov_filter_tag);
            round_box_g(hdc, &r, st.px(12.0), bgc, Some(fgc), GlassKind::Tinted);
            let mut rt = r;
            let lbl = format!("× #{}", st.ov_filter_tag);
            text_in(hdc, &lbl, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, fgc);
            left_used = r.right;
        }
    }
    let shown = overview_filtered_items(st).len().to_string();
    let stats = if st.ov_tab_undo {
        trf("共 {} 条可撤销", &[&undo_log_len().to_string()])
    } else if st.ov_backlinks_mode.is_some() {
        trf("{} · 显示 {} 条", &[tr("反向引用来源"), &shown])
    } else if st.ov_health_only {
        if !overview_health_ready() {
            tr("后台体检中…").to_string()
        } else {
            let total = overview_health_map(st.hwnd).len().to_string();
            trf("共 {} 条待关注 · 显示 {} 条", &[&total, &shown])
        }
    } else {
        let total = index_stats_cached().0.to_string();
        trf("共 {} 条 · 显示 {} 条", &[&total, &shown])
    };
    draw_stats(st, hdc, m, left_used, &stats, C_MUTED());
}

fn draw_stats(st: &State, hdc: HDC, m: &OvMetrics, left_used: i32, stats: &str, color: u32) {
    let avail = (m.cx + m.cw) - left_used - st.px(14.0);
    if avail <= st.px(40.0) { return; }
    let tw = geom::text_w(st, stats, 12.5);
    let w = tw.min(avail);
    let mut rr = geom::rect(m.cx + m.cw - w, m.filter_y, w, m.filter_h);
    text_in(hdc, stats, &mut rr, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, color);
}
