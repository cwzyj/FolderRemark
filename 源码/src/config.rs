//! 应用设置统一读写入口：所有 `HKCU\Software\FolderRemark` 下的键只通过本模块访问。
//! 模块外禁止直接拼接 `SETTINGS_SUBKEY` 调用 `reg_*`；非设置类注册表键（资源管理器、插件、右键菜单）仍由各自模块管理。
use crate::consts::{HOVER_DELAY_DEFAULT, HOVER_DELAY_MAX, HOVER_DELAY_MIN, REG_VALUE_CLOSE_AFTER_SAVE, REG_VALUE_HOVER_DELAY, REG_VALUE_NOTE_CARD, SETTINGS_SUBKEY};
use crate::registry::{reg_bin_get, reg_bin_set, reg_dword_delete, reg_dword_get, reg_dword_set, reg_sz_get, reg_sz_set, reg_value_delete};

pub fn cfg_dword_get(name: &str) -> Option<u32> {
    reg_dword_get(SETTINGS_SUBKEY, name)
}

pub fn cfg_dword_set(name: &str, value: u32) -> bool {
    reg_dword_set(SETTINGS_SUBKEY, name, value)
}

pub fn cfg_dword_del(name: &str) -> bool {
    reg_dword_delete(SETTINGS_SUBKEY, name)
}

pub fn cfg_sz_get(name: &str) -> Option<String> {
    reg_sz_get(SETTINGS_SUBKEY, name)
}

pub fn cfg_sz_set(name: &str, value: &str) -> bool {
    reg_sz_set(SETTINGS_SUBKEY, name, value)
}

pub fn cfg_sz_del(name: &str) -> bool {
    reg_value_delete(SETTINGS_SUBKEY, name)
}

pub fn cfg_bin_get(name: &str) -> Option<Vec<u8>> {
    reg_bin_get(SETTINGS_SUBKEY, name)
}

pub fn cfg_bin_set(name: &str, data: &[u8]) -> bool {
    reg_bin_set(SETTINGS_SUBKEY, name, data)
}

/// 布尔设置：缺省取 `default`，非 0 即开。
pub fn cfg_bool(name: &str, default: bool) -> bool {
    cfg_dword_get(name).map(|v| v != 0).unwrap_or(default)
}

/// 内置「资源管理器悬停备注卡片」开关（自身设置缺省为开）
pub fn note_card_on() -> bool {
    cfg_bool(REG_VALUE_NOTE_CARD, true)
}

/// 保存/删除备注后是否关闭窗口（自身设置缺省为开，保持原有行为）
pub fn close_after_save_on() -> bool {
    cfg_bool(REG_VALUE_CLOSE_AFTER_SAVE, true)
}

pub fn hover_delay_ms() -> u32 {
    match cfg_dword_get(REG_VALUE_HOVER_DELAY) {
        Some(v) if (HOVER_DELAY_MIN..=HOVER_DELAY_MAX).contains(&v) => v,
        _ => HOVER_DELAY_DEFAULT,
    }
}
