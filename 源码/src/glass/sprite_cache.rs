//! 玻璃图层精灵池：把按原 GDI+ 代码预渲染好的 PArgb 像素块（透明底预乘 ARGB），用精确的预乘 SourceOver 公式
//! 直接贴回主画布 `u32` 像素缓冲，避免同一规格表面每帧重复做十几次 CPU 路径光栅化。
//! 贴图严格受当前 `gp_clip_set` 视口裁剪区与画布边界限制；缓存只在 `glass_draw_on` 主画布路径启用。

use core::ffi::c_void;
use core::ptr::null_mut;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;
use crate::glass::glass_target;
use crate::win32::{CreateCompatibleDC, DeleteDC, DeleteObject, GdipCreateBitmapFromScan0, GdipDeleteGraphics, GdipDisposeImage, GdipGetImageGraphicsContext, GdipSetCompositingMode, GdipSetSmoothingMode, GdipSetTextRenderingHint, HDC, HGDIOBJ, RECT, SelectObject};

struct FastHasher(u64);
impl Default for FastHasher { fn default() -> Self { Self(0xcbf2_9ce4_8422_2325) } }
impl Hasher for FastHasher {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, bytes: &[u8]) {
        let mut h = self.0;
        for &b in bytes { h ^= b as u64; h = h.wrapping_mul(0x0000_0100_0000_01B3); }
        self.0 = h;
    }
}
type SpriteMap<K> = HashMap<K, Rc<Sprite>, BuildHasherDefault<FastHasher>>;

pub struct Sprite {
    pub crop: (i32, i32, i32, i32),
    memdc: HDC,
    bmp: HGDIOBJ,
    old: HGDIOBJ,
    pub bits: *mut u32,
    pub pw: i32,
}

impl Drop for Sprite {
    fn drop(&mut self) {
        unsafe {
            if !self.memdc.is_null() {
                if !self.old.is_null() { SelectObject(self.memdc, self.old); }
                if !self.bmp.is_null() { DeleteObject(self.bmp); }
                DeleteDC(self.memdc);
            }
        }
    }
}

thread_local! {
    static CLIP: RefCell<Option<(i32, i32, i32, i32)>> = const { RefCell::new(None) };
    static SURF_POOL: RefCell<SpriteMap<SurfaceKey>> = RefCell::new(SpriteMap::default());
    static POOL_PIXELS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn current_clip() -> Option<(i32, i32, i32, i32)> {
    CLIP.with(|c| *c.borrow())
}

/// 同步 GDI+ 视口裁剪（由 `gp_clip_set` / `gp_clip_reset` 调用）。
pub fn set_surface_clip(rc: Option<&RECT>) {
    CLIP.with(|c| *c.borrow_mut() = rc.map(|r| (r.left, r.top, r.right, r.bottom)));
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SurfaceKey {
    pub lx: u32, pub ly: u32, pub w: u32, pub h: u32, pub r: u32,
    pub fill: u32, pub border: Option<u32>, pub kind: u8, pub fa: Option<u8>,
    pub dark: bool, pub op: u32, pub accent: u32,
}

#[allow(clippy::too_many_arguments)]
pub fn surface_key_hashable(
    x0: f32, y0: f32, w0: f32, h0: f32, r: f32,
    fill: u32, border: Option<u32>, kind: u8, fa: Option<u8>,
    dark: bool, op: u32, accent: u32,
) -> (SurfaceKey, i32, i32, i32, i32) {
    let pad = ((r * 0.35).ceil() as i32).clamp(8, 28) + 6;
    let ox = x0.floor() as i32 - pad;
    let oy = y0.floor() as i32 - pad;
    let pw = (x0 + w0).ceil() as i32 - ox + pad;
    let ph = (y0 + h0).ceil() as i32 - oy + pad;
    let key = SurfaceKey {
        lx: (x0 - ox as f32).to_bits(), ly: (y0 - oy as f32).to_bits(),
        w: w0.to_bits(), h: h0.to_bits(), r: r.to_bits(),
        fill, border, kind, fa, dark, op, accent,
    };
    (key, ox, oy, pw, ph)
}

/// 画布目标有效即可缓存（玻璃与不透明主窗都已统一到 PArgb 画布）。
pub fn surface_cache_active() -> bool {
    let (bits, w, h) = glass_target();
    !bits.is_null() && w > 0 && h > 0
}

/// 命中返回精灵句柄；未命中时用 `build` 在给定 `GpGraphics` 与局部坐标下按原函数绘制一次并入库。
pub fn get_or_build_surface<F: FnOnce(*mut c_void)>(key: SurfaceKey, pw: i32, ph: i32, build: F) -> Option<Rc<Sprite>> {
    if pw <= 0 || ph <= 0 || pw * ph > 500_000 { return None; }
    if let Some(hit) = SURF_POOL.with(|m| m.borrow().get(&key).cloned()) { return Some(hit); }
    let sp = sprite_build_raw(pw, ph, build)?;
    SURF_POOL.with(|m| {
        let mut map = m.borrow_mut();
        let cur_px = POOL_PIXELS.with(|c| c.get());
        if map.len() >= 900 || cur_px + (pw * ph) as usize > 9_000_000 {
            map.clear();
            POOL_PIXELS.with(|c| c.set(0));
        }
        POOL_PIXELS.with(|c| c.set(c.get() + (pw * ph) as usize));
        map.insert(key, sp.clone());
    });
    Some(sp)
}

pub fn sprite_build_raw<F: FnOnce(*mut c_void)>(pw: i32, ph: i32, build: F) -> Option<Rc<Sprite>> {
    unsafe {
        let memdc = CreateCompatibleDC(null_mut());
        if memdc.is_null() { return None; }
        let bmi = super::raw::Bmi {
            hdr: super::raw::Bih {
                size: std::mem::size_of::<super::raw::Bih>() as u32,
                w: pw, h: -ph, planes: 1, bpp: 32, comp: 0, size_img: 0,
                xppm: 0, yppm: 0, clr_used: 0, clr_imp: 0,
            },
            colors: [0],
        };
        let mut ptr: *mut c_void = null_mut();
        let bmp = super::raw::CreateDIBSection(memdc, &bmi, 0, &mut ptr, null_mut(), 0);
        if bmp.is_null() || ptr.is_null() {
            DeleteDC(memdc);
            return None;
        }
        let bits = ptr as *mut u32;
        let old = SelectObject(memdc, bmp);
        let mut gpb: *mut c_void = null_mut();
        let mut gpg: *mut c_void = null_mut();
        if GdipCreateBitmapFromScan0(pw, ph, pw * 4, 0x000E200B, bits, &mut gpb) != 0 || gpb.is_null()
            || GdipGetImageGraphicsContext(gpb, &mut gpg) != 0 || gpg.is_null() {
            if !gpg.is_null() { GdipDeleteGraphics(gpg); }
            if !gpb.is_null() { GdipDisposeImage(gpb); }
            SelectObject(memdc, old); DeleteObject(bmp); DeleteDC(memdc);
            return None;
        }
        GdipSetSmoothingMode(gpg, 4);
        GdipSetTextRenderingHint(gpg, 3);
        GdipSetCompositingMode(gpg, 0);
        build(gpg);
        GdipDeleteGraphics(gpg);
        GdipDisposeImage(gpb);
        let crop = super::rect_fill::scan_alpha_bbox(bits, pw, ph).unwrap_or((0, 0, 0, 0));
        Some(Rc::new(Sprite { crop, memdc, bmp, old, bits, pw }))
    }
}

#[inline]
fn div255(x: u32) -> u32 {
    let t = x + 128;
    (t + (t >> 8)) >> 8
}

#[inline(always)]
fn blend_px_scalar(src: u32, dst: u32) -> u32 {
    let sa = src >> 24;
    if sa == 0 { return dst; }
    if sa == 255 { return src; }
    let inv = 255 - sa;
    let b = ((src & 0xFF) + div255((dst & 0xFF) * inv)).min(255);
    let g = (((src >> 8) & 0xFF) + div255(((dst >> 8) & 0xFF) * inv)).min(255);
    let r = (((src >> 16) & 0xFF) + div255(((dst >> 16) & 0xFF) * inv)).min(255);
    let a = sa + div255(((dst >> 24) & 0xFF) * inv);
    b | (g << 8) | (r << 16) | (a << 24)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn blend_avx2(src: std::arch::x86_64::__m256i, dst: std::arch::x86_64::__m256i) -> std::arch::x86_64::__m256i {
    use std::arch::x86_64::*;
    let m255 = _mm256_set1_epi32(255);
    let m128 = _mm256_set1_epi32(128);
    let sa = _mm256_srli_epi32(src, 24);
    let inv = _mm256_sub_epi32(m255, sa);
    // 任一位为 0（全透明）或 sa==255（全不透明）走掩码直通，无分支：
    let blend_chan = |sh: u32| -> __m256i {
        let sh_amt = std::arch::x86_64::_mm_cvtsi32_si128(sh as i32);
        let sc = _mm256_and_si256(_mm256_srl_epi32(src, sh_amt), m255);
        let dc = _mm256_and_si256(_mm256_srl_epi32(dst, sh_amt), m255);
        let prod = _mm256_mullo_epi32(dc, inv);
        let t = _mm256_add_epi32(prod, m128);
        let dv = _mm256_srli_epi32(_mm256_add_epi32(t, _mm256_srli_epi32(t, 8)), 8);
        _mm256_min_epu32(_mm256_add_epi32(sc, dv), m255)
    };
    let b = blend_chan(0);
    let g = blend_chan(8);
    let r = blend_chan(16);
    let a = _mm256_add_epi32(sa, {
        let dc = _mm256_srli_epi32(dst, 24);
        let prod = _mm256_mullo_epi32(dc, inv);
        let t = _mm256_add_epi32(prod, m128);
        _mm256_srli_epi32(_mm256_add_epi32(t, _mm256_srli_epi32(t, 8)), 8)
    });
    _mm256_or_si256(_mm256_or_si256(b, _mm256_slli_epi32(g, 8)), _mm256_or_si256(_mm256_slli_epi32(r, 16), _mm256_slli_epi32(a, 24)))
}

pub fn blit_sprite(sp: &Sprite, ox: i32, oy: i32) {
    let (dst, dw, dh) = glass_target();
    if dst.is_null() || dw <= 0 || dh <= 0 { return; }
    let (cx0, cy0, cw, ch) = sp.crop;
    if cw <= 0 || ch <= 0 { return; }
    let (xbase, ybase) = (ox + cx0, oy + cy0);
    let mut x0 = xbase.max(0);
    let mut y0 = ybase.max(0);
    let mut x1 = (xbase + cw).min(dw);
    let mut y1 = (ybase + ch).min(dh);
    let clip_val: Option<(i32, i32, i32, i32)> = CLIP.with(|c| *c.borrow());
    if let Some((cl, ct, cr, cb)) = clip_val {
        x0 = x0.max(cl); y0 = y0.max(ct); x1 = x1.min(cr); y1 = y1.min(cb);
    }
    if x1 <= x0 || y1 <= y0 { return; }
    unsafe {
        if std::arch::is_x86_feature_detected!("avx2") {
            blit_rows_avx2(sp.bits.add(cy0 as usize * sp.pw as usize + cx0 as usize), dst, dw, x0, y0, x1, y1, sp.pw, xbase, ybase);
        } else {
            for y in y0..y1 {
                let srow = sp.bits.add(cy0 as usize * sp.pw as usize + cx0 as usize + ((y - ybase) as usize) * sp.pw as usize);
                let drow = dst.add((y as usize) * dw as usize);
                for x in x0..x1 {
                    let s = *srow.add((x - xbase) as usize);
                    let d = drow.add(x as usize);
                    *d = blend_px_scalar(s, *d);
                }
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[allow(clippy::too_many_arguments)]
unsafe fn blit_rows_avx2(sbase: *const u32, dbase: *mut u32, dw: i32, x0: i32, y0: i32, x1: i32, y1: i32, pw: i32, ox: i32, oy: i32) {
    use std::arch::x86_64::*;
    for y in y0..y1 {
        let srow = sbase.add(((y - oy) as usize) * pw as usize);
        let drow = dbase.add((y as usize) * dw as usize);
        let mut x = x0;
        while x + 8 <= x1 {
            let sv = _mm256_loadu_si256(srow.add((x - ox) as usize) as *const __m256i);
            let dv = _mm256_loadu_si256(drow.add(x as usize) as *const __m256i);
            _mm256_storeu_si256(drow.add(x as usize) as *mut __m256i, blend_avx2(sv, dv));
            x += 8;
        }
        while x < x1 {
            let d = drow.add(x as usize);
            *d = blend_px_scalar(*srow.add((x - ox) as usize), *d);
            x += 1;
        }
    }
}
pub fn clear_surface_sprite_cache() {
    SURF_POOL.with(|m| m.borrow_mut().clear());
    POOL_PIXELS.with(|c| c.set(0));
}
