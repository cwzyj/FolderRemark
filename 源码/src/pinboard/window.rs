use core::ptr::{null, null_mut};
use crate::uiscale;
use crate::config::cfg_bin_get;
use crate::consts::{GWLP_USERDATA, IDC_ARROW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, TIMER_ANIM, WS_CLIPCHILDREN, WS_POPUP, WS_THICKFRAME};
use crate::ini::{dir_is_valid, get_folder_note};
use crate::modcfg::card_cfg_cached;
use crate::noteindex::{note_norm_path, note_path_key};
use crate::pinboard::{decode_pins_bin, PIN_CASCADE, PIN_CLASS_ONCE, pin_list, pin_persist_positions, pin_wnd_proc, PinWinData};
use crate::theme::make_font;
use crate::util::folder_title_name;
use crate::win32::{app_icon, BringWindowToTop, CreateWindowExW, GetCursorPos, GetModuleHandleW, GetSystemMetrics, HWND, InvalidateRect, LoadCursorW, POINT, RegisterClassExW, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, wide, WNDCLASSEXW};
use std::sync::Mutex;

pub fn pinboard_create_window(folder: &str, x: i32, y: i32, w: i32, h: i32) -> HWND {
    unsafe {
        let cfg = card_cfg_cached();
        let _ = cfg;
        let scale = uiscale::initial_scale();
        let note = get_folder_note(folder);
        let title_s = format!("钉住备注 — {}", folder_title_name(folder));
        let wtitle = wide(&title_s);
        let cls = wide("FolderRemarkPinWnd");
        let lw = if w > 0 { w } else { (340.0 * scale).round() as i32 };
        let lh = if h > 0 { h } else { (218.0 * scale).round() as i32 };
        let d = Box::new(PinWinData {
            folder: note_norm_path(folder),
            note,
            hover_btn: 0,
            copied_until: 0,
            font_b: make_font((13.5 * scale).round() as i32, 700, "Microsoft YaHei UI"),
            font_ui: make_font((13.0 * scale).round() as i32, 400, "Microsoft YaHei UI"),
            font_s: make_font((12.0 * scale).round() as i32, 400, "Microsoft YaHei UI"),
        });
        let dptr = Box::into_raw(d);
        let exstyle = 0x0008 | 0x0080; // TOPMOST | TOOLWINDOW
        let hwnd = CreateWindowExW(exstyle, cls.as_ptr(), wtitle.as_ptr(), WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN, x, y, lw, lh, null_mut(), null_mut(), GetModuleHandleW(null_mut()), null_mut());
        if hwnd.is_null() {
            drop(Box::from_raw(dptr));
            return null_mut();
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, dptr as isize);
        crate::wnd::apply_borderless_dwm(hwnd);
        if let Ok(mut list) = pin_list().lock() {
            list.push((hwnd as usize, note_path_key(folder)));
        }
        ShowWindow(hwnd, 4); // SW_SHOWNOACTIVATE
        SetTimer(hwnd, TIMER_ANIM, 2000, null());
        pin_persist_positions();
        hwnd
    }
}

pub fn ensure_pin_class() {
    PIN_CLASS_ONCE.get_or_init(|| unsafe {
        let cls = wide("FolderRemarkPinWnd");
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0x0002_0000, // CS_DROPSHADOW
            wnd_proc: pin_wnd_proc as *const () as usize,
            cls_extra: 0, wnd_extra: 0,
            inst: GetModuleHandleW(null_mut()),
            icon: app_icon(false),
            cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            background: null_mut(), menu_name: null(),
            class_name: cls.as_ptr(), icon_sm: app_icon(true),
        };
        RegisterClassExW(&wc);
        true
    });
}

/// 钉住一个文件夹备注（重复钉同一文件夹时直接把原窗口提到最前）
pub fn pin_folder_note(folder: &str) {
    ensure_pin_class();
    let key = note_path_key(folder);
    let mut existing_hwnd: HWND = null_mut();
    if let Ok(list) = pin_list().lock() {
        if let Some((ha, _)) = list.iter().find(|(_, k)| k == &key) {
            existing_hwnd = *ha as HWND;
        }
    }
    unsafe {
        if !existing_hwnd.is_null() {
            ShowWindow(existing_hwnd, SW_SHOW);
            BringWindowToTop(existing_hwnd);
            SetWindowPos(existing_hwnd, (-1isize) as HWND, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
            return;
        }
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let cascade = PIN_CASCADE.get_or_init(|| Mutex::new(0)).lock().map(|mut n| { let v = *n; *n = (*n + 1) % 8; v }).unwrap_or(0) as i32;
        let step = (26.0 * cascade as f32) as i32;
        let x = (pt.x - (120.0 * cascade as f32 * 0.0) as i32 - 160 + step).clamp(8, (sw - 360).max(8));
        let y = (pt.y + 30 + step).clamp(8, (sh - 240).max(8));
        pinboard_create_window(folder, x, y, 0, 0);
    }
}

/// 启动时恢复上次未取消的钉住窗口
pub fn restore_pinned_windows() {
    let raw = cfg_bin_get("PinsBin").unwrap_or_default();
    let entries = decode_pins_bin(&raw);
    if entries.is_empty() { return; }
    ensure_pin_class();
    for (path, x, y, w, h) in entries {
        if !dir_is_valid(&path) { continue; }
        // 若恢复时已存在（例如消息重入）则跳过
        let key = note_path_key(&path);
        let exists = pin_list().lock().map(|l| l.iter().any(|(_, k)| k == &key)).unwrap_or(false);
        if !exists {
            pinboard_create_window(&path, x, y, w, h);
        }
    }
}

pub fn pinboard_refresh_theme() {
    if let Ok(list) = pin_list().lock() {
        for (ha, _) in list.iter() {
            unsafe { InvalidateRect(*ha as HWND, null(), 0); }
        }
    }
}

pub const WM_THEMECHANGE: u32 = 0x0031;

pub static PENDING_PINS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// 在主窗 UI 线程中排空待钉队列
pub fn pinboard_drain_pending() {
    let items: Vec<String> = match PENDING_PINS.lock() {
        Ok(mut q) => { let v = q.drain(..).collect(); v }
        Err(_) => Vec::new(),
    };
    for p in items { pin_folder_note(&p); }
}
