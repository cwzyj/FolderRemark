//! 与主玻璃画布同尺寸同原点的共享临时 PArgb 画布：用于文字贴片等需要原坐标绘制的缓存构建。
//!
//! 全局仅一个实例（惰性创建），换分辨率时自动重建，最小化/隐藏时通过清理函数整体释放 GDI/GDI+ 句柄。

use core::ffi::c_void;
use core::ptr::null_mut;
use crate::win32::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GdipCreateBitmapFromScan0, GdipDeleteGraphics,
    GdipDisposeImage, GdipGetImageGraphicsContext, HDC, HGDIOBJ, SelectObject,
};

mod raw {
    use core::ffi::c_void;
    #[link(name = "gdi32", kind = "raw-dylib")]
    extern "system" {
        pub fn CreateDIBSection(hdc: *mut c_void, bmi: *const Bmi, usage: u32, bits: *mut *mut c_void, hsec: *mut c_void, offset: u32) -> *mut c_void;
        pub fn GdiFlush() -> i32;
    }
    #[link(name = "gdiplus", kind = "raw-dylib")]
    extern "system" {
        pub fn GdipFlush(g: *mut c_void, intention: i32) -> i32;
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Bih {
        pub size: u32, pub w: i32, pub h: i32, pub planes: u16, pub bpp: u16,
        pub comp: u32, pub size_img: u32, pub xppm: i32, pub yppm: i32, pub clr_used: u32, pub clr_imp: u32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Bmi { pub hdr: Bih, pub colors: [u32; 1] }
}

pub struct Scratch {
    bmp: HGDIOBJ, old: HGDIOBJ, memdc: HDC, gpb: *mut c_void, pub gpg: *mut c_void,
    pub bits: *mut u32, pub dw: i32, pub dh: i32,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        unsafe {
            if !self.gpg.is_null() { GdipDeleteGraphics(self.gpg); }
            if !self.gpb.is_null() { GdipDisposeImage(self.gpb); }
            if !self.memdc.is_null() {
                if !self.old.is_null() { SelectObject(self.memdc, self.old); }
                if !self.bmp.is_null() { DeleteObject(self.bmp); }
                DeleteDC(self.memdc);
            }
        }
    }
}

pub fn create_scratch(dw: i32, dh: i32) -> Option<Scratch> {
    unsafe {
        let memdc = CreateCompatibleDC(null_mut());
        if memdc.is_null() { return None; }
        let bmi = raw::Bmi {
            hdr: raw::Bih {
                size: std::mem::size_of::<raw::Bih>() as u32, w: dw, h: -dh, planes: 1, bpp: 32,
                comp: 0, size_img: 0, xppm: 0, yppm: 0, clr_used: 0, clr_imp: 0,
            },
            colors: [0],
        };
        let mut ptr: *mut c_void = null_mut();
        let bmp = raw::CreateDIBSection(memdc, &bmi, 0, &mut ptr, null_mut(), 0);
        if bmp.is_null() || ptr.is_null() { DeleteDC(memdc); return None; }
        let old = SelectObject(memdc, bmp);
        let bits = ptr as *mut u32;
        let mut gpb: *mut c_void = null_mut();
        let mut gpg: *mut c_void = null_mut();
        let ok = GdipCreateBitmapFromScan0(dw, dh, dw * 4, 0x000E200B, bits, &mut gpb) == 0 && !gpb.is_null()
            && GdipGetImageGraphicsContext(gpb, &mut gpg) == 0 && !gpg.is_null();
        if !ok {
            if !gpg.is_null() { GdipDeleteGraphics(gpg); }
            if !gpb.is_null() { GdipDisposeImage(gpb); }
            SelectObject(memdc, old); DeleteObject(bmp); DeleteDC(memdc);
            return None;
        }
        Some(Scratch { bmp, old, memdc, gpb, gpg, bits, dw, dh })
    }
}

pub fn flush_scratch(sc: &Scratch) {
    unsafe { raw::GdipFlush(sc.gpg, 0); raw::GdiFlush(); }
}
