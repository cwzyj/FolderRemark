use core::ffi::c_void;
use core::ptr::{null, null_mut};
use crate::consts::HKEY_CURRENT_USER;
use crate::win32::{GetTickCount64, HKEY, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, wide};

pub fn reg_key_exists(sub: &str) -> bool {
    let wsub = wide(sub);
    let mut hk: HKEY = null_mut();
    unsafe {
        let rc = RegOpenKeyExW(HKEY_CURRENT_USER, wsub.as_ptr(), 0, 0x20019, &mut hk);
        if rc == 0 {
            RegCloseKey(hk);
            true
        } else {
            false
        }
    }
}

pub fn reg_set_str(hk: HKEY, name: Option<&str>, value: &str) -> i32 {
    let wv = wide(value);
    let (ptr, len): (*const u8, u32) = (wv.as_ptr() as *const u8, ((wv.len() - 1) * 2) as u32);
    unsafe {
        match name {
            Some(n) => {
                let wn = wide(n);
                RegSetValueExW(hk, wn.as_ptr(), 0, 1, ptr, len)
            }
            None => RegSetValueExW(hk, null(), 0, 1, ptr, len),
        }
    }
}

// DWORD 读缓存：本进程所有注册表写入走代次立即失效；外部进程写入最多 250ms 后重新读取。
// 替代原每帧数十次 `RegGetValueW`（实测单次 CardFont 取值高达 62µs）。
struct DwordSlot { sub: String, name: String, gen: u64, ms: u64, val: Option<u32> }
thread_local! { static DWORD_CACHE: std::cell::RefCell<Vec<DwordSlot>> = const { std::cell::RefCell::new(Vec::new()) }; }
static REG_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn reg_gen() -> u64 { REG_GEN.load(std::sync::atomic::Ordering::Relaxed) }
fn bump_reg_gen() { REG_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }

fn dword_slot_idx(sub: &str, name: &str) -> usize {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in sub.as_bytes().iter().chain(name.as_bytes()) { h ^= *b as u64; h = h.wrapping_mul(0x100_0000_01b3); }
    (h as usize) & 127
}

fn cache_put_dword(sub: &str, name: &str, val: Option<u32>) {
    let idx = dword_slot_idx(sub, name);
    let now = unsafe { GetTickCount64() };
    let gen = reg_gen();
    DWORD_CACHE.with(|c| {
        let mut v = c.borrow_mut();
        if v.len() != 128 { v.clear(); v.resize_with(128, || DwordSlot { sub: String::new(), name: String::new(), gen: 0, ms: 0, val: None }); }
        let e = &mut v[idx];
        e.sub.clear(); e.sub.push_str(sub); e.name.clear(); e.name.push_str(name);
        e.gen = gen; e.ms = now; e.val = val;
    });
}

/// 读 HKCU 下的 DWORD 值；不存在或读取失败返回 None（带代次同步 + 250ms 兜底的读缓存）。
pub fn reg_dword_get(sub: &str, name: &str) -> Option<u32> {
    let idx = dword_slot_idx(sub, name);
    let gen = reg_gen();
    let now = unsafe { GetTickCount64() };
    let hit = DWORD_CACHE.with(|c| {
        let v = c.borrow();
        if v.len() == 128 {
            let e = &v[idx];
            if e.gen == gen && e.name == name && e.sub == sub && now.wrapping_sub(e.ms) < 250 { return Some(e.val); }
        }
        None
    });
    if let Some(r) = hit { return r; }
    let fresh = reg_dword_get_uncached(sub, name);
    cache_put_dword(sub, name, fresh);
    fresh
}

fn reg_dword_get_uncached(sub: &str, name: &str) -> Option<u32> {
    let wsub = wide(sub);
    let wn = wide(name);
    unsafe {
        let mut ty: u32 = 0;
        let mut val: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let rc = RegGetValueW(
            HKEY_CURRENT_USER, wsub.as_ptr(), wn.as_ptr(), 0x10 /*RRF_RT_REG_DWORD*/,
            &mut ty, &mut val as *mut u32 as *mut c_void, &mut size,
        );
        if rc == 0 && size == 4 { Some(val) } else { None }
    }
}

/// 写 HKCU 下的 DWORD 值（覆盖）
pub fn reg_dword_set(sub: &str, name: &str, value: u32) -> bool {
    let wsub = wide(sub);
    let wn = wide(name);
    unsafe {
        let mut hk: HKEY = null_mut();
        let rc = RegCreateKeyExW(HKEY_CURRENT_USER, wsub.as_ptr(), 0, null(), 0, 0x0002, null(), &mut hk, null_mut());
        if rc != 0 {
            return false;
        }
        let rc = RegSetValueExW(hk, wn.as_ptr(), 0, 4 /*REG_DWORD*/, &value as *const u32 as *const u8, 4);
        RegCloseKey(hk);
        if rc == 0 { cache_put_dword(sub, name, Some(value)); } else { bump_reg_gen(); }
        rc == 0
    }
}

/// 删除指定键下的任意类型值（REG_SZ / REG_DWORD / REG_BINARY 通用）
pub fn reg_value_delete(sub: &str, name: &str) -> bool {
    let wsub = wide(sub);
    let wn = wide(name);
    unsafe {
        let mut hk: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, wsub.as_ptr(), 0, 0x0002, &mut hk) != 0 {
            return false;
        }
        let rc = RegDeleteValueW(hk, wn.as_ptr());
        RegCloseKey(hk);
        if rc == 0 { cache_put_dword(sub, name, None); } else { bump_reg_gen(); }
        rc == 0
    }
}

pub fn reg_dword_delete(sub: &str, name: &str) -> bool {
    reg_value_delete(sub, name)
}

/// 读 HKCU 下 REG_SZ 值
pub fn reg_sz_get(sub: &str, name: &str) -> Option<String> {
    let wsub = wide(sub);
    let wn = wide(name);
    unsafe {
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let flags = 0x2 | 0x4; // RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ
        let rc = RegGetValueW(HKEY_CURRENT_USER, wsub.as_ptr(), wn.as_ptr(), flags, &mut ty, null_mut(), &mut size);
        if rc != 0 || size == 0 {
            return None;
        }
        let mut buf: Vec<u16> = vec![0; size as usize / 2 + 2];
        let mut size2 = (buf.len() * 2) as u32;
        let rc = RegGetValueW(HKEY_CURRENT_USER, wsub.as_ptr(), wn.as_ptr(), flags, &mut ty, buf.as_mut_ptr() as *mut c_void, &mut size2);
        if rc != 0 {
            return None;
        }
        let len = (size2 as usize / 2).saturating_sub(1);
        let s = String::from_utf16_lossy(&buf[..len.min(buf.len())]);
        if s.trim().is_empty() { None } else { Some(s) }
    }
}

/// 写 HKCU 下 REG_SZ 值（新建/覆盖）
pub fn reg_sz_set(sub: &str, name: &str, value: &str) -> bool {
    let wsub = wide(sub);
    unsafe {
        let mut hk: HKEY = null_mut();
        let rc = RegCreateKeyExW(HKEY_CURRENT_USER, wsub.as_ptr(), 0, null(), 0, 0x0002, null(), &mut hk, null_mut());
        if rc != 0 {
            return false;
        }
        let rc = reg_set_str(hk, Some(name), value);
        RegCloseKey(hk);
        if rc == 0 { bump_reg_gen(); }
        rc == 0
    }
}

pub fn reg_str_any(sub: &str, name: &str) -> Option<String> {
    let wsub = wide(sub);
    let wn = wide(name);
    unsafe {
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let mut rc = RegGetValueW(HKEY_CURRENT_USER, wsub.as_ptr(), wn.as_ptr(), 0x2 | 0x4, &mut ty, null_mut(), &mut size);
        if rc != 0 || size == 0 {
            return None;
        }
        let mut buf: Vec<u16> = vec![0; size as usize / 2 + 2];
        let mut sz2 = (buf.len() * 2) as u32;
        rc = RegGetValueW(HKEY_CURRENT_USER, wsub.as_ptr(), wn.as_ptr(), 0x2 | 0x4, &mut ty, buf.as_mut_ptr() as *mut c_void, &mut sz2);
        if rc != 0 {
            return None;
        }
        let n = (sz2 as usize / 2).min(buf.len());
        Some(String::from_utf16_lossy(&buf[..n]).trim_end_matches('\0').to_string())
    }
}


/// 读 HKCU 下的 REG_BINARY 值
pub fn reg_bin_get(sub: &str, name: &str) -> Option<Vec<u8>> {
    let wsub = wide(sub);
    let wn = wide(name);
    unsafe {
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let rc = RegGetValueW(HKEY_CURRENT_USER, wsub.as_ptr(), wn.as_ptr(), 0x8 /*RRF_RT_REG_BINARY*/, &mut ty, null_mut(), &mut size);
        if rc != 0 || size == 0 || size > 32 * 1024 * 1024 {
            return None;
        }
        let mut buf: Vec<u8> = vec![0u8; size as usize];
        let mut size2 = size;
        let rc2 = RegGetValueW(HKEY_CURRENT_USER, wsub.as_ptr(), wn.as_ptr(), 0x8, &mut ty, buf.as_mut_ptr() as *mut c_void, &mut size2);
        if rc2 != 0 {
            return None;
        }
        buf.truncate(size2 as usize);
        Some(buf)
    }
}

/// 写 HKCU 下的 REG_BINARY 值（紧凑二进制存储撤销日志、快照、钉住列表，不产生任何额外文件）
pub fn reg_bin_set(sub: &str, name: &str, data: &[u8]) -> bool {
    let wsub = wide(sub);
    let wn = wide(name);
    unsafe {
        let mut hk: HKEY = null_mut();
        if RegCreateKeyExW(HKEY_CURRENT_USER, wsub.as_ptr(), 0, null(), 0, 0x0002, null(), &mut hk, null_mut()) != 0 {
            return false;
        }
        let rc = RegSetValueExW(hk, wn.as_ptr(), 0, 3 /*REG_BINARY*/, if data.is_empty() { null() } else { data.as_ptr() }, data.len() as u32);
        RegCloseKey(hk);
        rc == 0
    }
}