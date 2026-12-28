use core::ptr::null_mut;
use crate::win32::{BitBlt, CreateCompatibleDC, DeleteDC, DeleteObject, HDC, HGDIOBJ, SelectObject};
use super::raw;

/// 单窗口 ARGB 画布（32bpp 预乘 alpha，自上而下 DIB）。
/// 仅由 UI 线程在 WM_PAINT 内使用；供 draw_ui 作为后台缓冲并 BitBlt 到窗口。
pub struct GlassCache {
    memdc: HDC,
    bmp: HGDIOBJ,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
    fresh: bool,
}

impl GlassCache {
    pub fn new() -> Self {
        Self { memdc: null_mut(), bmp: null_mut(), old: null_mut(), bits: null_mut(), w: 0, h: 0, fresh: false }
    }

    unsafe fn release(&mut self) {
        if !self.memdc.is_null() {
            if !self.old.is_null() { SelectObject(self.memdc, self.old); self.old = null_mut(); }
            if !self.bmp.is_null() { DeleteObject(self.bmp); self.bmp = null_mut(); }
            if !self.bits.is_null() { self.bits = null_mut(); }
            DeleteDC(self.memdc);
            self.memdc = null_mut();
        }
        self.w = 0;
        self.h = 0;
        self.fresh = false;
    }

    /// 确保画布尺寸为 w×h；尺寸变化时重建并清零。返回是否可用。
    pub fn ensure(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 { return false; }
        if self.w == w && self.h == h && !self.memdc.is_null() && !self.bits.is_null() {
            return true;
        }
        unsafe {
            self.release();
            let memdc = CreateCompatibleDC(null_mut());
            if memdc.is_null() { return false; }
            let bmi = raw::Bmi {
                hdr: raw::Bih {
                    size: std::mem::size_of::<raw::Bih>() as u32,
                    w, h: -h, // 负高度 = 自上而下，行序与窗口客户区一致
                    planes: 1, bpp: 32, comp: 0, size_img: 0,
                    xppm: 0, yppm: 0, clr_used: 0, clr_imp: 0,
                },
                colors: [0],
            };
            let mut ptr: *mut core::ffi::c_void = null_mut();
            let bmp = raw::CreateDIBSection(memdc, &bmi, 0, &mut ptr, null_mut(), 0);
            if bmp.is_null() || ptr.is_null() {
                DeleteDC(memdc);
                return false;
            }
            let bits = ptr as *mut u32;
            let old = SelectObject(memdc, bmp);
            self.memdc = memdc;
            self.bmp = bmp;
            self.old = old;
            self.bits = bits;
            self.w = w;
            self.h = h;
            // 新画布初始透明；随后的整窗绘制会把背景/面板/文字按预乘 alpha 写入。
            // 注意 bits 是 *mut u32，write_bytes 的计数单位是 u32 元素而不是字节。
            std::ptr::write_bytes(bits, 0, (w as usize) * (h as usize));
            self.fresh = true;
            true
        }
    }

    /// 本帧画布是否刚创建（调用方可强制整窗重绘，避免首次只画局部留下透明区域）。
    pub fn take_fresh(&mut self) -> bool {
        let f = self.fresh;
        self.fresh = false;
        f
    }

    /// 隐藏到托盘/最小化时释放整窗 DIB 画布，收回几十 MB 级可重分配缓冲；下次 WM_PAINT 会按需重建。
    pub fn release_canvas(&mut self) {
        unsafe { self.release(); }
    }

    #[inline]
    pub fn hdc(&self) -> HDC { self.memdc }

    #[inline]
    pub fn bits(&self) -> *mut u32 { self.bits }

    #[inline]
    pub fn w(&self) -> i32 { self.w }

    #[inline]
    pub fn h(&self) -> i32 { self.h }

    /// 清空指定矩形为透明（0）。每次只重绘脏矩形时先清掉旧像素，保证半透明背景叠一次而不是越叠越实。
    pub fn clear_rect(&mut self, l: i32, t: i32, r: i32, b: i32) {
        if self.bits.is_null() || self.w <= 0 || self.h <= 0 { return; }
        let l = l.clamp(0, self.w);
        let t = t.clamp(0, self.h);
        let r = r.clamp(l, self.w);
        let b = b.clamp(t, self.h);
        if r <= l || b <= t { return; }
        let row_elems = (r - l) as usize;
        for y in t..b {
            unsafe {
                // bits 是 *mut u32：计数单位是 u32 元素（每行 r-l 个），不要写成字节数
                std::ptr::write_bytes(self.bits.add((y as usize) * (self.w as usize) + (l as usize)), 0, row_elems);
            }
        }
    }

    /// 把画布内指定矩形贴到窗口 DC。
    /// 注意：非分层普通 GDI 窗口的重定向表面 alpha 恒由 DWM 按不透明处理（玻璃通透由底色与卡片对比层次承担），
    /// 必须用 BitBlt 整块覆盖；不能用 AlphaBlend——半透明底色叠在旧帧上会无限累积残影与重影。
    pub fn upload(&self, hdc: HDC, l: i32, t: i32, r: i32, b: i32) {
        if self.memdc.is_null() || r <= l || b <= t { return; }
        unsafe {
            raw::GdiFlush();
            BitBlt(hdc, l, t, r - l, b - t, self.memdc, l, t, 0x00CC0020 /* SRCCOPY */);
        }
    }
}

impl Default for GlassCache {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for GlassCache {
    fn drop(&mut self) {
        unsafe { self.release(); }
    }
}
