use core::ffi::c_void;
use crate::win32::{BROWSEINFOW, MSG, NOTIFYICONDATAW, OPENFILENAMEW, PAINTSTRUCT, POINT, RECT, SHELLEXECUTEINFOW, TRACKMOUSEEVENT, WNDCLASSEXW};


pub type HWND = *mut c_void;

pub type HANDLE = *mut c_void;

pub type HINSTANCE = *mut c_void;

pub type HICON = *mut c_void;

pub type HCURSOR = *mut c_void;

pub type HBRUSH = *mut c_void;

pub type HPEN = *mut c_void;

pub type HFONT = *mut c_void;

pub type HGDIOBJ = *mut c_void;

pub type HDC = *mut c_void;

pub type HKEY = *mut c_void;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    pub fn ExitProcess(code: u32);
    pub fn GetModuleFileNameW(hmod: HINSTANCE, buf: *mut u16, size: u32) -> u32;
    pub fn CloseHandle(h: HANDLE) -> i32;
    pub fn CreateMutexW(attrs: *const c_void, initial: i32, name: *const u16) -> HANDLE;
    pub fn GetFileAttributesW(name: *const u16) -> u32;
    pub fn GetFileAttributesExW(name: *const u16, level: u32, data: *mut c_void) -> i32;
    pub fn SetFileAttributesW(name: *const u16, attrs: u32) -> i32;
    pub fn DeleteFileW(name: *const u16) -> i32;
    pub fn GetLastError() -> u32;
    pub fn GetStdHandle(n: u32) -> HANDLE;
    pub fn AttachConsole(pid: u32) -> i32;
    pub fn WriteConsoleW(h: HANDLE, buf: *const c_void, n: u32, written: *mut u32, res: *const c_void) -> i32;
    pub fn WriteFile(h: HANDLE, buf: *const c_void, n: u32, written: *mut u32, ov: *const c_void) -> i32;
    pub fn GetConsoleMode(h: HANDLE, mode: *mut u32) -> i32;
    pub fn MultiByteToWideChar(
        cp: u32, flags: u32, src: *const i8, srclen: i32, dst: *mut u16, dstlen: i32,
    ) -> i32;
    pub fn ExpandEnvironmentStringsW(src: *const u16, dst: *mut u16, size: u32) -> u32;
    pub fn GlobalAlloc(flags: u32, bytes: usize) -> HANDLE;
    pub fn GlobalLock(hmem: HANDLE) -> *mut c_void;
    pub fn GlobalUnlock(hmem: HANDLE) -> i32;
    pub fn GlobalFree(hmem: HANDLE) -> HANDLE;
    pub fn WaitForSingleObject(h: HANDLE, ms: u32) -> u32;
    pub fn GetExitCodeProcess(h: HANDLE, code: *mut u32) -> i32;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn SetProcessWorkingSetSize(h: HANDLE, min: usize, max: usize) -> i32;
    pub fn GetProcessHeap() -> HANDLE;
    pub fn HeapCompact(h: HANDLE, flags: u32) -> usize;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        exstyle: u32, class: *const u16, title: *const u16, style: u32,
        x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: HANDLE,
        inst: HINSTANCE, param: *const c_void,
    ) -> HWND;
    pub fn DefWindowProcW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
    pub fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    pub fn UpdateWindow(hwnd: HWND) -> i32;
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(msg: *const MSG) -> i32;
    pub fn DispatchMessageW(msg: *const MSG) -> isize;
    pub fn PostQuitMessage(code: i32);
    pub fn SendMessageW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
    pub fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    pub fn SetFocus(hwnd: HWND) -> HWND;
    pub fn DestroyWindow(hwnd: HWND) -> i32;
    pub fn LoadCursorW(inst: HINSTANCE, name: *const u16) -> HCURSOR;
    pub fn LoadIconW(inst: HINSTANCE, name: *const u16) -> HICON;
    pub fn LoadImageW(inst: HINSTANCE, name: *const u16, ty: u32, cx: i32, cy: i32, fu_load: u32) -> *mut c_void;
    pub fn MessageBoxW(hwnd: HWND, text: *const u16, cap: *const u16, ty: u32) -> i32;
    pub fn SetWindowLongPtrW(hwnd: HWND, idx: i32, val: isize) -> isize;
    pub fn GetWindowLongPtrW(hwnd: HWND, idx: i32) -> isize;
    pub fn CallWindowProcW(proc: isize, hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
    pub fn GetClientRect(hwnd: HWND, rc: *mut RECT) -> i32;
    pub fn InvalidateRect(hwnd: HWND, rc: *const RECT, erase: i32) -> i32;
    pub fn ValidateRect(hwnd: HWND, rc: *const RECT) -> i32;
    pub fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> i32;
    pub fn FillRect(hdc: HDC, rc: *const RECT, br: HBRUSH) -> i32;
    pub fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rc: *mut RECT, fmt: u32) -> i32;
    pub fn TrackMouseEvent(tme: *mut TRACKMOUSEEVENT) -> i32;
    pub fn GetSystemMetrics(idx: i32) -> i32;
    pub fn SetProcessDPIAware() -> i32;
    pub fn SetProcessDpiAwarenessContext(value: isize) -> i32;
    pub fn SetThreadDpiAwarenessContext(value: isize) -> isize;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    pub fn GetKeyState(vk: i32) -> i16;
    pub fn SendMessageTimeoutW(
        hwnd: HWND, msg: u32, wp: usize, lp: isize, flags: u32, timeout: u32, result: *mut usize,
    ) -> isize;
    pub fn GetWindowRect(hwnd: HWND, rc: *mut RECT) -> i32;
    pub fn SystemParametersInfoW(action: u32, param: u32, pv: *mut c_void, winini: u32) -> i32;
    pub fn SetCursor(cur: HCURSOR) -> HCURSOR;
    pub fn SetCapture(hwnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> i32;
    pub fn OpenClipboard(hwnd: HWND) -> i32;
    pub fn EmptyClipboard() -> i32;
    pub fn SetClipboardData(format: u32, mem: HANDLE) -> HANDLE;
    pub fn CloseClipboard() -> i32;
    pub fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    pub fn ScreenToClient(hwnd: HWND, pt: *mut POINT) -> i32;
    pub fn SetForegroundWindow(hwnd: HWND) -> i32;
    pub fn GetCursorPos(pt: *mut POINT) -> i32;
    pub fn CreatePopupMenu() -> *mut c_void;
    pub fn AppendMenuW(menu: *mut c_void, flags: u32, id: usize, item: *const u16) -> i32;
    pub fn TrackPopupMenu(menu: *mut c_void, flags: u32, x: i32, y: i32, reserved: i32, hwnd: HWND, rect: *const c_void) -> i32;
    pub fn DestroyMenu(menu: *mut c_void) -> i32;
    pub fn FindWindowW(class: *const u16, title: *const u16) -> HWND;
    pub fn FindWindowExW(parent: HWND, after: HWND, class: *const u16, title: *const u16) -> HWND;
    pub fn PostMessageW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> i32;
    pub fn RegisterWindowMessageW(name: *const u16) -> u32;
}

#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    pub fn CreateFontW(
        height: i32, width: i32, esc: i32, ori: i32, weight: i32, italic: u32, underline: u32,
        strike: u32, charset: u32, out_prec: u32, clip_prec: u32, quality: u32, pitch: u32,
        face: *const u16,
    ) -> HFONT;
    pub fn CreateSolidBrush(color: u32) -> HBRUSH;
    pub fn CreatePen(style: i32, width: i32, color: u32) -> HPEN;
    pub fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(obj: HGDIOBJ) -> i32;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetTextColor(hdc: HDC, color: u32) -> u32;
    pub fn SetBkColor(hdc: HDC, color: u32) -> u32;
    pub fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
    pub fn MoveToEx(hdc: HDC, x: i32, y: i32, pt: *mut POINT) -> i32;
    pub fn LineTo(hdc: HDC, x: i32, y: i32) -> i32;
    pub fn GetDeviceCaps(hdc: HDC, idx: i32) -> i32;
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn CreateCompatibleBitmap(hdc: HDC, w: i32, h: i32) -> HGDIOBJ;
    pub fn BitBlt(dst: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC, sx: i32, sy: i32, rop: u32) -> i32;
    pub fn SelectClipRgn(hdc: HDC, hrgn: HGDIOBJ) -> i32;
    pub fn IntersectClipRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> i32;
    pub fn SaveDC(hdc: HDC) -> i32;
    pub fn RestoreDC(hdc: HDC, saved: i32) -> i32;
    pub fn DeleteDC(hdc: HDC) -> i32;
}
#[link(name = "shell32", kind = "raw-dylib")]
extern "system" {
    pub fn SHChangeNotify(event: i32, flags: u32, item1: *const c_void, item2: *const c_void);
    pub fn SHBrowseForFolderW(bi: *mut BROWSEINFOW) -> *mut c_void;
    pub fn SHGetPathFromIDListW(pidl: *const c_void, path: *mut u16) -> i32;
    pub fn Shell_NotifyIconW(msg: u32, data: *const NOTIFYICONDATAW) -> i32;
    pub fn ShellExecuteExW(info: *mut SHELLEXECUTEINFOW) -> i32;
    pub fn ShellExecuteW(hwnd: HWND, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> i32;
}

#[link(name = "urlmon", kind = "raw-dylib")]
extern "system" {
    pub fn URLDownloadToFileW(caller: *mut c_void, url: *const u16, file: *const u16, reserved: u32, cb: *mut c_void) -> i32;
}

#[link(name = "dwmapi", kind = "raw-dylib")]
extern "system" {
    pub fn DwmSetWindowAttribute(hwnd: HWND, attr: u32, pv: *const c_void, size: u32) -> i32;
    pub fn DwmFlush() -> i32;
}

#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    pub fn GdiFlush() -> i32;
}

#[link(name = "uxtheme", kind = "raw-dylib")]
extern "system" {
    pub fn SetWindowTheme(hwnd: HWND, pszSubAppName: *const u16, pszSubIdList: *const u16) -> i32;
}

#[link(name = "comdlg32", kind = "raw-dylib")]
extern "system" {
    pub fn GetOpenFileNameW(ofn: *mut OPENFILENAMEW) -> i32;
}

#[link(name = "ole32", kind = "raw-dylib")]
extern "system" {
    pub fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    pub fn CoUninitialize();
    pub fn CoTaskMemFree(pv: *const c_void);
}

#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    pub fn RegCreateKeyExW(
        hkey: HKEY, sub: *const u16, reserved: u32, class: *const u16, options: u32,
        sam: u32, sa: *const c_void, result: *mut HKEY, disp: *mut u32,
    ) -> i32;
    pub fn RegOpenKeyExW(hkey: HKEY, sub: *const u16, options: u32, sam: u32, result: *mut HKEY) -> i32;
    pub fn RegSetValueExW(hkey: HKEY, name: *const u16, reserved: u32, ty: u32, data: *const u8, size: u32) -> i32;
    pub fn RegDeleteTreeW(hkey: HKEY, sub: *const u16) -> i32;
    pub fn RegDeleteValueW(hkey: HKEY, name: *const u16) -> i32;
    pub fn RegCloseKey(hkey: HKEY) -> i32;
    pub fn RegGetValueW(
        hkey: HKEY, sub: *const u16, name: *const u16, flags: u32, ty: *mut u32,
        data: *mut c_void, size: *mut u32,
    ) -> i32;
    pub fn RegEnumKeyExW(
        hkey: HKEY, idx: u32, name: *mut u16, name_len: *mut u32, reserved: *mut u32,
        class: *mut u16, class_len: *mut u32, ft: *mut c_void,
    ) -> i32;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    pub fn WindowFromPoint(pt: POINT) -> HWND;
    pub fn GetParent(hwnd: HWND) -> HWND;
    pub fn GetAncestor(hwnd: HWND, flags: u32) -> HWND;
    pub fn GetClassNameW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    pub fn IsIconic(hwnd: HWND) -> i32;
    pub fn GetDpiForWindow(hwnd: HWND) -> u32;
    pub fn PeekMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32, remove: u32) -> i32;
    pub fn SetTimer(hwnd: HWND, n_id_event: usize, u_elapse: u32, lp_timer_func: *const c_void) -> usize;
    pub fn KillTimer(hwnd: HWND, n_id_event: usize) -> i32;
    pub fn ClientToScreen(hwnd: HWND, lp_point: *mut POINT) -> i32;
}

