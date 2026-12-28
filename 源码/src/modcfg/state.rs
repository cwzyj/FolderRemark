use crate::config::{cfg_sz_get, cfg_sz_set};
use crate::modcfg::{format_csv_keys, hidden_list_with, MOD_CATALOG, move_key_in_group, ordered_keys_from, parse_csv_keys};
use std::sync::{Mutex, OnceLock};

// ---------- 缓存 + 注册表读写 ----------

pub struct ModState {
    hidden_csv: String,
    order_csv: String,
}

pub static MOD_STATE: OnceLock<Mutex<ModState>> = OnceLock::new();

pub fn mod_cell() -> &'static Mutex<ModState> {
    MOD_STATE.get_or_init(|| {
        let hidden_csv = cfg_sz_get("HiddenModules").unwrap_or_default();
        MOD_HIDDEN_MASK.store(hidden_mask_from_csv(&hidden_csv), std::sync::atomic::Ordering::Relaxed);
        Mutex::new(ModState {
            hidden_csv,
            order_csv: cfg_sz_get("ModOrder").unwrap_or_default(),
        })
    })
}

pub fn modcfg_reload() {
    let cell = mod_cell();
    if let Ok(mut s) = cell.lock() {
        s.hidden_csv = cfg_sz_get("HiddenModules").unwrap_or_default();
        s.order_csv = cfg_sz_get("ModOrder").unwrap_or_default();
        MOD_HIDDEN_MASK.store(hidden_mask_from_csv(&s.hidden_csv), std::sync::atomic::Ordering::Relaxed);
    }
}

pub static MOD_HIDDEN_MASK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// 纯函数：把隐藏模块 CSV 编译成按 MOD_CATALOG 下标排列的 u32 位掩码（目录共 22 个 key，远小于 32）
pub fn hidden_mask_from_csv(csv: &str) -> u32 {
    let keys = parse_csv_keys(csv);
    let mut mask = 0u32;
    for (i, m) in MOD_CATALOG.iter().enumerate() {
        if keys.iter().any(|k| k == m.key) {
            mask |= 1u32 << i;
        }
    }
    mask
}

pub fn mod_is_hidden(key: &str) -> bool {
    mod_cell();
    if let Some(idx) = MOD_CATALOG.iter().position(|m| m.key == key) {
        return (MOD_HIDDEN_MASK.load(std::sync::atomic::Ordering::Relaxed) & (1u32 << idx)) != 0;
    }
    if let Ok(s) = mod_cell().lock() {
        return s.hidden_csv.split(',').any(|t| t.trim() == key);
    }
    false
}
/// 页面布局用：按自定义顺序返回可见模块 key 列表
pub fn mod_visible_ordered(defaults: &[&str]) -> Vec<String> {
    let csv = mod_cell().lock().map(|s| s.order_csv.clone()).unwrap_or_default();
    ordered_keys_from(defaults, &csv).into_iter().filter(|k| !mod_is_hidden(k)).collect()
}

/// 外观设置页用：按自定义顺序返回全部模块（含已隐藏的，供用户重新开启）
pub fn mod_all_ordered(defaults: &[&str]) -> Vec<String> {
    let csv = mod_cell().lock().map(|s| s.order_csv.clone()).unwrap_or_default();
    ordered_keys_from(defaults, &csv)
}

pub fn mod_set_hidden(key: &str, hide: bool) {
    let cell = mod_cell();
    let next_csv = if let Ok(mut s) = cell.lock() {
        let v = hidden_list_with(&s.hidden_csv, key, hide);
        let joined = format_csv_keys(&v);
        s.hidden_csv = joined.clone();
        MOD_HIDDEN_MASK.store(hidden_mask_from_csv(&s.hidden_csv), std::sync::atomic::Ordering::Relaxed);
        joined
    } else { return };
    cfg_sz_set("HiddenModules", &next_csv);
}

pub fn mod_move_in_group(defaults: &[&str], key: &str, delta: i32) {
    let cell = mod_cell();
    let next_csv = if let Ok(mut s) = cell.lock() {
        let ordered = ordered_keys_from(defaults, &s.order_csv);
        let moved = move_key_in_group(&ordered, key, delta);
        let joined = format_csv_keys(&moved);
        s.order_csv = joined.clone();
        joined
    } else { return };
    cfg_sz_set("ModOrder", &next_csv);
}

pub fn mod_reset_all() {
    cfg_sz_set("HiddenModules", "");
    cfg_sz_set("ModOrder", "");
    modcfg_reload();
}

// ---------- 悬停卡片外观自定义（38 项） ----------
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardAppearance {
    pub font_px: u32,    // 11..=24，默认 14
    pub max_w: u32,      // 260..=680 逻辑像素，默认 380
    pub max_lines: u32,  // 3..=24，默认 10
    pub theme: u32,      // 0 跟随系统 / 1 固定浅色 / 2 固定深色
    pub opacity: u32,    // 80..=100，卡片整体不透明度（玻璃质感微调），默认 94
    pub border: u32,     // 0..=100，边框强度，默认 60
}

pub fn card_cfg_clamped(font_px: u32, max_w: u32, max_lines: u32, theme: u32) -> CardAppearance {
    card_cfg_clamped_full(font_px, max_w, max_lines, theme, 94, 60)
}

pub fn card_cfg_clamped_full(font_px: u32, max_w: u32, max_lines: u32, theme: u32, opacity: u32, border: u32) -> CardAppearance {
    CardAppearance {
        font_px: font_px.clamp(11, 24),
        max_w: max_w.clamp(260, 680),
        max_lines: max_lines.clamp(3, 24),
        theme: match theme { 0..=2 => theme, _ => 0 },
        opacity: opacity.clamp(80, 100),
        border: border.min(100),
    }
}


// ---------- 40 卡片玻璃质感：纯色混合 / 透明度 / 边框强度 ----------
pub fn blend_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |sa: u32, sb: u32| -> u32 {
        
        ((sa as f32) * (1.0 - t) + (sb as f32) * t).round().clamp(0.0, 255.0) as u32
    };
    (mix((a >> 16) & 0xFF, (b >> 16) & 0xFF) << 16)
        | (mix((a >> 8) & 0xFF, (b >> 8) & 0xFF) << 8)
        | mix(a & 0xFF, b & 0xFF)
}

/// 0..100 边框强度：弱化时融进背景，增强时略微混入强调色；避免生硬黑线。
pub fn card_border_effective(bg: u32, base_border: u32, accent: u32, strength: u32) -> u32 {
    let s = strength.min(100) as f32 / 100.0;
    if s <= 0.5 {
        blend_rgb(bg, base_border, 0.30 + s * 1.40)
    } else {
        blend_rgb(base_border, accent, (s - 0.5) * 0.70)
    }
}

/// 玻璃卡片顶部内侧的一道极细高光。
pub fn card_highlight_effective(bg: u32, dark: bool) -> u32 {
    blend_rgb(bg, 0xFFFFFF, if dark { 0.10 } else { 0.42 })
}

pub fn card_layer_alpha(opacity: u32) -> u8 {
    (((opacity.clamp(80, 100) as f32) / 100.0 * 255.0).round() as u8).max(1)
}

