use core::ffi::c_void;
use core::ptr::{null, null_mut};
use crate::win32::{AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HANDLE, HDC, HGDIOBJ, HINSTANCE, HWND, OPENFILENAMEW, POINT, PostMessageW, RECT, SendMessageW, SetFocus, SetForegroundWindow, TrackPopupMenu, wide};

// ---- v1.4 补充 Win32 FFI 与结构体（独立 extern 块，不与上方声明冲突） ----
#[repr(C)]
pub struct MINMAXINFO {
    pub pt_reserved: POINT,
    pub pt_max_size: POINT,
    pub pt_max_position: POINT,
    pub pt_min_track_size: POINT,
    pub pt_max_track_size: POINT,
}

#[repr(C)]
pub struct KBDLLHOOKSTRUCT {
    pub vk_code: u32,
    pub scan_code: u32,
    pub flags: u32,
    pub time: u32,
    pub extra_info: usize,
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    pub fn MoveWindow(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
    pub fn RegisterHotKey(hwnd: HWND, id: i32, modifiers: u32, vk: u32) -> i32;
    pub fn UnregisterHotKey(hwnd: HWND, id: i32) -> i32;
    pub fn SetWindowsHookExW(idHook: i32, lpfn: usize, hMod: HINSTANCE, dwThreadId: u32) -> HANDLE;
    pub fn UnhookWindowsHookEx(hhk: HANDLE) -> i32;
    pub fn CallNextHookEx(hhk: HANDLE, nCode: i32, wParam: usize, lParam: isize) -> isize;
    pub fn BringWindowToTop(hwnd: HWND) -> i32;
    pub fn GetForegroundWindow() -> HWND;
    pub fn IsWindowVisible(hwnd: HWND) -> i32;
}

#[link(name = "comdlg32", kind = "raw-dylib")]
extern "system" {
    pub fn GetSaveFileNameW(ofn: *mut OPENFILENAMEW) -> i32;
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    pub fn GetLogicalDrives() -> u32;
    pub fn GetDriveTypeW(root_path_name: *const u16) -> u32;
    pub fn GetTickCount64() -> u64;
}
#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    pub fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    pub fn GetStockObject(i: i32) -> HGDIOBJ;
}

// ---- 无边框原生缩放（NCCALCSIZE + NCHITTEST）辅助 FFI ----
#[repr(C)]
pub struct MONITORINFO {
    pub cb_size: u32,
    pub rc_monitor: RECT,
    pub rc_work: RECT,
    pub dw_flags: u32,
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    pub fn IsZoomed(hwnd: HWND) -> i32;
    pub fn MonitorFromWindow(hwnd: HWND, dwflags: u32) -> HANDLE;
    pub fn MonitorFromPoint(pt: POINT, dwflags: u32) -> HANDLE;
    pub fn GetMonitorInfoW(hmon: HANDLE, lpmi: *mut MONITORINFO) -> i32;
}

// ---- 搜索 / 免打扰 / 玻璃卡片 / 编辑框通用辅助 ----
#[repr(C)]
pub struct SYSTEMTIME {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

#[repr(C)]
pub struct FILETIME { pub low: u32, pub high: u32 }

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    pub fn CompareStringEx(
        locale: *const u16, flags: u32, s1: *const u16, c1: i32, s2: *const u16, c2: i32,
        version: *mut c_void, reserved: *mut c_void, param: isize,
    ) -> i32;
    pub fn GetLocalTime(st: *mut SYSTEMTIME);
    pub fn FileTimeToLocalFileTime(ft: *const FILETIME, out: *mut FILETIME) -> i32;
    pub fn FileTimeToSystemTime(ft: *const FILETIME, out: *mut SYSTEMTIME) -> i32;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    pub fn SetLayeredWindowAttributes(hwnd: HWND, key: u32, alpha: u8, flags: u32) -> i32;
    pub fn IsClipboardFormatAvailable(format: u32) -> i32;
}

#[link(name = "imm32", kind = "raw-dylib")]
extern "system" {
    pub fn ImmGetContext(hwnd: HWND) -> HANDLE;
    pub fn ImmReleaseContext(hwnd: HWND, himc: HANDLE) -> i32;
    pub fn ImmGetCompositionStringW(himc: HANDLE, index: u32, buf: *mut c_void, len: u32) -> i32;
}

/// 输入法正在组字时不要拦截 Enter / Esc / 导航键，否则中文候选确认会误触发保存或切换。
pub fn ime_composing(hwnd: HWND) -> bool {
    unsafe {
        let himc = ImmGetContext(hwnd);
        if himc.is_null() { return false; }
        let n = ImmGetCompositionStringW(himc, 8 /* GCS_COMPSTR */, null_mut(), 0);
        ImmReleaseContext(hwnd, himc);
        n > 0
    }
}

pub fn edit_select_all(hwnd: HWND) {
    unsafe { SendMessageW(hwnd, 0x00B1 /* EM_SETSEL */, 0, -1); }
}

/// 标准 EDIT 的统一中文右键菜单（撤销/剪切/复制/粘贴/删除/全选），返回是否已处理。
pub fn show_edit_context_menu(hwnd: HWND) -> bool {
    unsafe {
        let mut s: i32 = 0;
        let mut e: i32 = 0;
        SendMessageW(hwnd, 0x00B0 /* EM_GETSEL */, &mut s as *mut i32 as usize, &mut e as *mut i32 as isize);
        let has_sel = e > s;
        let can_undo = SendMessageW(hwnd, 0x00C6 /* EM_CANUNDO */, 0, 0) != 0;
        let can_paste = IsClipboardFormatAvailable(13 /* CF_UNICODETEXT */) != 0;

        let menu = CreatePopupMenu();
        if menu.is_null() { return false; }
        let add = |flags: u32, id: usize, text: &str| {
            AppendMenuW(menu, flags, id, wide(text).as_ptr());
        };
        add(if can_undo { 0 } else { 0x1 /* MF_GRAYED */ }, 1, "撤销\tCtrl+Z");
        AppendMenuW(menu, 0x800 /* MF_SEPARATOR */, 0, null());
        add(if has_sel { 0 } else { 0x1 }, 2, "剪切\tCtrl+X");
        add(if has_sel { 0 } else { 0x1 }, 3, "复制\tCtrl+C");
        add(if can_paste { 0 } else { 0x1 }, 4, "粘贴\tCtrl+V");
        add(if has_sel { 0 } else { 0x1 }, 5, "删除\tDel");
        AppendMenuW(menu, 0x800, 0, null());
        add(0, 6, "全选\tCtrl+A");

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, 0x0102 /* TPM_RETURNCMD | TPM_RIGHTBUTTON */, pt.x, pt.y, 0, hwnd, null());
        DestroyMenu(menu);
        PostMessageW(hwnd, 0, 0, 0);
        match cmd {
            1 => { SendMessageW(hwnd, 0x0222 /* WM_UNDO */, 0, 0); }
            2 => { SendMessageW(hwnd, 0x0300 /* WM_CUT */, 0, 0); }
            3 => { SendMessageW(hwnd, 0x0301 /* WM_COPY */, 0, 0); }
            4 => { SendMessageW(hwnd, 0x0302 /* WM_PASTE */, 0, 0); }
            5 => { SendMessageW(hwnd, 0x0303 /* WM_CLEAR */, 0, 0); }
            6 => { SendMessageW(hwnd, 0x00B1 /* EM_SETSEL */, 0, -1); }
            _ => return false,
        }
        SetFocus(hwnd);
        true
    }
}

/// 本地时间距离次日 0 点还有多少秒（用于“暂停到今天结束”）。
pub fn secs_until_local_midnight() -> u64 {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        let rem = (23u64.saturating_sub(st.hour as u64)) * 3600
            + (59u64.saturating_sub(st.minute as u64)) * 60
            + (59u64.saturating_sub(st.second as u64)) + 1;
        rem.max(1)
    }
}

