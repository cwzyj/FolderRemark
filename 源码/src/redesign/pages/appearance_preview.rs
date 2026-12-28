//! 外观与卡片页 · tab0 右侧「悬停卡片预览」面板：面板外框 + 舞台 + 共享真实悬停卡绘制 + 底部参数事实行。
use crate::consts::{DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER};
use crate::i18n::{tr, trf};
use crate::modcfg::{CardAppearance, mod_is_hidden};
use crate::state::State;
use crate::glass::{draw_cached_layer, with_glass_draw_off, GlassKind};
use crate::theme::{C_ACCENT_SOFT, C_FAINT, C_GREEN_TEXT, C_MUTED, C_PILL_BG, C_ROW_BG, C_ROW_BORDER, C_SUCCESS_BG, C_SURFACE, C_TITLE, lerp_color, round_box_g, text_in};
use crate::win32::{HDC, RECT};
use crate::redesign::{geom, kit};
use super::hover_card_art::draw_hover_card_art;

#[inline]
fn mix(h: &mut u64, v: u64) { *h ^= v; *h = h.wrapping_mul(0x0000_0100_0000_01B3); }

/// 预览舞台缓存 key：几何、主题/毛玻璃、语言、卡片参数与模块显隐都要参与，背景哈希再兜底校验。
pub(super) fn stage_cache_key(st: &State, rc: RECT, cfg: Option<&CardAppearance>) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for v in [rc.left as i64 as u64, rc.top as i64 as u64, rc.right as i64 as u64, rc.bottom as i64 as u64,
              (st.scale * 1000.0).round() as u64, crate::theme::glass_opacity() as u64,
              crate::i18n::LANG_MODE.load(std::sync::atomic::Ordering::Relaxed) as u64,
              (crate::theme::is_dark_mode() as u64) | ((crate::theme::is_glass_mode() as u64) << 1)
                  | ((crate::glass::glass_draw_on() as u64) << 2) | ((st.ap_sel_key.starts_with("hc_") as u64) << 3)] {
        mix(&mut h, v);
    }
    let mut hidden = 0u64;
    for (i, k) in ["hc_tags", "hc_stats", "hc_stale", "ed_links", "ed_history", "ed_rollback", "ed_meter"].iter().enumerate() {
        if mod_is_hidden(k) { hidden |= 1 << i; }
    }
    mix(&mut h, hidden);
    if let Some(c) = cfg {
        for v in [c.font_px, c.max_w, c.max_lines, c.theme, c.opacity, c.border] { mix(&mut h, v as u64); }
    }
    h
}

pub fn draw_preview_panel(st: &State, hdc: HDC, rc: RECT, cfg: &CardAppearance) {
    if rc.right <= rc.left || rc.bottom <= rc.top { return; }
    round_box_g(hdc, &rc, st.px(16.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);
    // 轻微的角落色晕（近似原型 radial-gradient 光斑）；纯装饰平铺色块，不参与玻璃高光/投影
    let blob = geom::rect(rc.right - st.px(104.0), rc.top + st.px(10.0), st.px(88.0), st.px(88.0));
    round_box_g(hdc, &blob, st.px(44.0), lerp_color(C_SURFACE(), C_ACCENT_SOFT(), 0.28), None, GlassKind::Flat);
    let blob2 = geom::rect(rc.left + st.px(8.0), rc.bottom - st.px(58.0), st.px(74.0), st.px(50.0));
    round_box_g(hdc, &blob2, st.px(25.0), lerp_color(C_SURFACE(), C_PILL_BG(), 0.24), None, GlassKind::Flat);

    // 头部：LIVE PREVIEW / 悬停卡片预览 / 实时绿色胶囊
    let mut rle = RECT { left: rc.left + st.px(16.0), top: rc.top + st.px(12.0), right: rc.right - st.px(70.0), bottom: rc.top + st.px(28.0) };
    text_in(hdc, "LIVE PREVIEW", &mut rle, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_mono, C_FAINT());
    let mut rlt = RECT { left: rc.left + st.px(16.0), top: rc.top + st.px(27.0), right: rc.right - st.px(16.0), bottom: rc.top + st.px(46.0) };
    text_in(hdc, tr("悬停卡片预览"), &mut rlt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, C_TITLE());
    let live = geom::rect(rc.right - st.px(64.0), rc.top + st.px(13.0), st.px(48.0), st.px(20.0));
    kit::draw_pill_text(st, hdc, live, tr("● 实时"), C_SUCCESS_BG(), C_GREEN_TEXT());

    // 舞台：模拟桌面/资源管理器背景，玻璃不透明度变化更直观
    let stage = geom::rect(rc.left + st.px(14.0), rc.top + st.px(54.0), rc.right - rc.left - st.px(28.0), (rc.bottom - rc.top - st.px(54.0) - st.px(30.0)).max(st.px(120.0)));
    let stage_bg = lerp_color(C_SURFACE(), C_ROW_BG(), 0.70);
    let key = stage_cache_key(st, stage, Some(cfg));
    draw_cached_layer(1, key, (stage.left - 2, stage.top - 2, stage.right + 3, stage.bottom + 3), || {
        round_box_g(hdc, &stage, st.px(13.0), stage_bg, Some(C_ROW_BORDER()), GlassKind::Recessed);
        let b1 = geom::rect(stage.right - st.px(82.0), stage.top + st.px(8.0), st.px(68.0), st.px(68.0));
        round_box_g(hdc, &b1, st.px(34.0), lerp_color(stage_bg, C_ACCENT_SOFT(), 0.65), None, GlassKind::Flat);
        let b2 = geom::rect(stage.left + st.px(8.0), stage.bottom - st.px(56.0), st.px(62.0), st.px(44.0));
        round_box_g(hdc, &b2, st.px(22.0), lerp_color(stage_bg, C_PILL_BG(), 0.55), None, GlassKind::Flat);
        // 真实悬停卡是独立分层窗口的不透明 GDI+ 绘制，预览必须复刻同一外观，不能套主窗玻璃材质
        with_glass_draw_off(|| draw_hover_card_art(st, hdc, stage, cfg));
    });

    // 底部一行事实胶囊文字
    let facts = format!(
        "{} · {} · {}",
        trf("字号 {} px", &[&cfg.font_px.to_string()]),
        trf("{} 行", &[&cfg.max_lines.to_string()]),
        trf("不透明度 {}%", &[&cfg.opacity.to_string()]),
    );
    let mut rf = RECT { left: rc.left + st.px(16.0), top: rc.bottom - st.px(27.0), right: rc.right - st.px(16.0), bottom: rc.bottom - st.px(8.0) };
    text_in(hdc, &facts, &mut rf, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
}