//! 圆形扩散换肤的低层缓冲：32bpp 自上而下 DIB 旧帧快照 / 合成目标表面，
//! 以及屏幕抓取与整块 BitBlt 提交（逐行圆内/圆外与环带光效合成在 `reveal_ring.rs`）。

use core::ffi::c_void;
use core::ptr::null_mut;
use crate::win32::{BitBlt, GetDC, HDC, HGDIOBJ, HWND, ReleaseDC};

mod raw {
    use core::ffi::c_void;
    #[link(name = "gdi32", kind = "raw-dylib")]
    extern "system" {
        pub fn CreateDIBSection(hdc: *mut c_void, bmi: *const Bmi, usage: u32, bits: *mut *mut c_void, hsec: *mut c_void, offset: u32) -> *mut c_void;
        pub fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        pub fn DeleteDC(hdc: *mut c_void) -> i32;
        pub fn DeleteObject(obj: *mut c_void) -> i32;
        pub fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
        pub fn GdiFlush() -> i32;
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Bih {
        pub size: u32, pub w: i32, pub h: i32, pub planes: u16, pub bpp: u16,
        pub comp: u32, pub size_img: u32, pub xppm: i32, pub yppm: i32, pub clr_used: u32, pub clr_imp: u32,
    }
    #[repr(C)]
    pub struct Bmi { pub hdr: Bih, pub colors: [u32; 1] }
}

pub(super) const SRCCOPY: u32 = 0x00CC_0020;

/// 一块可复用的 32bpp top-down DIB（w×h 变化时原地重建，隐藏/结束动画时释放）。
pub(super) struct RevealSurface {
    pub dc: HDC,
    pub bmp: HGDIOBJ,
    pub old: HGDIOBJ,
    pub bits: *mut u32,
    pub w: i32,
    pub h: i32,
}

impl RevealSurface {
    pub fn new() -> Self {
        Self { dc: null_mut(), bmp: null_mut(), old: null_mut(), bits: null_mut(), w: 0, h: 0 }
    }

    #[inline]
    pub fn matches(&self, w: i32, h: i32) -> bool {
        !self.dc.is_null() && !self.bits.is_null() && self.w == w && self.h == h
    }

    pub fn release(&mut self) {
        unsafe {
            if !self.dc.is_null() {
                if !self.old.is_null() { raw::SelectObject(self.dc, self.old); self.old = null_mut(); }
                if !self.bmp.is_null() { raw::DeleteObject(self.bmp); self.bmp = null_mut(); }
                raw::DeleteDC(self.dc);
                self.dc = null_mut();
            }
        }
        self.bits = null_mut();
        self.w = 0;
        self.h = 0;
    }

    pub fn ensure(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 { return false; }
        if self.matches(w, h) { return true; }
        self.release();
        unsafe {
            let dc = raw::CreateCompatibleDC(null_mut());
            if dc.is_null() { return false; }
            let bmi = raw::Bmi {
                hdr: raw::Bih {
                    size: std::mem::size_of::<raw::Bih>() as u32,
                    w, h: -h, planes: 1, bpp: 32, comp: 0, size_img: 0,
                    xppm: 0, yppm: 0, clr_used: 0, clr_imp: 0,
                },
                colors: [0],
            };
            let mut ptr: *mut c_void = null_mut();
            let bmp = raw::CreateDIBSection(dc, &bmi, 0, &mut ptr, null_mut(), 0);
            if bmp.is_null() || ptr.is_null() {
                if !bmp.is_null() { raw::DeleteObject(bmp); }
                raw::DeleteDC(dc);
                return false;
            }
            let old = raw::SelectObject(dc, bmp);
            self.dc = dc;
            self.bmp = bmp;
            self.old = old;
            self.bits = ptr as *mut u32;
            self.w = w;
            self.h = h;
            true
        }
    }

    /// 逐行拷贝预乘 ARGB 画布（玻璃画布行宽可能大于可见宽 w）。
    pub fn copy_rows(&mut self, src: *const u32, src_stride: usize, w: i32, h: i32) -> bool {
        if src.is_null() || !self.matches(w, h) { return false; }
        unsafe {
            for y in 0..h as usize {
                std::ptr::copy_nonoverlapping(src.add(y * src_stride), self.bits.add(y * w as usize), w as usize);
            }
        }
        true
    }

    /// 从屏幕 DC 的 (sx,sy) 抓取 w×h 的已合成画面（含 Acrylic 背景与顶层搜索 EDIT），alpha 置 255。
    pub fn copy_from_screen_opaque(&mut self, sx: i32, sy: i32, w: i32, h: i32) -> bool {
        if !self.matches(w, h) { return false; }
        let sdc = unsafe { GetDC(null_mut()) };
        if sdc.is_null() { return false; }
        let ok = unsafe { BitBlt(self.dc, 0, 0, w, h, sdc, sx, sy, SRCCOPY) };
        unsafe { ReleaseDC(null_mut(), sdc); }
        if ok == 0 { return false; }
        self.fill_alpha_rect(0, 0, w, h);
        true
    }

    /// 把整块或子矩形 alpha 置为 255（屏幕/兼容位图 BitBlt 后 alpha 字节不可信）。
    pub fn fill_alpha_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if self.bits.is_null() { return; }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w);
        let y1 = (y + h).min(self.h);
        if x1 <= x0 || y1 <= y0 { return; }
        for yy in y0..y1 {
            unsafe {
                let row = self.bits.add(yy as usize * self.w as usize);
                for xx in x0..x1 { *row.add(xx as usize) |= 0xFF00_0000; }
            }
        }
    }

    /// 直接提交到窗口 DC，并在帧尾做一次 GdiFlush 提交（不等 DWM vsync）。
    pub fn present(&self, dst: HDC) -> bool {
        if dst.is_null() || self.dc.is_null() { return false; }
        let ok = unsafe { BitBlt(dst, 0, 0, self.w, self.h, self.dc, 0, 0, SRCCOPY) };
        if ok == 0 { return false; }
        unsafe { raw::GdiFlush(); }
        true
    }

    /// 把不透明旧快照先贴到主窗表面：随后切 DWM tint/深色属性时，旧像素挡住新背景，避免首帧绘制前闪一下。
    pub fn present_window(&self, hwnd: HWND) -> bool {
        if hwnd.is_null() || self.dc.is_null() { return false; }
        let hdc = unsafe { GetDC(hwnd) };
        if hdc.is_null() { return false; }
        let ok = self.present(hdc);
        unsafe { ReleaseDC(hwnd, hdc); }
        ok
    }
}

impl Default for RevealSurface {
    fn default() -> Self { Self::new() }
}

impl Drop for RevealSurface {
    fn drop(&mut self) { self.release(); }
}