use core::ffi::c_void;
use core::ptr::{null, null_mut};
use crate::config::{cfg_dword_del, cfg_dword_get, cfg_dword_set, note_card_on};
use crate::consts::{EXPLORER_ADV_SUBKEY, HKEY_CURRENT_USER, REG_VALUE_INFOTIP_BEFORE_HINT, REG_VALUE_SHOW_INFOTIP, RUN_SUBKEY, WM_SETTINGCHANGE};
use crate::registry::{reg_dword_get, reg_dword_set};
use crate::util::normalize_entry;
use crate::win32::{HKEY, HWND, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, SendMessageTimeoutW, wide};

pub fn get_user_path() -> (String, u32) {
    let sub = wide("Environment");
    let name = wide("Path");
    unsafe {
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let flags = 0x2 | 0x4; // RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ
        let rc = RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), flags, &mut ty, null_mut(), &mut size);
        if rc != 0 || size == 0 {
            return (String::new(), 2);
        }
        let mut buf: Vec<u16> = vec![0; size as usize / 2 + 2];
        let mut size2 = (buf.len() * 2) as u32;
        let rc = RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), flags, &mut ty, buf.as_mut_ptr() as *mut c_void, &mut size2);
        if rc != 0 {
            return (String::new(), 2);
        }
        let len = (size2 as usize / 2).saturating_sub(1);
        let s = String::from_utf16_lossy(&buf[..len.min(buf.len())]);
        (s, if ty == 1 { 1 } else { 2 })
    }
}

pub fn set_user_path(value: &str, ty: u32) -> Result<(), String> {
    let sub = wide("Environment");
    unsafe {
        let mut hk: HKEY = null_mut();
        let rc = RegCreateKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, null(), 0, 0x0002 | 0x0004, null(), &mut hk, null_mut());
        if rc != 0 {
            return Err(format!("无法写入用户环境变量（错误 {}）", rc));
        }
        let wv = wide(value);
        let name = wide("Path");
        let data = wv.as_ptr() as *const u8;
        let len = ((wv.len() - 1) * 2) as u32;
        let rc = RegSetValueExW(hk, name.as_ptr(), 0, ty, data, len);
        RegCloseKey(hk);
        if rc != 0 {
            return Err(format!("写入 PATH 失败（错误 {}）", rc));
        }
        let env = wide("Environment");
        SendMessageTimeoutW(0xFFFFusize as HWND, WM_SETTINGCHANGE, 0, env.as_ptr() as isize, 0x0002, 1000, null_mut());
    }
    Ok(())
}

pub fn path_has_dir(path_value: &str, dir: &str) -> bool {
    let target = normalize_entry(dir);
    path_value.split(';').any(|e| !e.trim().is_empty() && normalize_entry(e) == target)
}

pub fn path_add_dir(dir: &str) -> Result<(), String> {
    let (cur, ty) = get_user_path();
    if path_has_dir(&cur, dir) {
        return Ok(());
    }
    let newv = if cur.trim().is_empty() { dir.to_string() } else if cur.trim_end().ends_with(';') { format!("{}{}", cur.trim_end(), dir) } else { format!("{};{}", cur.trim_end(), dir) };
    set_user_path(&newv, ty)
}

pub fn path_remove_dir(dir: &str) -> Result<(), String> {
    let (cur, ty) = get_user_path();
    let target = normalize_entry(dir);
    let kept: Vec<&str> = cur.split(';').filter(|e| !e.trim().is_empty() && normalize_entry(e) != target).collect();
    let newv = kept.join(";");
    set_user_path(&newv, ty)
}


pub fn reg_run_get(name: &str) -> Option<String> {
    let sub = wide(RUN_SUBKEY);
    let nm = wide(name);
    unsafe {
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let flags = 0x2 | 0x4; // RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ
        let rc = RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), nm.as_ptr(), flags, &mut ty, null_mut(), &mut size);
        if rc != 0 || size == 0 {
            return None;
        }
        let mut buf: Vec<u16> = vec![0; size as usize / 2 + 2];
        let mut size2 = (buf.len() * 2) as u32;
        let rc = RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), nm.as_ptr(), flags, &mut ty, buf.as_mut_ptr() as *mut c_void, &mut size2);
        if rc != 0 {
            return None;
        }
        let len = (size2 as usize / 2).saturating_sub(1);
        let s = String::from_utf16_lossy(&buf[..len.min(buf.len())]);
        if s.trim().is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

pub fn reg_run_set(name: &str, value: &str) -> bool {
    let sub = wide(RUN_SUBKEY);
    let nm = wide(name);
    let wv = wide(value);
    unsafe {
        let mut hk: HKEY = null_mut();
        let rc = RegCreateKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, null(), 0, 0x0002, null(), &mut hk, null_mut());
        if rc != 0 {
            return false;
        }
        let rc = RegSetValueExW(hk, nm.as_ptr(), 0, 1, wv.as_ptr() as *const u8, ((wv.len() - 1) * 2) as u32);
        RegCloseKey(hk);
        rc == 0
    }
}

pub fn reg_run_delete(name: &str) -> bool {
    let sub = wide(RUN_SUBKEY);
    let nm = wide(name);
    unsafe {
        let mut hk: HKEY = null_mut();
        let rc = RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, 0x0002, &mut hk);
        if rc != 0 {
            return false;
        }
        let rc2 = RegDeleteValueW(hk, nm.as_ptr());
        RegCloseKey(hk);
        rc2 == 0 || rc2 == 2 // 2 = ERROR_FILE_NOT_FOUND，本来就没有也算成功
    }
}


/// 资源管理器悬停提示当前是否开启（ShowInfoTip 缺失按系统默认视为开）
pub fn explorer_infotip_enabled() -> bool {
    reg_dword_get(EXPLORER_ADV_SUBKEY, REG_VALUE_SHOW_INFOTIP) != Some(0)
}

/// 校正系统原生悬停提示 ShowInfoTip：内置悬停卡片开启时记住并强制关闭原生提示，关闭时恢复
pub fn sync_explorer_infotip() -> bool {
    if note_card_on() {
        if cfg_dword_get(REG_VALUE_INFOTIP_BEFORE_HINT).is_none() {
            let prev: u32 = if explorer_infotip_enabled() { 1 } else { 0 };
            let _ = cfg_dword_set(REG_VALUE_INFOTIP_BEFORE_HINT, prev);
        }
        if explorer_infotip_enabled() {
            return reg_dword_set(EXPLORER_ADV_SUBKEY, REG_VALUE_SHOW_INFOTIP, 0);
        }
        return false;
    }
    if let Some(prev) = cfg_dword_get(REG_VALUE_INFOTIP_BEFORE_HINT) {
        let _ = cfg_dword_del(REG_VALUE_INFOTIP_BEFORE_HINT);
        let want = prev != 0;
        if want != explorer_infotip_enabled() {
            return reg_dword_set(EXPLORER_ADV_SUBKEY, REG_VALUE_SHOW_INFOTIP, if want { 1 } else { 0 });
        }
    }
    false
}

