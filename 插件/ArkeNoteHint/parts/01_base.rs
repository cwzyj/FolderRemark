// ArkeNoteHint — Rust 原生版 Arke 文件夹备注伴侣（零第三方 crate，rustc 直接构建）
// 功能：Arke 文件列表/侧边栏导航树悬停备注卡片、选中/进入备注卡片、Ctrl+Alt+N 热键、--quit 退出、单实例。

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

type P = *mut c_void;
type HWND = P;
type HDC = P;

const WND_CLASS: &str = "ArkeNoteHintWnd";
const CTRL_TITLE: &str = "ArkeNoteHintControl";
const OVERLAY_TITLE: &str = "ArkeNoteHint";
const ARKE_EXE: &str = r"D:\Arke\arke.exe";
const REST_DELAY_MS: u128 = 220;
const NOTE_TTL_SECS: u64 = 1;
// 状态兜底轮询间隔 2.5s（代码中直接以毫秒比较）
const TOAST_SECS: u64 = 4;
const HOTKEY_SECS: u64 = 5;
const MAX_NOTE_CHARS: usize = 2000;

// 与主程序默认悬停卡外观参数保持一致（见源码/src/modcfg.rs：CardFontPx=14 / CardMaxW=380 / CardMaxLines=10）
const BASE_FONT_PX: f32 = 14.0;
const BASE_MAX_W: f32 = 380.0;
const BASE_MIN_W: f32 = 238.0;
const BASE_PAD_X: f32 = 12.0;
const BASE_PAD_Y: f32 = 10.0;
const HOVER_MAX_LINES: i32 = 10;
const LINE_H_K: f32 = 1.42;

// ---------- 37 共享主程序外观与免打扰配置（只读 HKCU\Software\FolderRemark，主程序不做任何 Arke 适配） ----------
#[derive(Clone, Copy)]
struct SharedCfg {
    font_px: f32, max_w: f32, max_lines: i32, theme: u32,
    opacity: u32, border: u32, delay_ms: u32, pause_until: u64,
}
impl SharedCfg {
    fn defaults() -> Self {
        SharedCfg { font_px: BASE_FONT_PX, max_w: BASE_MAX_W, max_lines: HOVER_MAX_LINES, theme: 0, opacity: 94, border: 60, delay_ms: REST_DELAY_MS as u32, pause_until: 0 }
    }
}
fn reg_get_dword_plug(subkey: &str, name: &str, def: u32) -> u32 {
    unsafe {
        let sk = wide(subkey);
        let nm = wide(name);
        let mut val: u32 = def;
        let mut sz: u32 = 4;
        let hkey = (0x8000_0001u32 as i32 as isize) as P; // HKEY_CURRENT_USER
        if RegGetValueW(hkey, sk.as_ptr(), nm.as_ptr(), 0x0000_0010 /*RRF_RT_REG_DWORD*/, ptr::null_mut(), &mut val as *mut u32 as *mut c_void, &mut sz) == 0 {
            val
        } else { def }
    }
}
#[cfg(test)]
fn shared_cfg() -> SharedCfg { SharedCfg::defaults() }
#[cfg(not(test))]
fn shared_cfg() -> SharedCfg {
    static CFG_CACHE: OnceLock<Mutex<(u64, SharedCfg)>> = OnceLock::new();
    let cell = CFG_CACHE.get_or_init(|| Mutex::new((u64::MAX, SharedCfg::defaults())));
    if let Ok(mut g) = cell.lock() {
        let now = unsafe { GetTickCount64() };
        if g.0 != u64::MAX && now.saturating_sub(g.0) < 500 { return g.1; }
        let font_px = reg_get_dword_plug("Software\\FolderRemark", "CardFontPx", 14).clamp(11, 24) as f32;
        let max_w = reg_get_dword_plug("Software\\FolderRemark", "CardMaxW", 380).clamp(260, 680) as f32;
        let max_lines = reg_get_dword_plug("Software\\FolderRemark", "CardMaxLines", 10).clamp(3, 24) as i32;
        let theme = reg_get_dword_plug("Software\\FolderRemark", "CardTheme", 0).min(2);
        let opacity = reg_get_dword_plug("Software\\FolderRemark", "CardOpacity", 94).clamp(80, 100);
        let border = reg_get_dword_plug("Software\\FolderRemark", "CardBorder", 60).min(100);
        let delay_ms = reg_get_dword_plug("Software\\FolderRemark", "HoverDelayMs", REST_DELAY_MS as u32).clamp(60, 1500);
        let pause_until = reg_get_dword_plug("Software\\FolderRemark", "PauseHoverUntil", 0) as u64;
        let c = SharedCfg { font_px, max_w, max_lines, theme, opacity, border, delay_ms, pause_until };
        g.0 = now;
        g.1 = c;
        return c;
    }
    SharedCfg::defaults()
}
fn plugin_is_dark(cfg: SharedCfg) -> bool {
    match cfg.theme {
        1 => false,
        2 => true,
        _ => reg_get_dword_plug("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme", 1) == 0,
    }
}
fn plugin_paused(cfg: SharedCfg) -> bool {
    let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    cfg.pause_until > now
}
fn plugin_layer_alpha(opacity: u32) -> u8 {
    (((opacity.clamp(80, 100) as f32) / 100.0 * 255.0).round() as u8).max(1)
}
fn blend_rgb_plug(bg: u32, accent: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mx = |a: u32, b: u32| ((a as f32) * (1.0 - t) + (b as f32) * t).round().clamp(0.0, 255.0) as u32;
    (mx((bg >> 16) & 0xFF, (accent >> 16) & 0xFF) << 16) | (mx((bg >> 8) & 0xFF, (accent >> 8) & 0xFF) << 8) | mx(bg & 0xFF, accent & 0xFF)
}

const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_DESTROY: u32 = 0x0002;
const WM_MOUSEACTIVATE: u32 = 0x0021;
const WM_NCHITTEST: u32 = 0x0084;
const WM_HOTKEY: u32 = 0x0312;
const WM_UI: u32 = 0x8001;
const WM_PLUG_SAVE: u32 = 0x8002;
const WM_PLUG_CANCEL: u32 = 0x8003;
const WM_TIMER_MSG: u32 = 0x0113;
const WM_CTLCOLOREDIT_MSG: u32 = 0x0133;
const WM_KEYDOWN_MSG: u32 = 0x0100;
const WM_LBUTTONUP_MSG: u32 = 0x0202;
const WM_MOUSEMOVE_MSG: u32 = 0x0200;
const GWL_EXSTYLE_PLUG: i32 = -20;
const GWLP_WNDPROC_PLUG: i32 = -4;
const CONE_DWELL_MS: u64 = 300;
const CONE_JITTER_PX: i32 = 3;

const SRCCOPY: u32 = 0x00CC0020;
const PS_SOLID: i32 = 0;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
struct RECT { left: i32, top: i32, right: i32, bottom: i32 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT { x: i32, y: i32 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MONITORINFO {
    cb_size: u32,
    rc_monitor: RECT,
    rc_work: RECT,
    dw_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MSG { hwnd: P, message: u32, w_param: usize, l_param: isize, time: u32, pt: POINT, private: u32 }

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: u32, style: u32, lpfn_wndproc: usize,
    cb_cls_extra: i32, cb_wnd_extra: i32,
    h_instance: P, h_icon: P, h_cursor: P, hbr_background: P,
    lpsz_menu_name: *const u16, lpsz_class_name: *const u16, h_icon_sm: P,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID { d1: u32, d2: u16, d3: u16, d4: [u8; 8] }

#[repr(C)]
#[derive(Clone, Copy)]
struct VARIANT { vt: u16, r1: u16, r2: u16, r3: u16, val: u64 }

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn WindowFromPoint(pt: POINT) -> HWND;
    fn GetAncestor(hwnd: HWND, flags: u32) -> HWND;
    fn GetForegroundWindow() -> HWND;
    fn GetClassNameW(hwnd: HWND, buf: *mut u16, n: i32) -> i32;
    fn IsIconic(hwnd: HWND) -> i32;
    fn GetCursorPos(pt: *mut POINT) -> i32;
    fn MonitorFromPoint(pt: POINT, flags: u32) -> P;
    fn GetMonitorInfoW(hmon: P, mi: *mut MONITORINFO) -> i32;
    fn GetSystemMetrics(idx: i32) -> i32;
    fn SystemParametersInfoW(action: u32, param: u32, pv: *mut c_void, winini: u32) -> i32;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn BeginPaint(hwnd: HWND, ps: *mut c_void) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const c_void) -> i32;
    fn DrawTextW(hdc: HDC, text: *const u16, count: i32, rc: *mut RECT, flags: u32) -> i32;
    fn CreateWindowExW(ex_style: u32, cls: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: P, inst: P, param: P) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
    fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn SetWindowRgn(hwnd: HWND, rgn: P, redraw: i32) -> i32;
    fn FindWindowW(cls: *const u16, name: *const u16) -> HWND;
    fn PostMessageW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> i32;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> isize;
    fn PostQuitMessage(code: i32) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn SetProcessDpiAwarenessContext(value: isize) -> i32;
    fn GetWindowRect(hwnd: HWND, rc: *mut RECT) -> i32;
    fn InvalidateRect(hwnd: HWND, rc: *const RECT, erase: i32) -> i32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn RegisterHotKey(hwnd: HWND, id: i32, mods: u32, vk: u32) -> i32;
    fn FillRect(hdc: HDC, rc: *const RECT, br: P) -> i32;
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn GetParent(hwnd: HWND) -> HWND;
    fn GetWindowLongPtrW(hwnd: HWND, idx: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: HWND, idx: i32, val: isize) -> isize;
    fn CallWindowProcW(prev: isize, hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
    fn SendMessageW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
    fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    fn LoadCursorW(inst: P, name: *const u16) -> P;
    fn SetCursor(hcur: P) -> P;
    fn UpdateLayeredWindow(hwnd: HWND, hdc_dst: HDC, dst_pt: *const POINT, size: *const ConeSize, hdc_src: HDC, src_pt: *const POINT, cr_key: u32, blend: *const BlendFn, flags: u32) -> i32;
    fn IsWindowVisible(hwnd: HWND) -> i32;
    fn SetTimer(hwnd: HWND, id: usize, ms: u32, f: P) -> usize;
    fn KillTimer(hwnd: HWND, id: usize) -> i32;
    fn SetLayeredWindowAttributes(hwnd: HWND, cr_key: u32, alpha: u8, flags: u32) -> i32;
    fn OpenClipboard(hwnd: HWND) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(fmt: u32, mem: P) -> P;
    fn CloseClipboard() -> i32;
    fn CreatePopupMenu() -> P;
    fn AppendMenuW(menu: P, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(menu: P, flags: u32, x: i32, y: i32, reserved: i32, hwnd: HWND, rc: *const RECT) -> i32;
    fn DestroyMenu(menu: P) -> i32;
    fn MessageBoxW(hwnd: HWND, text: *const u16, title: *const u16, flags: u32) -> i32;
}

#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    fn RegGetValueW(hkey: P, subkey: *const u16, value: *const u16, flags: u32, typ: *mut u32, data: *mut c_void, cb: *mut u32) -> i32;
}

#[link(name = "imm32", kind = "raw-dylib")]
extern "system" {
    fn ImmGetContext(hwnd: HWND) -> P;
    fn ImmReleaseContext(hwnd: HWND, himc: P) -> i32;
    fn ImmGetCompositionStringW(himc: P, index: u32, buf: *mut c_void, len: u32) -> i32;
}
fn plugin_ime_composing(hwnd: HWND) -> bool {
    unsafe {
        let h = ImmGetContext(hwnd);
        if h.is_null() { return false; }
        let n = ImmGetCompositionStringW(h, 0x0008 /*GCS_COMPSTR*/, ptr::null_mut(), 0);
        ImmReleaseContext(hwnd, h);
        n > 0
    }
}
#[repr(C)]
struct ConeSize { cx: i32, cy: i32 }
#[repr(C)]
struct BlendFn { op: u8, flags: u8, alpha: u8, fmt: u8 }
#[repr(C)]
struct Bih {
    size: u32, w: i32, h: i32, planes: u16, bpp: u16,
    comp: u32, size_img: u32, xppm: i32, yppm: i32, clr_used: u32, clr_imp: u32,
}
#[repr(C)]
struct Bmi { hdr: Bih, colors: [u32; 1] }

#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> P;
    fn CreatePen(style: i32, width: i32, color: u32) -> P;
    fn CreateFontW(h: i32, w: i32, esc: i32, ori: i32, weight: i32, it: u32, ul: u32, so: u32, cs: u32, op: u32, cp: u32, q: u32, pf: u32, face: *const u16) -> P;
    fn SelectObject(hdc: HDC, obj: P) -> P;
    fn DeleteObject(obj: P) -> i32;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, rw: i32, rh: i32) -> i32;
    fn CreateRoundRectRgn(l: i32, t: i32, r: i32, b: i32, rw: i32, rh: i32) -> P;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> i32;
    fn CreateCompatibleBitmap(hdc: HDC, w: i32, h: i32) -> P;
    fn BitBlt(ddc: HDC, x: i32, y: i32, w: i32, h: i32, sdc: HDC, sx: i32, sy: i32, rop: u32) -> i32;
    fn SetBkColor(hdc: HDC, c: u32) -> u32;
    fn CreateDIBSection(hdc: HDC, bmi: *const Bmi, usage: u32, bits: *mut *mut c_void, hsec: P, offset: u32) -> P;
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> P;
    fn GetLogicalDrives() -> u32;
    fn CreateMutexW(sa: P, initial_owner: i32, name: *const u16) -> P;
    fn GetLastError() -> u32;
    fn CloseHandle(h: P) -> i32;
    fn WaitForSingleObject(h: P, ms: u32) -> u32;
    fn MultiByteToWideChar(cp: u32, flags: u32, src: *const u8, len: i32, dst: *mut u16, dlen: i32) -> i32;
    fn GetTickCount64() -> u64;
    fn GlobalAlloc(flags: u32, bytes: usize) -> P;
    fn GlobalLock(mem: P) -> P;
    fn GlobalUnlock(mem: P) -> i32;
}

#[link(name = "ole32", kind = "raw-dylib")]
extern "system" {
    fn CoInitializeEx(pv: P, coinit: u32) -> i32;
    fn CoCreateInstance(clsid: *const GUID, outer: P, ctx: u32, riid: *const GUID, ppv: *mut P) -> i32;
}

#[link(name = "oleaut32", kind = "raw-dylib")]
extern "system" {
    fn SysFreeString(b: *mut u16);
}

#[link(name = "shcore", kind = "raw-dylib")]
extern "system" {
    fn GetDpiForMonitor(hmon: P, dpi_type: i32, dpi_x: *mut u32, dpi_y: *mut u32) -> i32;
}

#[link(name = "winmm", kind = "raw-dylib")]
extern "system" {
    fn timeBeginPeriod(period: u32) -> u32;
    fn timeEndPeriod(period: u32) -> u32;
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
fn rgb(r: u32, g: u32, b: u32) -> u32 { r | (g << 8) | (b << 16) }
