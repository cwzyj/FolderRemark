use crate::config::cfg_bin_set;
use crate::consts::GWLP_USERDATA;
use crate::win32::{GetWindowLongPtrW, GetWindowRect, HFONT, HWND, RECT};
use std::sync::{Mutex, OnceLock};

/// 钉住的备注便签窗口：置顶悬浮、不抢焦点（MA_NOACTIVATE）、可拖可缩、一键复制/编辑/打开、位置持久化。
pub struct PinWinData {
    pub folder: String,
    pub note: String,
    pub hover_btn: u8, // 0 无, 1 复制, 2 编辑, 3 打开, 4 关闭
    pub copied_until: u64,
    pub font_b: HFONT,
    pub font_ui: HFONT,
    pub font_s: HFONT,
}

pub static PIN_CLASS_ONCE: OnceLock<bool> = OnceLock::new();
pub static PIN_WINS: OnceLock<Mutex<Vec<(usize, String)>>> = OnceLock::new(); // (hwnd_addr, note_path_key)
pub static PIN_CASCADE: OnceLock<Mutex<u32>> = OnceLock::new();

pub fn pin_list() -> &'static Mutex<Vec<(usize, String)>> {
    PIN_WINS.get_or_init(|| Mutex::new(Vec::new()))
}

// ---------- 位置与路径持久化（纯编解码，存 HKCU REG_BINARY） ----------

pub fn encode_pins_bin(entries: &[(String, i32, i32, i32, i32)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + entries.len() * 32);
    out.extend_from_slice(b"FRP1");
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (p, x, y, w, h) in entries {
        let b = p.as_bytes();
        let n = b.len().min(2048);
        out.extend_from_slice(&(*x).to_le_bytes());
        out.extend_from_slice(&(*y).to_le_bytes());
        out.extend_from_slice(&(*w).to_le_bytes());
        out.extend_from_slice(&(*h).to_le_bytes());
        out.extend_from_slice(&(n as u32).to_le_bytes());
        out.extend_from_slice(&b[..n]);
    }
    out
}

pub fn decode_pins_bin(data: &[u8]) -> Vec<(String, i32, i32, i32, i32)> {
    if data.len() < 8 || &data[0..4] != b"FRP1" { return Vec::new(); }
    let n = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    if n > 500 { return Vec::new(); }
    let mut pos = 8usize;
    let mut out = Vec::new();
    for _ in 0..n {
        if pos + 20 > data.len() { break; }
        let x = i32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        let y = i32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
        let w = i32::from_le_bytes([data[pos + 8], data[pos + 9], data[pos + 10], data[pos + 11]]);
        let h = i32::from_le_bytes([data[pos + 12], data[pos + 13], data[pos + 14], data[pos + 15]]);
        let len = u32::from_le_bytes([data[pos + 16], data[pos + 17], data[pos + 18], data[pos + 19]]) as usize;
        pos += 20;
        if len > 2048 || pos + len > data.len() { break; }
        if let Ok(p) = String::from_utf8(data[pos..pos + len].to_vec()) {
            out.push((p, x, y, w, h));
        }
        pos += len;
    }
    out
}

pub fn pin_persist_positions() {
    let mut entries = Vec::new();
    if let Ok(list) = pin_list().lock() {
        for (hwnd_addr, _) in list.iter() {
            unsafe {
                let hwnd = *hwnd_addr as HWND;
                let d = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PinWinData;
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                if GetWindowRect(hwnd, &mut rc) != 0 {
                    let folder = if !d.is_null() { (*d).folder.clone() } else { String::new() };
                    if !folder.is_empty() {
                        entries.push((folder, rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top));
                    }
                }
            }
        }
    }
    let _ = cfg_bin_set("PinsBin", &encode_pins_bin(&entries));
}
