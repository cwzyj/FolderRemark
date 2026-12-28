#![allow(clippy::missing_safety_doc)] // FFI/Windows 指针入口，调用前提由调用约定与函数注释约束
use core::ffi::c_void;
use core::ptr::{null, null_mut};
use crate::consts::{SW_HIDE, WS_POPUP};
use crate::hover_cone::ConePoint;
use crate::win32::{CreateCompatibleDC, CreateWindowExW, DeleteDC, DeleteObject, DestroyWindow, GetDC, GetModuleHandleW, HDC, HGDIOBJ, HWND, RegisterClassExW, ReleaseDC, SelectObject, ShowWindow, wide};
use super::state::{cone_layer_proc, raw};

pub struct ConeLayer {
    pub hwnd: HWND,
    pub memdc: HDC,
    pub bmp: HGDIOBJ,
    pub old_bmp: HGDIOBJ,
    pub bits: *mut u32,
    pub bw: i32,
    pub bh: i32,
    last_pts: (ConePoint, ConePoint, ConePoint),
    visible: bool,
}

impl ConeLayer {
    pub fn new() -> Self {
        Self {
            hwnd: null_mut(), memdc: null_mut(), bmp: null_mut(), old_bmp: null_mut(), bits: null_mut(),
            bw: 0, bh: 0, last_pts: ((i32::MIN, i32::MIN), (0, 0), (0, 0)), visible: false,
        }
    }

    unsafe fn ensure_window(&mut self) {
        if !self.hwnd.is_null() {
            return;
        }
        let cls = wide("FolderRemarkConeLayer");
        let wc2 = crate::win32::WNDCLASSEXW {
            cb_size: std::mem::size_of::<crate::win32::WNDCLASSEXW>() as u32,
            style: 0,
            wnd_proc: cone_layer_proc as *const () as usize,
            cls_extra: 0, wnd_extra: 0,
            inst: GetModuleHandleW(null_mut()),
            icon: null_mut(), cursor: null_mut(), background: null_mut(),
            menu_name: null(), class_name: cls.as_ptr(), icon_sm: null_mut(),
        };
        RegisterClassExW(&wc2);
        // WS_EX_LAYERED(0x80000) | WS_EX_TRANSPARENT(0x20) | WS_EX_NOACTIVATE(0x08000000) | WS_EX_TOOLWINDOW(0x80)
        let ex = 0x0008_0000u32 | 0x20 | 0x0800_0000 | 0x80;
        self.hwnd = CreateWindowExW(ex, cls.as_ptr(), cls.as_ptr(), WS_POPUP, -32000, -32000, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null_mut()), null_mut());
    }

    pub unsafe fn hide(&mut self) {
        if !self.hwnd.is_null() && self.visible {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.visible = false;
        self.last_pts = ((i32::MIN, i32::MIN), (0, 0), (0, 0));
    }

    /// 绘制三角形 (a=鼠标刚才位置, b/c=近侧边两角)。坐标未变化时零绘制开销。
    pub unsafe fn draw(&mut self, a: ConePoint, b: ConePoint, c: ConePoint, dark: bool) {
        self.ensure_window();
        if self.hwnd.is_null() {
            return;
        }
        if self.visible && self.last_pts == (a, b, c) {
            return;
        }
        let min_x = a.0.min(b.0.min(c.0)) - 6;
        let min_y = a.1.min(b.1.min(c.1)) - 6;
        let max_x = a.0.max(b.0.max(c.0)) + 6;
        let max_y = a.1.max(b.1.max(c.1)) + 6;
        let bw = (max_x - min_x).max(4);
        let bh = (max_y - min_y).max(4);

        let need_realloc = self.memdc.is_null() || self.bw != bw || self.bh != bh || self.bits.is_null();
        if need_realloc {
            if !self.bmp.is_null() {
                if !self.old_bmp.is_null() { SelectObject(self.memdc, self.old_bmp); }
                DeleteObject(self.bmp);
                self.bmp = null_mut(); self.old_bmp = null_mut();
            }
            if self.memdc.is_null() {
                let scr = GetDC(null_mut());
                self.memdc = CreateCompatibleDC(scr);
                ReleaseDC(null_mut(), scr);
            }
            let bmi = raw::Bmi {
                hdr: raw::Bih { size: 40, w: bw, h: -bh, planes: 1, bpp: 32, comp: 0, size_img: (bw * bh * 4) as u32, xppm: 0, yppm: 0, clr_used: 0, clr_imp: 0 },
                colors: [0],
            };
            let mut bits_raw: *mut c_void = null_mut();
            let bmp = raw::CreateDIBSection(self.memdc, &bmi, 0, &mut bits_raw, null_mut(), 0);
            if bmp.is_null() || bits_raw.is_null() {
                return;
            }
            self.old_bmp = SelectObject(self.memdc, bmp);
            self.bmp = bmp;
            self.bits = bits_raw as *mut u32;
            self.bw = bw;
            self.bh = bh;
        }

        // 清透明（目标像素缓冲常驻，先整体清零保证每次图形干净）
        let count = (bw * bh) as usize;
        for i in 0..count { *self.bits.add(i) = 0; }

        let pa = premul_argb(0x5E, 0x6A, 0xD2, if dark { 54 } else { 38 });
        let pb = premul_argb(0x5E, 0x6A, 0xD2, if dark { 175 } else { 135 });
        let padot = premul_argb(0x5E, 0x6A, 0xD2, 220);

        // 扫描线填充内部（f64 子像素采样中心）
        let tri = [(a.0 as f64 - min_x as f64, a.1 as f64 - min_y as f64),
                   (b.0 as f64 - min_x as f64, b.1 as f64 - min_y as f64),
                   (c.0 as f64 - min_x as f64, c.1 as f64 - min_y as f64)];
        for y in 0..bh {
            let yc = y as f64 + 0.5;
            let mut xs: Vec<f64> = Vec::with_capacity(2);
            for i in 0..3 {
                let (x1, y1) = tri[i];
                let (x2, y2) = tri[(i + 1) % 3];
                if (y1 <= yc && y2 > yc) || (y2 <= yc && y1 > yc) {
                    xs.push(x1 + (yc - y1) * (x2 - x1) / (y2 - y1));
                }
            }
            if xs.len() == 2 {
                let x0 = (xs[0].min(xs[1]) - 0.5).ceil().max(0.0) as i32;
                let x1 = (xs[0].max(xs[1]) - 0.5).floor().min(bw as f64 - 1.0) as i32;
                if x1 >= x0 {
                    let row = (y * bw) as isize;
                    for x in x0..=x1 {
                        *self.bits.offset(row + x as isize) = pa;
                    }
                }
            }
        }

        // 边框（2px 抗感细线，采样圆盘叠加）
        self.paint_line(a, b, min_x, min_y, pb, 1.15);
        self.paint_line(b, c, min_x, min_y, pb, 1.15);
        self.paint_line(c, a, min_x, min_y, pb, 1.15);
        // 起点（鼠标刚才的位置）小圆点
        self.paint_dot(a, min_x, min_y, 3.2, padot);

        let blend = raw::BlendFn { op: 0, flags: 0, alpha: 255, fmt: 1 }; // AC_SRC_OVER + AC_SRC_ALPHA
        let dst = raw::WinPoint { x: min_x, y: min_y };
        let size = raw::WinSize { cx: bw, cy: bh };
        let src = raw::WinPoint { x: 0, y: 0 };
        let scr = GetDC(null_mut());
        raw::UpdateLayeredWindow(self.hwnd, scr, &dst, &size, self.memdc, &src, 0, &blend, 0x02);
        ReleaseDC(null_mut(), scr);
        if !self.visible {
            ShowWindow(self.hwnd, 4); // SW_SHOWNOACTIVATE
        }
        self.visible = true;
        self.last_pts = (a, b, c);
    }

    unsafe fn paint_line(&mut self, p1: ConePoint, p2: ConePoint, ox: i32, oy: i32, col: u32, rad: f64) {
        let dx = (p2.0 - p1.0).abs();
        let dy = (p2.1 - p1.1).abs();
        let steps = dx.max(dy).max(1);
        let r = rad.ceil() as i32;
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let fx = p1.0 as f64 + (p2.0 - p1.0) as f64 * t - ox as f64;
            let fy = p1.1 as f64 + (p2.1 - p1.1) as f64 * t - oy as f64;
            let cx = fx.round() as i32;
            let cy = fy.round() as i32;
            for yy in (cy - r)..=(cy + r) {
                if yy < 0 || yy >= self.bh { continue; }
                for xx in (cx - r)..=(cx + r) {
                    if xx < 0 || xx >= self.bw { continue; }
                    let ddx = xx as f64 + 0.5 - fx;
                    let ddy = yy as f64 + 0.5 - fy;
                    if ddx * ddx + ddy * ddy <= rad * rad {
                        *self.bits.offset((yy * self.bw + xx) as isize) = col;
                    }
                }
            }
        }
    }

    unsafe fn paint_dot(&mut self, p: ConePoint, ox: i32, oy: i32, rad: f64, col: u32) {
        let cx = p.0 - ox;
        let cy = p.1 - oy;
        let r = rad.ceil() as i32;
        for yy in (cy - r)..=(cy + r) {
            if yy < 0 || yy >= self.bh { continue; }
            for xx in (cx - r)..=(cx + r) {
                if xx < 0 || xx >= self.bw { continue; }
                let ddx = xx - cx;
                let ddy = yy - cy;
                if (ddx * ddx + ddy * ddy) as f64 <= rad * rad {
                    *self.bits.offset((yy * self.bw + xx) as isize) = col;
                }
            }
        }
    }
}

impl Default for ConeLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ConeLayer {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() { DestroyWindow(self.hwnd); }
            if !self.bmp.is_null() {
                if !self.old_bmp.is_null() && !self.memdc.is_null() { SelectObject(self.memdc, self.old_bmp); }
                DeleteObject(self.bmp);
            }
            if !self.memdc.is_null() { DeleteDC(self.memdc); }
        }
    }
}

#[inline]
pub fn premul_argb(r: u32, g: u32, b: u32, a: u32) -> u32 {
    // 小端内存 [B, G, R, A] -> u32 = A<<24 | R<<16 | G<<8 | B，且 RGB 需预乘 Alpha
    let rp = (r * a + 127) / 255;
    let gp = (g * a + 127) / 255;
    let bp = (b * a + 127) / 255;
    (a << 24) | (rp << 16) | (gp << 8) | bp
}
