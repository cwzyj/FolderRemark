use crate::consts::{GLASS_OPACITY_DEFAULT, GLASS_OPACITY_MAX, GLASS_OPACITY_MIN};
use crate::registry::reg_dword_get;

pub const fn cref(v: u32) -> u32 {
    ((v & 0xFF) << 16) | (v & 0xFF00) | ((v >> 16) & 0xFF)
}

pub static DARK_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 毛玻璃半透明界面开关（设置页可切换，持久化在 HKCU\Software\FolderRemark\GlassMode）
pub static GLASS_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 毛玻璃不透明度（百分比，25–95，默认 60 对应原先视觉）
pub static GLASS_OPACITY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(GLASS_OPACITY_DEFAULT);

#[inline]
pub fn glass_opacity() -> u32 { GLASS_OPACITY.load(std::sync::atomic::Ordering::Relaxed).clamp(GLASS_OPACITY_MIN, GLASS_OPACITY_MAX) }

#[inline]
pub fn set_glass_opacity(v: u32) { GLASS_OPACITY.store(v.clamp(GLASS_OPACITY_MIN, GLASS_OPACITY_MAX), std::sync::atomic::Ordering::Relaxed); }

pub static THEME_PREV_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub static THEME_PERMILLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);

#[inline]
pub fn is_dark_mode() -> bool { DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) }

#[inline]
pub fn is_glass_mode() -> bool { GLASS_MODE.load(std::sync::atomic::Ordering::Relaxed) }

pub fn lerp_hex(a: u32, b: u32, t: f32) -> u32 {
    let ch = |sh: u32| -> u32 {
        let x = (a >> sh) & 0xFF;
        let y = (b >> sh) & 0xFF;
        (x as f32 + (y as f32 - x as f32) * t).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// 入参 light/dark 均为 0xRRGGBB；支持 220ms 深浅色主题交叉淡入淡出
#[inline]
pub fn cc(light: u32, dark: u32) -> u32 {
    let cur = if is_dark_mode() { dark } else { light };
    let perm = THEME_PERMILLE.load(std::sync::atomic::Ordering::Relaxed);
    let out = if perm >= 1000 {
        cur
    } else {
        let prev = if THEME_PREV_DARK.load(std::sync::atomic::Ordering::Relaxed) { dark } else { light };
        lerp_hex(prev, cur, perm as f32 / 1000.0)
    };
    cref(out)
}

pub fn system_dark_mode() -> bool {
    reg_dword_get(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(0)
}

// 柔和纸感暖中性色 + Linear 低饱和靛蓝 #5E6AD2 点缀（参考 Fluent 弱填充与 Linear 色板）
pub fn C_SIDEBAR_BG() -> u32 { cc(0xF1F0EA, 0x1D1D21) }

pub fn C_SURFACE() -> u32 { cc(0xFFFFFF, 0x202024) }

pub fn C_ACCENT_TEXT() -> u32 { cc(0x4F58B8, 0xB0B6F7) }

pub fn C_DANGER_TEXT() -> u32 { cc(0xC43D3D, 0xF28585) }

pub fn C_GREEN_TEXT() -> u32 { cc(0x24795B, 0x6EE7B7) }

pub fn C_TEXT() -> u32 { cc(0x211F1C, 0xF2F2EE) }

pub fn C_MUTED() -> u32 {
    // 玻璃模式下裸文字直接叠在壁纸模糊色上，用更高对比度保证 25% 低不透明度下仍清晰可读（WCAG AA ≥4.5:1）
    if is_glass_mode() { cc(0x2E2C28, 0xEDEDE7) } else { cc(0x45433D, 0xC8C8C1) }
}

pub fn C_ACCENT() -> u32 { cc(0x5E6AD2, 0x7B83E6) }

pub fn C_ACCENT_DARK() -> u32 { cc(0x5560C9, 0x6D75DE) }

pub fn C_ACCENT_DARKER() -> u32 { cc(0x4F58B8, 0x5E66CE) }

pub fn C_DANGER() -> u32 { cc(0xD84C4C, 0xE06565) }

pub fn C_DANGER_BG() -> u32 { cc(0xFCF1F0, 0x352324) }

pub fn C_DANGER_BORDER() -> u32 { cc(0xF3D8D6, 0x553335) }

pub fn C_SECONDARY_BG() -> u32 { cc(0xF0EFE9, 0x2A2A30) }

pub fn C_SECONDARY_HOVER() -> u32 { cc(0xE8E7DF, 0x323239) }

pub fn C_SECONDARY_BORDER() -> u32 { cc(0xE6E4DC, 0x383840) }

// 行分隔线：暖中性色，比底色明显一档但不抢眼；毛玻璃底更透，再加深一点保证可辨
pub fn C_DIVIDER() -> u32 { if is_glass_mode() { cc(0xD5D1C5, 0x3E3E4A) } else { cc(0xDEDBD3, 0x32323C) } }

pub fn C_ROW_BG() -> u32 { cc(0xF7F7F4, 0x202025) }

pub fn C_ROW_HOVER() -> u32 { cc(0xF1F0FA, 0x262634) }

pub fn C_ROW_BORDER() -> u32 { cc(0xECEBE5, 0x2E2E36) }

pub fn C_GREEN() -> u32 { cc(0x2B8A67, 0x36B083) }

pub fn C_SUCCESS_BG() -> u32 { cc(0xEAF6EF, 0x1D362B) }

pub fn C_SUCCESS_BORDER() -> u32 { cc(0xCBEBD7, 0x2D5C46) }

pub fn C_TITLE() -> u32 { cc(0x22221F, 0xF4F4F1) }

pub fn C_TEXT2() -> u32 { cc(0x2A2824, 0xE6E6E0) }

pub fn C_FAINT() -> u32 { if is_glass_mode() { cc(0x3B3933, 0xDEDED8) } else { cc(0x5C5A52, 0xACACA5) } }

pub fn C_PLACEHOLDER() -> u32 { cc(0x5C5A52, 0xB2B2AC) }

pub fn C_ACCENT_SOFT() -> u32 { cc(0xEFEFFD, 0x2B2C48) }

pub fn C_INPUT_BG() -> u32 { cc(0xFFFFFF, 0x1B1B1F) }

pub fn C_INPUT_BORDER() -> u32 { cc(0xE6E5DD, 0x383842) }

pub fn C_PILL_BG() -> u32 { cc(0xF4F3EE, 0x2B2B32) }

pub fn C_HOVER_LIGHT() -> u32 { cc(0xE8E7DF, 0x303037) }

pub fn C_PRESS_LIGHT() -> u32 { cc(0xDEDCD3, 0x3A3A44) }

pub fn C_DANGER_PRESS() -> u32 { cc(0xF8E6E5, 0x462B2C) }

pub fn C_BG() -> u32 { cc(0xF7F7F4, 0x17171A) }

pub fn C_NAV_HOVER() -> u32 { cc(0xE8E7E0, 0x28282F) }

pub fn C_SWITCH_OFF() -> u32 { cc(0xD8D6CD, 0x4C4C58) }

pub fn C_WINDOW_BORDER() -> u32 { cc(0xE5E3DA, 0x32323B) }

pub fn C_AMBER() -> u32 { cc(0xB4741B, 0xFBBF24) }

pub fn C_AMBER_ACCENT() -> u32 { cc(0xD99A2B, 0xF59E0B) }

pub fn C_AMBER_BG() -> u32 { cc(0xFBF5E6, 0x352D1C) }

pub fn C_AMBER_BORDER() -> u32 { cc(0xF4E4BE, 0x5D4E2B) }

pub fn C_FOCUS_HALO() -> u32 { cc(0xE4E3FA, 0x34345E) }

pub fn C_NAV_ACTIVE_BG() -> u32 { cc(0xECEBFC, 0x2D2E4A) }

pub fn C_CODE_KEY() -> u32 { cc(0x4F58B8, 0xB0B6F7) }

pub fn C_KEYCAP_SHADOW() -> u32 { cc(0xDEDCD4, 0x121215) }

pub fn C_TIP_DARK() -> u32 { cc(0x33322E, 0x35353F) }

pub fn C_DANGER_SOLID_HOVER() -> u32 { cc(0xC04141, 0xC75656) }

