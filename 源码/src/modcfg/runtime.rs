use crate::config::{cfg_dword_get, cfg_dword_set};
use crate::modcfg::CardAppearance;
use crate::noteindex::epoch_secs_now;
use crate::theme::is_dark_mode;
use crate::win32::secs_until_local_midnight;

// ---------- 07 无备注轻提示 / 10 免打扰暂停 ----------
pub fn ghost_hint_on() -> bool {
    cfg_dword_get("GhostHintOn").map(|v| v != 0).unwrap_or(false)
}

pub fn set_ghost_hint(on: bool) {
    cfg_dword_set("GhostHintOn", if on { 1 } else { 0 });
}

pub static PAUSE_UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

pub fn hover_pause_reload() -> u64 {
    let v = cfg_dword_get("PauseHoverUntil").unwrap_or(0) as u64;
    PAUSE_UNTIL.store(v, std::sync::atomic::Ordering::Relaxed);
    v
}

pub fn hover_pause_until() -> u64 {
    let cur = PAUSE_UNTIL.load(std::sync::atomic::Ordering::Relaxed);
    if cur == u64::MAX { hover_pause_reload() } else { cur }
}

pub fn hover_is_paused() -> bool {
    hover_pause_until() > epoch_secs_now()
}

pub fn pause_hover_secs(secs: u64) -> u64 {
    let until = epoch_secs_now().saturating_add(secs.max(1));
    cfg_dword_set("PauseHoverUntil", until.min(u32::MAX as u64) as u32);
    PAUSE_UNTIL.store(until, std::sync::atomic::Ordering::Relaxed);
    until
}

pub fn pause_hover_minutes(minutes: u64) -> u64 { pause_hover_secs(minutes.saturating_mul(60)) }

pub fn pause_hover_today() -> u64 { pause_hover_secs(secs_until_local_midnight()) }

pub fn resume_hover() {
    cfg_dword_set("PauseHoverUntil", 0);
    PAUSE_UNTIL.store(0, std::sync::atomic::Ordering::Relaxed);
}

pub fn pause_remaining_text() -> String {
    let now = epoch_secs_now();
    let until = hover_pause_until();
    if until <= now { return String::new(); }
    let secs = until - now;
    if secs >= 3600 { format!("{} 小时 {} 分", secs / 3600, (secs % 3600) / 60) }
    else if secs >= 60 { format!("{} 分钟", secs.div_ceil(60)) }
    else { format!("{} 秒", secs) }
}

pub fn card_theme_is_dark(c: &CardAppearance) -> bool {
    match c.theme {
        1 => false,
        2 => true,
        _ => is_dark_mode(),
    }
}

/// 配色：用于钉住窗口等独立卡片配色板（不随全局深色调色板强绑）
pub struct NoteCardColors {
    pub bg: u32, pub border: u32, pub text: u32, pub title: u32, pub muted: u32,
    pub accent: u32, pub accent_bg: u32, pub hover: u32, pub green_bg: u32, pub green_fg: u32,
}

pub fn note_card_colors_for(dark: bool) -> NoteCardColors {
    if dark {
        NoteCardColors {
            bg: 0x222227, border: 0x36363E, text: 0xE4E4DF, title: 0xF4F4F1, muted: 0xA0A09A,
            accent: 0x8E96EE, accent_bg: 0x2E2F4C, hover: 0x292932, green_bg: 0x193829, green_fg: 0x6EE7A8,
        }
    } else {
        NoteCardColors {
            bg: 0xFFFFFF, border: 0xECEBE5, text: 0x45443E, title: 0x22221F, muted: 0x77756C,
            accent: 0x5E6AD2, accent_bg: 0xEFEFFD, hover: 0xF1F0FA, green_bg: 0xEAF6EF, green_fg: 0x24795B,
        }
    }
}
