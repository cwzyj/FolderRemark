use core::ffi::c_void;
use core::ptr::{null, null_mut};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use crate::hover_cone;
use crate::uiscale;
use crate::config::hover_delay_ms;
use crate::consts::{CLSID_CUIAUTOMATION, CLSID_SHELL_APP, DT_CALCRECT, DT_CENTER, DT_EDITCONTROL, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DWMWA_WINDOW_CORNER_PREFERENCE, GWLP_USERDATA, GWLP_WNDPROC, IDC_HAND, IID_IDISPATCH, IID_IUIAUTOMATION, SM_CXSCREEN, TRANSPARENT, WS_POPUP};
use crate::hover_cone::{ConeDecision, ConeLayer, ConeState};
use crate::ini::{dir_is_valid, get_folder_note, ini_path};
use crate::modcfg::{blend_rgb, card_border_effective, card_cfg_cached, card_highlight_effective, card_layer_alpha, card_theme_is_dark, ghost_hint_on, hover_is_paused, mod_is_hidden, note_card_colors_for};
use crate::noteindex::{extract_tags, folder_stats_cached, format_bytes_compact, mono_ms, next_undo_batch, note_apply, SRC_MANUAL, stale_info_for, tag_color_for};
use crate::quickpick::open_folder_in_explorer;
use crate::registry::reg_str_any;
use crate::shortcuts::key_down;
use crate::theme::{make_font, round_box, text_in, with_gp};
use crate::util::expand_env_wide;
use crate::win32::{AppendMenuW, BeginPaint, BitBlt, CallWindowProcW, CoCreateInstance, CoInitializeEx, com_fn, com_release, copy_text_clipboard, CreateCompatibleBitmap, CreateCompatibleDC, CreatePopupMenu, CreateSolidBrush, CreateWindowExW, DefWindowProcW, DeleteDC, DeleteObject, DestroyMenu, DestroyWindow, disp_invoke, DispatchMessageW, DrawTextW, DwmSetWindowAttribute, edit_select_all, EndPaint, GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetDC, GetDpiForWindow, GetFileAttributesExW, GetForegroundWindow, GetModuleHandleW, GetParent, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, HBRUSH, HDC, HFONT, HGDIOBJ, HWND, ime_composing, InvalidateRect, IsIconic, KillTimer, LoadCursorW, MessageBoxW, MSG, PAINTSTRUCT, PeekMessageW, POINT, PostMessageW, RECT, RegisterClassExW, ReleaseDC, SelectObject, SendMessageW, SetBkColor, SetBkMode, SetCursor, SetFocus, SetForegroundWindow, SetLayeredWindowAttributes, SetTextColor, SetThreadDpiAwarenessContext, SetTimer, SetWindowLongPtrW, SetWindowPos, show_edit_context_menu, ShowWindow, SysFreeString, TrackPopupMenu, TranslateMessage, UpdateWindow, utf16le_lossy, variant_bstr_value, variant_i4, variant_int, VariantClear, wide, WindowFromPoint, WNDCLASSEXW};

pub static HOVER_NOTE_ON: AtomicBool = AtomicBool::new(false);

pub fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn url_to_path(url: &str) -> Option<String> {
    let low = url.to_ascii_lowercase();
    if !low.starts_with("file:") {
        return None;
    }
    let mut rest = &url[5..];
    let unc = rest.starts_with("//") && !rest.starts_with("///");
    if rest.starts_with("///") {
        rest = &rest[2..];
    } else if rest.starts_with("//") {
        rest = &rest[1..];
    }
    let dec = pct_decode(rest);
    let mut path = if unc {
        format!("\\\\{}", dec.trim_start_matches('/').replace('/', "\\"))
    } else {
        let d = if dec.starts_with('/') && dec.len() >= 3 && dec.as_bytes()[2] == b':' { &dec[1..] } else { dec.as_str() };
        d.replace('/', "\\")
    };
    while path.len() > 3 && path.ends_with('\\') {
        path.pop();
    }
    if path.ends_with(':') {
        path.push('\\');
    }
    Some(path)
}

pub fn strip_pin_label(label: &str) -> String {
    let t = label.trim();
    if t.ends_with(')') {
        if let Some(pos) = t.rfind('(') {
            let inside = t[pos + 1..t.len() - 1].trim().to_lowercase();
            if inside.starts_with("已固定") || inside.starts_with("pinned") {
                return t[..pos].trim().to_string();
            }
        }
    }
    t.to_string()
}

pub fn drive_root_of(label: &str) -> Option<String> {
    let b = label.as_bytes();
    for i in 0..b.len() {
        if b[i] == b'(' && i + 3 < b.len() && b[i + 1].is_ascii_alphabetic() && b[i + 2] == b':' && b[i + 3] == b')' {
            return Some(format!("{}:\\", (b[i + 1] as char).to_ascii_uppercase()));
        }
    }
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return Some(format!("{}:\\", (b[0] as char).to_ascii_uppercase()));
    }
    None
}

pub struct HoverCache {
    pub known: HashMap<String, String>,
    pub known_t: Option<Instant>,
    pub quick: HashMap<String, String>,
    pub quick_t: Option<Instant>,
    pub win_cache: HashMap<usize, (Instant, Option<String>)>,
    pub note_cache: HashMap<String, (u64, Instant, String)>,
    pub shell: *mut c_void,
}

pub fn refresh_known(cache: &mut HoverCache) {
    if let Some(t) = cache.known_t {
        if t.elapsed() < Duration::from_secs(30) {
            return;
        }
    }
    let mut mp: HashMap<String, String> = HashMap::new();
    let sub = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    let pairs: [(&str, &[&str]); 5] = [
        ("Desktop", &["Desktop", "桌面"]),
        ("Personal", &["Documents", "文档"]),
        ("My Pictures", &["Pictures", "图片"]),
        ("My Music", &["Music", "音乐"]),
        ("My Video", &["Videos", "视频"]),
    ];
    for (val, names) in pairs {
        if let Some(p) = reg_str_any(sub, val) {
            let p = expand_env_wide(&p);
            if std::path::Path::new(&p).is_dir() {
                for n in names {
                    mp.insert(n.to_lowercase(), p.clone());
                }
            }
        }
    }
    if let Some(p) = reg_str_any(sub, "{374DE290-123F-4565-9164-39C4925E467B}") {
        let p = expand_env_wide(&p);
        if std::path::Path::new(&p).is_dir() {
            mp.insert("downloads".to_string(), p.clone());
            mp.insert("下载".to_string(), p);
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        let fallback: [(&[&str], &str); 6] = [
            (&["Desktop", "桌面"], "Desktop"),
            (&["Downloads", "下载"], "Downloads"),
            (&["Documents", "文档"], "Documents"),
            (&["Pictures", "图片"], "Pictures"),
            (&["Music", "音乐"], "Music"),
            (&["Videos", "视频"], "Videos"),
        ];
        for (names, rel) in fallback {
            let p = std::path::Path::new(&home).join(rel);
            if p.is_dir() {
                let s = p.to_string_lossy().into_owned();
                for n in names {
                    mp.entry(n.to_lowercase()).or_insert_with(|| s.clone());
                }
            }
        }
    }
    cache.known = mp;
    cache.known_t = Some(Instant::now());
}

pub fn refresh_quick(cache: &mut HoverCache) {
    if let Some(t) = cache.quick_t {
        if t.elapsed() < Duration::from_secs(10) {
            return;
        }
    }
    let mut mp: HashMap<String, String> = HashMap::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let f = std::path::Path::new(&appdata).join(r"Microsoft\Windows\Recent\AutomaticDestinations\f01b4d95cf55d32a.automaticDestinations-ms");
        if let Ok(data) = std::fs::read(&f) {
            let s = utf16le_lossy(&data);
            let chars: Vec<char> = s.chars().collect();
            let mut i = 0usize;
            while i + 3 < chars.len() {
                let c0 = chars[i];
                if c0.is_ascii_alphabetic() && chars[i + 1] == ':' && chars[i + 2] == '\\' {
                    let mut j = i + 3;
                    let mut p = String::new();
                    p.push(c0);
                    p.push(':');
                    p.push('\\');
                    while j < chars.len() && p.chars().count() < 221 {
                        let c = chars[j];
                        if c == '\0' || c == '\r' || c == '\n' || c == '"' || c == '<' || c == '>' || c == '|' || c == '*' || c == '?' {
                            break;
                        }
                        p.push(c);
                        j += 1;
                    }
                    let trimmed = p.trim_end_matches('\\').to_string();
                    i = j.max(i + 1);
                    if trimmed.chars().count() < 4 {
                        continue;
                    }
                    let path = std::path::Path::new(&trimmed);
                    if !path.is_dir() {
                        continue;
                    }
                    if let Some(base) = path.file_name().and_then(|x| x.to_str()) {
                        let k = base.to_lowercase();
                        if !k.is_empty() {
                            mp.entry(k).or_insert_with(|| trimmed.clone());
                        }
                    }
                } else {
                    i += 1;
                }
            }
        }
    }
    cache.quick = mp;
    cache.quick_t = Some(Instant::now());
}
