use crate::config::{cfg_sz_get, cfg_sz_set};
use crate::consts::{SC_VALUE_ACTIVE, SC_VALUE_CANCEL, SC_VALUE_DELETE, SC_VALUE_QUICK, SC_VALUE_SAVE};
use crate::state::State;
use crate::win32::GetKeyState;

#[derive(Clone, Copy, PartialEq)]
pub enum ScSlot { Save, Cancel, Delete, Quick, ActiveNote }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ScKey { pub ctrl: bool, pub alt: bool, pub shift: bool, pub vk: u32 }

pub fn key_down(vk: i32) -> bool {
    (unsafe { GetKeyState(vk) } as u16) & 0x8000 != 0
}

pub fn mods_down() -> (bool, bool, bool) {
    (key_down(17), key_down(18), key_down(16))
}

pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(vk, 16..=18 | 91 | 92 | 160..=165)
}

pub fn vk_to_name(vk: u32) -> Option<String> {
    let special = match vk {
        8 => Some("Backspace"), 9 => Some("Tab"), 13 => Some("Enter"), 27 => Some("Esc"),
        32 => Some("Space"), 46 => Some("Delete"), 33 => Some("PgUp"), 34 => Some("PgDn"),
        35 => Some("End"), 36 => Some("Home"), 37 => Some("Left"), 38 => Some("Up"),
        39 => Some("Right"), 40 => Some("Down"), 45 => Some("Insert"),
        112..=123 => Some(match vk {
            112 => "F1", 113 => "F2", 114 => "F3", 115 => "F4", 116 => "F5", 117 => "F6",
            118 => "F7", 119 => "F8", 120 => "F9", 121 => "F10", 122 => "F11", _ => "F12",
        }),
        _ => None,
    };
    if let Some(n) = special {
        return Some(n.to_string());
    }
    if (48..=57).contains(&vk) {
        return Some(((b'0' + (vk - 48) as u8) as char).to_string());
    }
    if (65..=90).contains(&vk) {
        return Some(((b'A' + (vk - 65) as u8) as char).to_string());
    }
    None
}

pub fn name_to_vk(name: &str) -> Option<u32> {
    let n = name.trim().to_ascii_uppercase();
    let special = match n.as_str() {
        "BACKSPACE" => Some(8), "TAB" => Some(9), "ENTER" | "RETURN" => Some(13), "ESC" | "ESCAPE" => Some(27),
        "SPACE" => Some(32), "DELETE" | "DEL" => Some(46), "PGUP" => Some(33), "PGDN" => Some(34),
        "END" => Some(35), "HOME" => Some(36), "LEFT" => Some(37), "UP" => Some(38),
        "RIGHT" => Some(39), "DOWN" => Some(40), "INSERT" | "INS" => Some(45),
        _ => None,
    };
    if let Some(v) = special {
        return Some(v);
    }
    if n.len() >= 2 && n.starts_with('F') {
        if let Ok(num) = n[1..].parse::<u32>() {
            if (1..=12).contains(&num) {
                return Some(111 + num);
            }
        }
    }
    if n.len() == 1 {
        let c = n.as_bytes()[0];
        if c.is_ascii_digit() {
            return Some(c as u32);
        }
        if c.is_ascii_uppercase() {
            return Some(c as u32);
        }
    }
    None
}

impl ScKey {
    pub fn parse(raw: &str) -> Option<ScKey> {
        let mut k = ScKey { ctrl: false, alt: false, shift: false, vk: 0 };
        let parts: Vec<&str> = raw.split('+').map(|x| x.trim()).filter(|x| !x.is_empty()).collect();
        if parts.is_empty() {
            return None;
        }
        for part in &parts[..parts.len() - 1] {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => k.ctrl = true,
                "alt" => k.alt = true,
                "shift" => k.shift = true,
                _ => return None,
            }
        }
        k.vk = name_to_vk(parts[parts.len() - 1])?;
        if is_modifier_vk(k.vk) {
            return None;
        }
        Some(k)
    }

    pub fn format(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl { parts.push("Ctrl".to_string()); }
        if self.alt { parts.push("Alt".to_string()); }
        if self.shift { parts.push("Shift".to_string()); }
        parts.push(vk_to_name(self.vk).unwrap_or_else(|| "?".to_string()));
        parts.join("+")
    }

    pub fn label(&self) -> String {
        self.format().replace('+', " + ")
    }

    pub fn matches(&self, vk: u32) -> bool {
        let (c, a, s) = mods_down();
        self.vk == vk && self.ctrl == c && self.alt == a && self.shift == s
    }
}

pub fn sc_save_default() -> ScKey { ScKey { ctrl: true, alt: false, shift: false, vk: 13 } }

pub fn sc_cancel_default() -> ScKey { ScKey { ctrl: false, alt: false, shift: false, vk: 27 } }

pub fn sc_delete_default() -> ScKey { ScKey { ctrl: true, alt: false, shift: false, vk: 46 } }

pub fn sc_quick_default() -> ScKey { ScKey { ctrl: false, alt: true, shift: false, vk: 0x51 } }

/// 默认 Ctrl+Alt+M：给资源管理器当前悬停/选中的文件夹写备注（避开 Arke 插件的 Ctrl+Alt+N）
pub fn sc_active_note_default() -> ScKey { ScKey { ctrl: true, alt: true, shift: false, vk: 0x4D } }

pub fn slot_value_name(slot: ScSlot) -> &'static str {
    match slot {
        ScSlot::Save => SC_VALUE_SAVE,
        ScSlot::Cancel => SC_VALUE_CANCEL,
        ScSlot::Delete => SC_VALUE_DELETE,
        ScSlot::Quick => SC_VALUE_QUICK,
        ScSlot::ActiveNote => SC_VALUE_ACTIVE,
    }
}

pub fn slot_title(slot: ScSlot) -> &'static str {
    match slot {
        ScSlot::Save => "保存备注",
        ScSlot::Cancel => "取消 / 关闭备注",
        ScSlot::Delete => "删除备注",
        ScSlot::Quick => "快捷搜索浮窗",
        ScSlot::ActiveNote => "写当前文件夹备注",
    }
}

pub fn load_shortcut(slot: ScSlot) -> ScKey {
    let def = match slot {
        ScSlot::Save => sc_save_default(),
        ScSlot::Cancel => sc_cancel_default(),
        ScSlot::Delete => sc_delete_default(),
        ScSlot::Quick => sc_quick_default(),
        ScSlot::ActiveNote => sc_active_note_default(),
    };
    cfg_sz_get(slot_value_name(slot)).and_then(|s| ScKey::parse(&s)).unwrap_or(def)
}

pub fn save_shortcut(slot: ScSlot, key: &ScKey) -> bool {
    cfg_sz_set(slot_value_name(slot), &key.format())
}

/// 合法的快捷键：Esc / F1–F12 可单按；其余键必须搭配 Ctrl 或 Alt（避免抢占普通文字输入）
pub fn shortcut_valid(k: &ScKey) -> bool {
    if is_modifier_vk(k.vk) || vk_to_name(k.vk).is_none() {
        return false;
    }
    if k.vk == 27 || (112..=123).contains(&k.vk) {
        return true;
    }
    k.ctrl || k.alt
}

pub fn state_shortcut(st: &State, slot: ScSlot) -> ScKey {
    match slot {
        ScSlot::Save => st.sc_save,
        ScSlot::Cancel => st.sc_cancel,
        ScSlot::Delete => st.sc_delete,
        ScSlot::Quick => st.sc_quick,
        ScSlot::ActiveNote => st.sc_active,
    }
}

pub fn shortcut_conflict(st: &State, slot: ScSlot, key: &ScKey) -> Option<&'static str> {
    for other in [ScSlot::Save, ScSlot::Cancel, ScSlot::Delete, ScSlot::Quick, ScSlot::ActiveNote] {
        if other != slot && state_shortcut(st, other) == *key {
            return Some(slot_title(other));
        }
    }
    None
}

pub fn shortcut_matches(st: &State, slot: ScSlot, vk: u32) -> bool {
    state_shortcut(st, slot).matches(vk)
}


pub fn shortcut_parts(k: &ScKey) -> Vec<String> {
    let mut v = Vec::new();
    if k.ctrl { v.push("Ctrl".to_string()); }
    if k.alt { v.push("Alt".to_string()); }
    if k.shift { v.push("Shift".to_string()); }
    if k.vk != 0 {
        v.push(vk_to_name(k.vk).unwrap_or_else(|| "?".to_string()));
    }
    v
}
