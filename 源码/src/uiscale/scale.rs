#![allow(clippy::missing_safety_doc)] // FFI/Windows 指针入口，调用前提由调用约定与函数注释约束
use core::ffi::c_void;
use core::ptr::null_mut;
use crate::consts::{LOGPIXELSX, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA};
use crate::win32::{GetClassNameW, GetDC, GetDeviceCaps, GetDpiForWindow, GetForegroundWindow, GetMonitorInfoW, GetSystemMetrics, GetWindowRect, HANDLE, HWND, MonitorFromPoint, MonitorFromWindow, MONITORINFO, POINT, RECT, ReleaseDC, SystemParametersInfoW};

// 统一 UI 缩放规范（全程序所有窗口共用）
//
// 目标：不同 DPI、不同分辨率、不同屏幕尺寸、不同放大倍率下，
// 窗口和控件的「相对观感」保持一致，不出现固定像素写死导致的大得夸张或小得看不清。
//
// 公式：
//   1. dpi_scale = DPI / 96（96 DPI = 100%，192 DPI = 200%），限制在 0.75..=3.0；
//   2. logical = 工作区物理像素 / dpi_scale，得到进入缩放后的逻辑工作区；
//   3. density = sqrt(logical 面积 / (1920 * 1080))，限制在 0.90..=1.25：
//      - 2560x1600@200%（逻辑 1280x800）密度 ≈ 0.70 -> 取 0.90，整体收紧 10%（1.8x，而非过小的 1.6x）；
//        旧 0.80 让 16 寸 2.5K@200% 上中文正文只有约 20px/7.8pt，远小于系统 12pt 且发虚；
//      - 4K@150%（逻辑 2560x1440）密度 ≈ 1.33 -> 取 1.25，整体略放大；
//      - 1920x1080@100% / 3840x2160@200% 密度 = 1.0，完全按 DPI；
//   4. scale = clamp(dpi_scale * density, 0.75, 3.0)。


pub const UI_REF_W: f32 = 1920.0;
pub const UI_REF_H: f32 = 1080.0;
pub const UI_DENSITY_MIN: f32 = 0.90;
pub const UI_DENSITY_MAX: f32 = 1.25;
pub const UI_SCALE_MIN: f32 = 0.75;
pub const UI_SCALE_MAX: f32 = 3.0;

/// 纯函数计算统一缩放倍率，便于单元测试与跨模块复用
pub fn adaptive_scale_pure(dpi: u32, work_w: i32, work_h: i32) -> f32 {
    let dpi = if dpi == 0 { 96 } else { dpi };
    let dpi_scale = (dpi as f32 / 96.0).clamp(0.75, 3.0);
    let (ww, wh) = if work_w > 0 && work_h > 0 {
        (work_w as f32, work_h as f32)
    } else {
        (UI_REF_W, UI_REF_H)
    };
    let lw = ww / dpi_scale;
    let lh = wh / dpi_scale;
    let density = ((lw * lh) / (UI_REF_W * UI_REF_H)).sqrt();
    let screen_k = density.clamp(UI_DENSITY_MIN, UI_DENSITY_MAX);
    (dpi_scale * screen_k).clamp(UI_SCALE_MIN, UI_SCALE_MAX)
}

/// 主屏工作区（物理像素）：(left, top, width, height)
pub unsafe fn primary_work_area() -> (i32, i32, i32, i32) {
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut RECT as *mut c_void, 0) != 0 {
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);
        return (rc.left, rc.top, w, h);
    }
    (0, 0, GetSystemMetrics(SM_CXSCREEN).max(1), GetSystemMetrics(SM_CYSCREEN).max(1))
}

pub fn work_from_monitor(hm: HANDLE) -> Option<(i32, i32, i32, i32)> {
    if hm.is_null() {
        return None;
    }
    let mut mi = MONITORINFO {
        cb_size: std::mem::size_of::<MONITORINFO>() as u32,
        rc_monitor: RECT { left: 0, top: 0, right: 0, bottom: 0 },
        rc_work: RECT { left: 0, top: 0, right: 0, bottom: 0 },
        dw_flags: 0,
    };
    if unsafe { GetMonitorInfoW(hm, &mut mi) } == 0 {
        return None;
    }
    let w = (mi.rc_work.right - mi.rc_work.left).max(1);
    let h = (mi.rc_work.bottom - mi.rc_work.top).max(1);
    Some((mi.rc_work.left, mi.rc_work.top, w, h))
}

/// 窗口所在显示器的工作区（物理像素）：(left, top, width, height)
pub unsafe fn work_area_for_hwnd(hwnd: HWND) -> (i32, i32, i32, i32) {
    if !hwnd.is_null() {
        if let Some(v) = work_from_monitor(MonitorFromWindow(hwnd, 2 /*MONITOR_DEFAULTTONEAREST*/)) {
            return v;
        }
    }
    primary_work_area()
}

/// 指定屏幕坐标所在显示器的工作区（物理像素）：(left, top, width, height)
pub unsafe fn work_area_for_point(x: i32, y: i32) -> (i32, i32, i32, i32) {
    if let Some(v) = work_from_monitor(MonitorFromPoint(POINT { x, y }, 2)) {
        return v;
    }
    primary_work_area()
}

/// 统一倍率：按窗口 DPI 与其所在显示器工作区计算
pub unsafe fn scale_for_hwnd(hwnd: HWND) -> f32 {
    let dpi = if hwnd.is_null() { 0 } else { GetDpiForWindow(hwnd) };
    let (_, _, ww, wh) = work_area_for_hwnd(hwnd);
    adaptive_scale_pure(dpi, ww, wh)
}

/// 统一倍率：按屏幕坐标所在显示器工作区与给定 DPI 计算（悬停卡等跟随鼠标的窗口用）
pub unsafe fn scale_for_point(x: i32, y: i32, dpi_hint: u32) -> f32 {
    let dpi = if dpi_hint > 0 {
        dpi_hint
    } else {
        let hdc = GetDC(null_mut());
        let d = if hdc.is_null() { 96 } else { GetDeviceCaps(hdc, LOGPIXELSX).max(96) as u32 };
        if !hdc.is_null() { ReleaseDC(null_mut(), hdc); }
        d
    };
    let (_, _, ww, wh) = work_area_for_point(x, y);
    adaptive_scale_pure(dpi, ww, wh)
}

/// 前景窗口是否真正全屏（覆盖整块显示器，包含任务栏区域），用于自动免打扰。
/// 最大化但保留任务栏的窗口不算，资源管理器/桌面/本程序自身也不算。
pub unsafe fn foreground_is_fullscreen() -> bool {
    let fg = GetForegroundWindow();
    if fg.is_null() { return false; }
    let mut buf = [0u16; 128];
    let n = GetClassNameW(fg, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 { return false; }
    let cls = String::from_utf16_lossy(&buf[..n as usize]);
    if cls == "Progman" || cls == "WorkerW" || cls == "Shell_TrayWnd" || cls.starts_with("FolderRemark") || cls.starts_with("ArkeNote") {
        return false;
    }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if GetWindowRect(fg, &mut rc) == 0 { return false; }
    let hm = MonitorFromWindow(fg, 2);
    if hm.is_null() { return false; }
    let mut mi = MONITORINFO {
        cb_size: std::mem::size_of::<MONITORINFO>() as u32,
        rc_monitor: RECT { left: 0, top: 0, right: 0, bottom: 0 },
        rc_work: RECT { left: 0, top: 0, right: 0, bottom: 0 },
        dw_flags: 0,
    };
    if GetMonitorInfoW(hm, &mut mi) == 0 { return false; }
    let m = &mi.rc_monitor;
    rc.left <= m.left + 1 && rc.top <= m.top + 1 && rc.right >= m.right - 1 && rc.bottom >= m.bottom - 1
}

/// 主屏启动时的统一倍率（窗口创建前拿不到 HWND，用主屏 DPI + 主屏工作区）
pub unsafe fn initial_scale() -> f32 {
    let hdc = GetDC(null_mut());
    let dpi = if hdc.is_null() { 96 } else { GetDeviceCaps(hdc, LOGPIXELSX).max(96) as u32 };
    if !hdc.is_null() { ReleaseDC(null_mut(), hdc); }
    let (_, _, ww, wh) = primary_work_area();
    adaptive_scale_pure(dpi, ww, wh)
}
