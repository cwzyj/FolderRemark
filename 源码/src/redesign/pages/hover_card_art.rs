//! 真实悬停卡片绘制（预览共用）：按真实 `hover/04_card_proc.rs` 的结构与配色绘制一张悬停卡，
//! 不含任何伪标题 / 文件夹图标；正文 → 彩色标签 → 目录统计 → 过时提醒顺序与真实卡片一致。
//! tab0 外观预览与 tab2「卡片与小窗」悬停卡片预览共用本函数，避免各画一套导致失真。
use crate::consts::{DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_TOP, DT_VCENTER, DT_WORDBREAK};
use crate::i18n::tr;
use crate::modcfg::{card_border_effective, card_highlight_effective, card_theme_is_dark, CardAppearance, mod_is_hidden, note_card_colors_for};
use crate::noteindex::tag_color_for;
use crate::state::State;
use crate::theme::{cached_font, measure_text_height, C_ROW_BG, C_SURFACE, cref, lerp_color, round_box, text_in};
use crate::win32::{HDC, RECT};
use crate::redesign::geom;

/// 在 `stage` 舞台上居中绘制一张真实悬停卡片（不画舞台背景，由调用方负责面板底板）。
pub fn draw_hover_card_art(st: &State, hdc: HDC, stage: RECT, cfg: &CardAppearance) {
    if stage.right <= stage.left || stage.bottom <= stage.top { return; }
    let stage_bg = lerp_color(C_SURFACE(), C_ROW_BG(), 0.70);
    let dark_theme = card_theme_is_dark(cfg);
    let c = note_card_colors_for(dark_theme);
    let accent_rgb = if dark_theme { 0x60A5FA } else { 0x2563EB };
    let opacity = cfg.opacity.clamp(80, 100) as f32 / 100.0;
    let body_lpx = cfg.font_px.clamp(11, 24) as f32;
    let body_fpx = ((body_lpx * st.scale).round() as i32).max(10);
    let line_h = ((body_lpx * st.scale * 1.42).ceil() as i32).max(12);
    let small_lpx = (body_lpx * 0.80).max(10.5);
    let small_fpx = ((small_lpx * st.scale).round() as i32).max(10);
    let pad_x = st.px(12.0);
    let pad_y = st.px(10.0);
    let vgap = st.px(6.0);
    let tags_on = !mod_is_hidden("hc_tags");
    let stats_on = !mod_is_hidden("hc_stats");
    let stale_on = !mod_is_hidden("hc_stale");
    let pill_h = st.px(20.0).max(18);
    let stats_h = st.px(20.0);
    let stale_h = st.px(24.0);

    // 卡片宽度：把 260..680 的宽度上限映射到舞台可用宽度，拖动「宽度上限」能看到卡片收放与换行变化
    let stage_w = stage.right - stage.left;
    let max_card_w = (stage_w - st.px(16.0)).max(st.px(96.0));
    let ratio = ((cfg.max_w as f32 - 260.0) / 420.0).clamp(0.0, 1.0);
    let want_w = ((max_card_w as f32) * (0.90 + 0.08 * ratio)).round() as i32;
    let card_w = want_w.clamp(st.px(110.0), max_card_w);
    let inner_w = (card_w - pad_x * 2).max(st.px(40.0));

    // 块间高度：与真实悬停卡保持同一顺序（正文 → #标签 → 统计 → 过时提醒）
    let mut extras = 0;
    if tags_on { extras += vgap + pill_h + vgap; }
    if stats_on { extras += st.px(2.0) + stats_h; }
    if stale_on { extras += vgap / 2 + stale_h; }
    let max_card_h = (stage.bottom - stage.top - st.px(16.0)).max(st.px(72.0));
    let max_body_h = (max_card_h - pad_y * 2 - extras).max(line_h);

    let body = tr("周五前把客户素材整理完，按项目归档后发给设计组。若还有新增文件，记得同步更新这里的备注。");
    let f_body = cached_font(body_fpx, 400, "Microsoft YaHei UI");
    let f_small = cached_font(small_fpx, 600, "Microsoft YaHei UI");
    // 测量宽度略收窄：GDI DrawTextW 与 GDI+ 绘制折行/行距略有差异，留余量避免最后一行被误省略号
    let measure_w = (inner_w - st.px(12.0)).max(st.px(40.0));
    let full_body_h = measure_text_height(f_body, body, measure_w) + st.px(2.0);
    let cap_lines_h = line_h * cfg.max_lines.clamp(3, 24) as i32;
    let body_h = full_body_h.min(cap_lines_h).min(max_body_h).max(line_h);

    let mut ry = pad_y + body_h;
    let tags_top = if tags_on { let t = ry + vgap; ry = t + pill_h + vgap; t } else { ry };
    let stats_top = if stats_on { let t = ry + st.px(2.0); ry = t + stats_h; t } else { ry };
    let stale_top = if stale_on { let t = ry + vgap / 2; ry = t + stale_h; t } else { ry };
    let card_h = (ry + pad_y).min(max_card_h).max(st.px(48.0));
    let card = geom::rect(stage.left + (stage_w - card_w) / 2, stage.top + ((stage.bottom - stage.top) - card_h) / 2, card_w, card_h);

    // 与悬停卡 04_card_proc 同一套配色与边框算法；按层透明度与舞台底色混合模拟玻璃效果
    let base_bg = cref(c.bg);
    let eff_border = cref(card_border_effective(c.bg, c.border, accent_rgb, cfg.border));
    let hl = cref(card_highlight_effective(c.bg, dark_theme));
    let card_bg = lerp_color(stage_bg, base_bg, opacity);
    let border_c = lerp_color(stage_bg, eff_border, opacity);
    let hl_c = lerp_color(stage_bg, hl, opacity);
    let shadow = geom::rect(card.left, card.top + st.px(3.0), card_w, card_h);
    round_box(hdc, &shadow, st.px(9.0), lerp_color(stage_bg, cref(0x000000), if dark_theme { 0.26 } else { 0.10 }), None);
    round_box(hdc, &card, st.px(9.0), card_bg, Some(border_c));
    let hr = geom::rect(card.left + st.px(11.0), card.top + 1, card_w - st.px(22.0), st.px(1.0).max(1));
    round_box(hdc, &hr, 1, hl_c, None);

    // 正文（真实悬停卡顶部就是备注正文，无伪标题/图钉）
    if !f_body.is_null() {
        let mut rb = RECT { left: card.left + pad_x, top: card.top + pad_y, right: card.right - pad_x, bottom: card.top + pad_y + body_h };
        text_in(hdc, body, &mut rb, DT_LEFT | DT_TOP | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX, f_body, cref(c.text));
    }
    // 标签行
    if tags_on {
        let mut tx = card.left + pad_x;
        let max_right = card.right - pad_x;
        for tag in [tr("客户"), tr("素材")] {
            let label = format!("#{}", tag);
            let tw = geom::text_w(st, &label, small_lpx) + st.px(16.0);
            if tx + tw > max_right { break; }
            let pr = geom::rect(tx, card.top + tags_top, tw, pill_h);
            let (tbg, tfg) = tag_color_for(tag, dark_theme);
            round_box(hdc, &pr, pill_h / 2, cref(tbg), None);
            if !f_small.is_null() {
                let mut rt = pr;
                text_in(hdc, &label, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, f_small, cref(tfg));
            }
            tx += tw + st.px(6.0);
        }
    }
    // 统计行
    if stats_on && !f_small.is_null() {
        let mut sr = RECT { left: card.left + pad_x, top: card.top + stats_top, right: card.right - pad_x, bottom: card.top + stats_top + stats_h };
        text_in(hdc, tr("12 个文件 · 3 个子目录"), &mut sr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_small, cref(c.muted));
    }
    // 过时提醒横幅
    if stale_on {
        let sr = geom::rect(card.left + pad_x, card.top + stale_top, inner_w, stale_h);
        let (bg, fg) = if dark_theme { (0x3B2E18, 0xF7C35F) } else { (0xFFF3D6, 0x8A5300) };
        round_box(hdc, &sr, st.px(6.0), cref(bg), None);
        if !f_small.is_null() {
            let mut rtxt = RECT { left: sr.left + st.px(7.0), top: sr.top, right: sr.right - st.px(4.0), bottom: sr.bottom };
            text_in(hdc, tr("目录变化较大 · 更新基线"), &mut rtxt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_small, cref(fg));
        }
    }
}