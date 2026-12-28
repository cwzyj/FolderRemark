#![allow(clippy::missing_safety_doc)] // FFI/Windows 指针入口，调用前提由调用约定与函数注释约束
use core::ffi::c_void;
use core::ptr::null_mut;
use crate::consts::{APP_ICON_ID, IDI_APPLICATION, IMAGE_ICON, LR_SHARED, SM_CXICON_APP, SM_CXSMICON_APP, SM_CYICON_APP, SM_CYSMICON_APP};
use crate::win32::{CloseClipboard, EmptyClipboard, GetModuleFileNameW, GetModuleHandleW, GetSystemMetrics, GlobalAlloc, GlobalFree, GlobalLock, GlobalUnlock, HDC, HICON, HWND, LoadIconW, LoadImageW, OpenClipboard, SetClipboardData, wide};


#[repr(C)]
pub struct GdiplusStartupInput {
    pub version: u32,
    pub debug_event_callback: *const c_void,
    pub suppress_background_thread: i32,
    pub suppress_external_codecs: i32,
}

#[link(name = "gdiplus")]
extern "system" {
    pub fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut c_void) -> i32;
    pub fn GdiplusShutdown(token: usize);
    pub fn GdipCreateFromHDC(hdc: HDC, g: *mut *mut c_void) -> i32;
    pub fn GdipDeleteGraphics(g: *mut c_void);
    pub fn GdipSetSmoothingMode(g: *mut c_void, mode: i32) -> i32;
    pub fn GdipCreatePath(fill_mode: i32, p: *mut *mut c_void) -> i32;
    pub fn GdipDeletePath(p: *mut c_void);
    pub fn GdipResetPath(p: *mut c_void) -> i32;
    pub fn GdipAddPathArc(p: *mut c_void, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    pub fn GdipAddPathRectangle(p: *mut c_void, x: f32, y: f32, w: f32, h: f32) -> i32;
    pub fn GdipClosePathFigure(p: *mut c_void) -> i32;
    pub fn GdipFillPath(g: *mut c_void, b: *mut c_void, p: *mut c_void) -> i32;
    pub fn GdipDrawPath(g: *mut c_void, pen: *mut c_void, p: *mut c_void) -> i32;
    pub fn GdipCreateSolidFill(argb: u32, b: *mut *mut c_void) -> i32;
    pub fn GdipDeleteBrush(b: *mut c_void) -> i32;
    pub fn GdipCreatePen1(argb: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    pub fn GdipDeletePen(pen: *mut c_void) -> i32;
    pub fn GdipSetPenStartCap(pen: *mut c_void, cap: i32) -> i32;
    pub fn GdipSetPenEndCap(pen: *mut c_void, cap: i32) -> i32;
    pub fn GdipSetPenLineJoin(pen: *mut c_void, join: i32) -> i32;
    pub fn GdipDrawLine(g: *mut c_void, pen: *mut c_void, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
    pub fn GdipSetClipRect(g: *mut c_void, x: f32, y: f32, w: f32, h: f32, combine: i32) -> i32;
    pub fn GdipResetClip(g: *mut c_void) -> i32;
}

#[link(name = "winmm")]
extern "system" {
    pub fn timeBeginPeriod(period: u32) -> u32;
    pub fn timeEndPeriod(period: u32) -> u32;
}

thread_local! {
    pub static GP_CUR: std::cell::Cell<*mut c_void> = const { std::cell::Cell::new(std::ptr::null_mut()) };
    /// 当前绘制上下文若是包在 32bpp PArgb DIB 上的 GDI+ Graphics，则非空：文字直接用 GDI+ 画入预乘画布。
    pub static GP_PREMUL: std::cell::Cell<*mut c_void> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

#[repr(C)]
pub struct GpRectF { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

#[link(name = "gdiplus", kind = "raw-dylib")]
extern "system" {
    pub fn GdipCreateBitmapFromScan0(width: i32, height: i32, stride: i32, format: i32, scan0: *mut u32, bmp: *mut *mut c_void) -> i32;
    pub fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    pub fn GdipDisposeImage(image: *mut c_void) -> i32;
    pub fn GdipCreateFontFromDC(hdc: HDC, font: *mut *mut c_void) -> i32;
    pub fn GdipCreateFontFamilyFromName(name: *const u16, collection: *mut c_void, family: *mut *mut c_void) -> i32;
    pub fn GdipCreateFont(family: *mut c_void, em_size: f32, style: i32, unit: i32, font: *mut *mut c_void) -> i32;
    pub fn GdipDeleteFontFamily(family: *mut c_void) -> i32;
    pub fn GdipDeleteFont(font: *mut c_void) -> i32;
    pub fn GdipStringFormatGetGenericTypographic(format: *mut *mut c_void) -> i32;
    pub fn GdipCloneStringFormat(src: *mut c_void, dst: *mut *mut c_void) -> i32;
    pub fn GdipDeleteStringFormat(format: *mut c_void) -> i32;
    pub fn GdipSetStringFormatFlags(format: *mut c_void, flags: i32) -> i32;
    pub fn GdipSetStringFormatAlign(format: *mut c_void, align: i32) -> i32;
    pub fn GdipSetStringFormatLineAlign(format: *mut c_void, align: i32) -> i32;
    pub fn GdipSetStringFormatTrimming(format: *mut c_void, trimming: i32) -> i32;
    pub fn GdipSetTextRenderingHint(g: *mut c_void, hint: i32) -> i32;
    pub fn GdipSetCompositingMode(g: *mut c_void, mode: i32) -> i32;
    pub fn GdipDrawString(g: *mut c_void, string: *const u16, length: i32, font: *mut c_void, layoutRect: *const GpRectF, stringFormat: *mut c_void, brush: *mut c_void) -> i32;
    pub fn GdipMeasureString(g: *mut c_void, string: *const u16, length: i32, font: *mut c_void, layoutRect: *const GpRectF, stringFormat: *mut c_void, boundingBox: *mut GpRectF, codepointsFitted: *mut i32, linesFilled: *mut i32) -> i32;
    pub fn GdipCreateLineBrushFromRectWithAngle(rect: *const GpRectF, color1: u32, color2: u32, angle: f32, is_angle_scalable: i32, wrap_mode: i32, brush: *mut *mut c_void) -> i32;
    pub fn GdipDrawArc(g: *mut c_void, pen: *mut c_void, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    pub fn SetWindowRgn(hwnd: HWND, hrgn: *mut c_void, redraw: i32) -> i32;
}
#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    pub fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> *mut c_void;
    pub fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> *mut c_void;
    pub fn CreateEllipticRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> *mut c_void;
    pub fn CombineRgn(dst: *mut c_void, src1: *mut c_void, src2: *mut c_void, mode: i32) -> i32;
    pub fn GetObjectW(h: *mut c_void, cb: i32, pv: *mut c_void) -> i32;
}

pub fn copy_text_clipboard(hwnd: HWND, text: &str) -> bool {
    let w = wide(text);
    let bytes = w.len() * 2;
    unsafe {
        let hmem = GlobalAlloc(0x0002 /*GMEM_MOVEABLE*/, bytes);
        if hmem.is_null() {
            return false;
        }
        let ptr = GlobalLock(hmem);
        if ptr.is_null() {
            GlobalFree(hmem);
            return false;
        }
        std::ptr::copy_nonoverlapping(w.as_ptr() as *const u8, ptr as *mut u8, bytes);
        GlobalUnlock(hmem);
        let mut ok = false;
        let mut opened = false;
        for _ in 0..8 {
            if OpenClipboard(hwnd) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        if opened {
            EmptyClipboard();
            if !SetClipboardData(13 /*CF_UNICODETEXT*/, hmem).is_null() {
                ok = true; // 所有权移交给剪贴板
            }
            CloseClipboard();
        }
        if !ok {
            GlobalFree(hmem);
        }
        ok
    }
}

pub fn current_exe() -> String {
    unsafe {
        let mut buf: Vec<u16> = vec![0; 1024];
        let n = GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32);
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// 从 exe 自身资源加载应用图标（LR_SHARED 共享句柄无需 DestroyIcon），缺失时回退系统图标
pub unsafe fn app_icon(sm: bool) -> HICON {
    let inst = GetModuleHandleW(null_mut());
    let (cx, cy) = if sm {
        (GetSystemMetrics(SM_CXSMICON_APP), GetSystemMetrics(SM_CYSMICON_APP))
    } else {
        (GetSystemMetrics(SM_CXICON_APP), GetSystemMetrics(SM_CYICON_APP))
    };
    let h = LoadImageW(inst, APP_ICON_ID as *const u16, IMAGE_ICON, cx, cy, LR_SHARED) as HICON;
    if h.is_null() {
        LoadIconW(null_mut(), IDI_APPLICATION as *const u16)
    } else {
        h
    }
}


