//! 外观与卡片页 · tab2「卡片与小窗」右侧实时预览面板（list-detail）：
//! 选中的编辑小窗模块（ed_*）显示按真实 `FolderRemarkEditorWnd` 还原的右键备注卡片；
//! 选中的悬停卡片模块（hc_*）显示按真实悬停卡结构还原的悬停卡片（无伪标题/文件夹图标）。
//! 模块显隐开关直接读取 `mod_is_hidden`，隐藏/显示/恢复默认后即时刷新。
use crate::consts::{DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER};
use crate::i18n::tr;
use crate::modcfg::card_cfg_cached;
use crate::state::State;
use crate::glass::{draw_cached_layer, with_glass_draw_off, GlassKind};
use crate::theme::{C_GREEN_TEXT, C_ROW_BG, C_ROW_BORDER, C_SUCCESS_BG, C_SURFACE, C_TITLE, lerp_color, round_box_g, text_in};
use crate::win32::{HDC, RECT};
use crate::redesign::{geom, kit};
use super::appearance_preview::stage_cache_key;
use super::editor_card_art::draw_editor_card_art;
use super::hover_card_art::draw_hover_card_art;

/// 当前选中行是否属于悬停卡片分组（hc_*）；默认选中编辑小窗首行，预览右键备注卡片。
pub fn selected_is_hover(st: &State) -> bool {
    st.ap_sel_key.starts_with("hc_")
}

pub fn draw_mod_preview(st: &State, hdc: HDC, rc: RECT) {
    if rc.right <= rc.left || rc.bottom <= rc.top { return; }
    let hover = selected_is_hover(st);
    round_box_g(hdc, &rc, st.px(16.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);

    // 头部单行标题 + 实时胶囊（去掉多余的 LIVE PREVIEW 小字，降低拥挤感）
    let title = if hover { tr("悬停卡片预览") } else { tr("右键备注卡片") };
    let mut rt = RECT { left: rc.left + st.px(16.0), top: rc.top + st.px(10.0), right: rc.right - st.px(70.0), bottom: rc.top + st.px(34.0) };
    text_in(hdc, title, &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, C_TITLE());
    let live = geom::rect(rc.right - st.px(64.0), rc.top + st.px(12.0), st.px(48.0), st.px(20.0));
    kit::draw_pill_text(st, hdc, live, tr("● 实时"), C_SUCCESS_BG(), C_GREEN_TEXT());

    // 舞台：统一用柔和的暖灰底板托住卡片，居中展示完整窗口/卡片轮廓
    let stage = geom::rect(rc.left + st.px(12.0), rc.top + st.px(44.0), rc.right - rc.left - st.px(24.0), (rc.bottom - rc.top - st.px(56.0)).max(st.px(120.0)));
    let stage_bg = lerp_color(C_SURFACE(), C_ROW_BG(), 0.70);
    let cfg_opt = if hover { Some(card_cfg_cached()) } else { None };
    let key = stage_cache_key(st, stage, cfg_opt.as_ref());
    draw_cached_layer(2, key, (stage.left - 2, stage.top - 2, stage.right + 3, stage.bottom + 3), || {
        round_box_g(hdc, &stage, st.px(13.0), stage_bg, Some(C_ROW_BORDER()), GlassKind::Recessed);
        // 预览复刻真实悬停卡/编辑小窗的不透明画法
        with_glass_draw_off(|| if hover {
            let cfg = card_cfg_cached();
            draw_hover_card_art(st, hdc, stage, &cfg);
        } else {
            draw_editor_card_art(st, hdc, stage);
        });
    });
}