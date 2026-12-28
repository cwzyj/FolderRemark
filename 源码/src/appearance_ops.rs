//! 外观设置页用到的纯配置辅助：键位列表、分组默认值、当前选中键与主窗尺寸应用。
//! 页面布局与绘制在 `redesign::pages::appearance`，这里只保留无 UI 依赖、可单测的操作。

use core::ptr::{null, null_mut};
use crate::consts::{WIN_MIN_H, WIN_MIN_W};
use crate::modcfg::{G0_DEFAULT, G1_DEFAULT, G2_DEFAULT, mod_all_ordered};
use crate::state::State;
use crate::win32::{GetWindowRect, InvalidateRect, RECT, SetWindowPos};

/// 按当前主窗尺寸（逻辑像素）下发窗口大小并刷新布局。
pub fn apply_main_win_size(st: &mut State, logical_w: i32, logical_h: i32) {
    let lw = logical_w.clamp(WIN_MIN_W as i32, 2200);
    let lh = logical_h.clamp(WIN_MIN_H as i32, 1600);
    let pw = st.px(lw as f32);
    let ph = st.px(lh as f32);
    unsafe {
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(st.hwnd, &mut rc);
        SetWindowPos(st.hwnd, null_mut(), rc.left, rc.top, pw, ph, 0x0004); // SWP_NOZORDER
    }
    st.cw = pw;
    st.ch = ph;
    st.layout();
    st.status = format!("主窗口尺寸已设为 {} × {}（已记忆，可直接拖窗口边缘微调）", lw, lh);
    st.status_ok = true;
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

/// 外观页某个标签页（0 卡片外观 / 1 窗口组件）按当前排序返回全部模块 key。
pub fn ap_keys_for_tab(tab: u8) -> Vec<String> {
    match tab {
        1 => mod_all_ordered(G0_DEFAULT),
        _ => {
            let mut v = mod_all_ordered(G1_DEFAULT);
            v.extend(mod_all_ordered(G2_DEFAULT));
            v
        }
    }
}

fn mod_key_group(k: &str) -> u8 {
    if G1_DEFAULT.contains(&k) { 1 } else if G2_DEFAULT.contains(&k) { 2 } else { 0 }
}

/// 模块 key 所属分组的默认顺序（窗口/卡片/其他）。
pub fn mod_group_defaults(k: &str) -> &'static [&'static str] {
    match mod_key_group(k) {
        1 => G1_DEFAULT,
        2 => G2_DEFAULT,
        _ => G0_DEFAULT,
    }
}

/// 当前选中的外观模块 key；失效时回退到滚动位置对应项。
pub fn ap_selected_key(st: &State) -> String {
    let keys = ap_keys_for_tab(st.ap_tab);
    if keys.iter().any(|k| k == &st.ap_sel_key) {
        st.ap_sel_key.clone()
    } else {
        keys.get(st.ap_scroll).cloned().unwrap_or_default()
    }
}