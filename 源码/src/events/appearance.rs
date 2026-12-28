use core::ptr::null;
use std::sync::atomic::Ordering;
use crate::appearance_ops::{ap_keys_for_tab, ap_selected_key, apply_main_win_size, mod_group_defaults};
use crate::consts::{BTN_AP_CB_MINUS, BTN_AP_CB_PLUS, BTN_AP_CB_VAL, BTN_AP_CF_MINUS, BTN_AP_CF_PLUS, BTN_AP_CF_VAL, BTN_AP_CL_MINUS, BTN_AP_CL_PLUS, BTN_AP_CL_VAL, BTN_AP_CO_MINUS, BTN_AP_CO_PLUS, BTN_AP_CO_VAL, BTN_AP_CTHEME, BTN_AP_CTHEME_BASE, BTN_AP_CW_MINUS, BTN_AP_CW_PLUS, BTN_AP_CW_VAL, BTN_AP_DBLCTRL, BTN_AP_GHOST, BTN_AP_H_MINUS, BTN_AP_H_PLUS, BTN_AP_HOVER_PREVIEW, BTN_AP_LANG, BTN_AP_LANG_BASE, BTN_AP_MOD_DOWN, BTN_AP_MOD_RESET, BTN_AP_MOD_UP, BTN_AP_MODPILL_BASE, BTN_AP_MODROW_BASE, BTN_AP_MODVIS_BASE, BTN_AP_TAB_BASE, BTN_AP_W_MINUS, BTN_AP_W_PLUS, BTN_AP_WIN_COMPACT, BTN_AP_WIN_DEFAULT, BTN_AP_WIN_LARGE, BTN_AP_WIN_WIDE, BTN_COPY_AI_PROMPT};
use crate::hover::request_hover_card_preview;
use crate::i18n::{lang_is_en, set_language};
use crate::ini::dir_is_valid;
use crate::mcp::ai_note_prompt_text;
use crate::modcfg::{card_cfg_cached, card_cfg_save, ghost_hint_on, mod_is_hidden, mod_move_in_group, mod_reset_all, mod_set_hidden, set_ghost_hint};
use crate::noteindex::index_notes_snapshot;
use crate::pinboard::pinboard_refresh_theme;
use crate::quickpick::{DOUBLE_CTRL_ON, set_double_ctrl_enabled};
use crate::state::State;
use crate::win32::{copy_text_clipboard, InvalidateRect};

pub fn handle_appearance_button(st: &mut State, id: u32) -> bool {
    match id {
        BTN_COPY_AI_PROMPT => {
            if copy_text_clipboard(st.hwnd, &ai_note_prompt_text()) {
                st.ai_prompt_copied_until = st.now_ms() + 2000;
                st.status = "AI 提示词已复制，粘贴给 AI 即可让它规范读写备注并在出错时自行回滚".to_string();
                st.status_ok = true;
                st.ensure_timer();
            } else {
                st.status = "复制失败：无法访问剪贴板".to_string();
                st.status_ok = false;
            }
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        id if (BTN_AP_TAB_BASE..BTN_AP_TAB_BASE + 3).contains(&id) => {
            let nt = (id - BTN_AP_TAB_BASE) as u8;
            if nt != st.ap_tab {
                let (ox, ow) = crate::redesign::pages::appearance::indicator_geom(st);
                st.ap_ind.start(ox, ow);
                st.ap_tab = nt;
                st.ensure_timer();
            }
            st.ap_scroll = 0;
            st.page_scroll = 0;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_CF_VAL | BTN_AP_CW_VAL | BTN_AP_CL_VAL | BTN_AP_CO_VAL | BTN_AP_CB_VAL => {}
        id if (BTN_AP_CTHEME_BASE..BTN_AP_CTHEME_BASE + 3).contains(&id) => {
            let mut c = card_cfg_cached();
            c.theme = id - BTN_AP_CTHEME_BASE;
            card_cfg_save(c);
            pinboard_refresh_theme();
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        id if (BTN_AP_LANG_BASE..BTN_AP_LANG_BASE + 2).contains(&id) => {
            let to_en = id == BTN_AP_LANG_BASE + 1;
            if to_en != lang_is_en() {
                set_language(to_en);
                st.status = if to_en { "Interface language switched to English".to_string() } else { "界面语言已切换为中文".to_string() };
                st.status_ok = true;
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        id if (BTN_AP_MODPILL_BASE..BTN_AP_MODPILL_BASE + 100).contains(&id) => {
            let slot = (id - BTN_AP_MODPILL_BASE) as usize;
            let keys = ap_keys_for_tab(st.ap_tab);
            if let Some(k) = keys.get(slot) {
                let hide = !mod_is_hidden(k);
                mod_set_hidden(k, hide);
                st.ap_sel_key = k.clone();
                st.status = format!("{}「{}」", if hide { "已隐藏模块" } else { "已恢复显示模块" }, k);
                st.status_ok = true;
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        BTN_AP_W_MINUS | BTN_AP_W_PLUS => {
            let lw = (st.cw as f32 / st.scale).round() as i32 + if id == BTN_AP_W_PLUS { 40 } else { -40 };
            let lh = (st.ch as f32 / st.scale).round() as i32;
            apply_main_win_size(st, lw, lh);
        }
        BTN_AP_H_MINUS | BTN_AP_H_PLUS => {
            let lw = (st.cw as f32 / st.scale).round() as i32;
            let lh = (st.ch as f32 / st.scale).round() as i32 + if id == BTN_AP_H_PLUS { 40 } else { -40 };
            apply_main_win_size(st, lw, lh);
        }
        BTN_AP_WIN_COMPACT => apply_main_win_size(st, 760, 580),
        BTN_AP_WIN_DEFAULT => apply_main_win_size(st, 900, 600),
        BTN_AP_WIN_WIDE => apply_main_win_size(st, 1080, 640),
        BTN_AP_WIN_LARGE => apply_main_win_size(st, 1200, 760),
        BTN_AP_CF_MINUS | BTN_AP_CF_PLUS => {
            let mut c = card_cfg_cached();
            c.font_px = (if id == BTN_AP_CF_PLUS { c.font_px.saturating_add(1) } else { c.font_px.saturating_sub(1) }).clamp(11, 24);
            card_cfg_save(c);
            st.layout();
            pinboard_refresh_theme();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_CW_MINUS | BTN_AP_CW_PLUS => {
            let mut c = card_cfg_cached();
            c.max_w = (c.max_w as i32 + if id == BTN_AP_CW_PLUS { 20 } else { -20 }).clamp(260, 680) as u32;
            card_cfg_save(c);
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_CL_MINUS | BTN_AP_CL_PLUS => {
            let mut c = card_cfg_cached();
            c.max_lines = (if id == BTN_AP_CL_PLUS { c.max_lines.saturating_add(1) } else { c.max_lines.saturating_sub(1) }).clamp(3, 24);
            card_cfg_save(c);
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_CTHEME => {
            let mut c = card_cfg_cached();
            c.theme = (c.theme + 1) % 3;
            card_cfg_save(c);
            pinboard_refresh_theme();
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_CO_MINUS | BTN_AP_CO_PLUS => {
            let mut c = card_cfg_cached();
            c.opacity = (c.opacity as i32 + if id == BTN_AP_CO_PLUS { 5 } else { -5 }).clamp(80, 100) as u32;
            card_cfg_save(c);
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_CB_MINUS | BTN_AP_CB_PLUS => {
            let mut c = card_cfg_cached();
            c.border = (c.border as i32 + if id == BTN_AP_CB_PLUS { 20 } else { -20 }).clamp(0, 100) as u32;
            card_cfg_save(c);
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_GHOST => {
            let on = !ghost_hint_on();
            set_ghost_hint(on);
            st.status = if on { "已开启无备注文件夹悬停轻提示：悬停达到延迟时显示「＋ 备注」小胶囊，点击即可写第一条备注".to_string() } else { "已关闭无备注文件夹悬停轻提示".to_string() };
            st.status_ok = true;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_LANG => {
            let to_en = !lang_is_en();
            set_language(to_en);
            st.status = if to_en { "Interface language switched to English".to_string() } else { "界面语言已切换为中文".to_string() };
            st.status_ok = true;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_DBLCTRL => {
            let on = DOUBLE_CTRL_ON.load(Ordering::Relaxed);
            set_double_ctrl_enabled(st, !on);
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }        BTN_AP_HOVER_PREVIEW => {
            let folder = index_notes_snapshot().first().map(|it| it.path.clone()).filter(|p| dir_is_valid(p))
                .or_else(|| std::env::var("USERPROFILE").ok().filter(|p| dir_is_valid(p)))
                .unwrap_or_else(|| "C:\\".to_string());
            request_hover_card_preview(folder);
            st.status = "已弹出悬停卡片预览：移入卡片可点击底部按钮，15 秒后自动消失".to_string();
            st.status_ok = true;
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        BTN_AP_MOD_UP | BTN_AP_MOD_DOWN => {
            let key = ap_selected_key(st);
            if !key.is_empty() {
                let defs = mod_group_defaults(&key);
                mod_move_in_group(defs, &key, if id == BTN_AP_MOD_UP { -1 } else { 1 });
                st.ap_sel_key = key.clone();
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        BTN_AP_MODVIS_BASE => {
            let key = ap_selected_key(st);
            if !key.is_empty() {
                let hide = !mod_is_hidden(&key);
                mod_set_hidden(&key, hide);
                st.ap_sel_key = key.clone();
                st.status = format!("{}「{}」", if hide { "已隐藏模块" } else { "已恢复显示模块" }, key);
                st.status_ok = true;
                st.layout();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        BTN_AP_MOD_RESET => {
            mod_reset_all();
            st.ap_sel_key.clear();
            st.ap_scroll = 0;
            st.status = "已恢复全部页面模块的默认显隐与排序".to_string();
            st.status_ok = true;
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
        }
        id if (BTN_AP_MODROW_BASE..BTN_AP_MODROW_BASE + 100).contains(&id) => {
            // 按钮 id 里已编码全局模块下标（不是视口槽位），不能再加 ap_scroll，否则滚动后点选错行
            let slot = (id - BTN_AP_MODROW_BASE) as usize;
            let keys = ap_keys_for_tab(st.ap_tab);
            if let Some(k) = keys.get(slot) {
                st.ap_sel_key = k.clone();
                unsafe { InvalidateRect(st.hwnd, null(), 0); }
            }
        }
        _ => return false,
    }
    true
}
