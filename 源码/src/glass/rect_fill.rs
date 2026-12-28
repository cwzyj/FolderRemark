//! 主 PArgb 画布上的整数对齐纯色矩形快速填充。
//!
//! 玻璃画布按逐像素 alpha 与 DWM Acrylic 合成，因此所有整窗背景与实心矩形必须满覆盖到边界：
//! 早期为复刻 GDI+ 左/上边缘半覆盖而在顶行/左列写半 alpha，会让顶边/左边透出更多系统背景，
//! 在深色玻璃下表现为一条比正文更亮的细白边（以及圆角交界毛边）；这里统一改为边界满覆盖。

use crate::glass::glass_target;
use super::sprite_cache::current_clip;

#[inline(always)]
fn div255(x: u32) -> u32 { let t = x + 128; (t + (t >> 8)) >> 8 }

#[inline(always)]
fn blend_const(d: u32, s: u32, inv: u32) -> u32 {
    if inv == 0 { return s; }
    let b = ((s & 0xFF) + div255((d & 0xFF) * inv)).min(255);
    let g = (((s >> 8) & 0xFF) + div255(((d >> 8) & 0xFF) * inv)).min(255);
    let r = (((s >> 16) & 0xFF) + div255(((d >> 16) & 0xFF) * inv)).min(255);
    let a = (s >> 24) + div255((d >> 24) * inv);
    b | (g << 8) | (r << 16) | (a << 24)
}

pub fn fill_rect_solid_fast(x: f32, y: f32, w: f32, h: f32, argb: u32) -> bool {
    if w <= 0.0 || h <= 0.0 || x.fract() != 0.0 || y.fract() != 0.0 || w.fract() != 0.0 || h.fract() != 0.0 {
        return false;
    }
    let (dst, dw, dh) = glass_target();
    if dst.is_null() || dw <= 0 || dh <= 0 { return false; }
    let sa = argb >> 24;
    if sa == 0 { return true; }
    let (rx0, ry0, rx1, ry1) = (x as i32, y as i32, (x + w) as i32, (y + h) as i32);
    let mut x0 = rx0.max(0);
    let mut y0 = ry0.max(0);
    let mut x1 = rx1.min(dw);
    let mut y1 = ry1.min(dh);
    if let Some((cl, ct, cr, cb)) = current_clip() {
        x0 = x0.max(cl); y0 = y0.max(ct); x1 = x1.min(cr); y1 = y1.min(cb);
    }
    if x1 <= x0 || y1 <= y0 { return true; }
    let mut full = 0u32;
    for sh in [0, 8, 16] {
        full |= div255(((argb >> sh) & 0xFF) * sa) << sh;
    }
    full |= sa << 24;
    let inv = 255 - sa;
    unsafe {
        for row in y0..y1 {
            let drow = dst.add(row as usize * dw as usize);
            if inv == 0 {
                std::slice::from_raw_parts_mut(drow.add(x0 as usize), (x1 - x0) as usize).fill(full);
            } else if std::arch::is_x86_feature_detected!("avx2") {
                #[cfg(target_arch = "x86_64")]
                fill_span_avx2(drow.add(x0 as usize), (x1 - x0) as usize, full, inv);
                #[cfg(not(target_arch = "x86_64"))]
                for i in 0..(x1 - x0) as usize {
                    let p = drow.add(x0 as usize + i);
                    *p = blend_const(*p, full, inv);
                }
            } else {
                for i in 0..(x1 - x0) as usize {
                    let p = drow.add(x0 as usize + i);
                    *p = blend_const(*p, full, inv);
                }
            }
        }
    }
    true
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn fill_span_avx2(dst: *mut u32, len: usize, s: u32, inv: u32) {
    use std::arch::x86_64::*;
    let iv = _mm256_set1_epi32(inv as i32);
    let m255 = _mm256_set1_epi32(255);
    let m128 = _mm256_set1_epi32(128);
    macro_rules! sh8 { ($v:expr, $n:literal) => { _mm256_slli_epi32($v, $n) } }
    let bch = |dc: __m256i, sc: i32| -> __m256i {
        let prod = _mm256_mullo_epi32(dc, iv);
        let t = _mm256_add_epi32(prod, m128);
        let dvv = _mm256_srli_epi32(_mm256_add_epi32(t, _mm256_srli_epi32(t, 8)), 8);
        _mm256_min_epu32(_mm256_add_epi32(_mm256_set1_epi32(sc), dvv), m255)
    };
    let mut i = 0usize;
    while i + 8 <= len {
        let dv = _mm256_loadu_si256(dst.add(i) as *const __m256i);
        let b0 = bch(_mm256_and_si256(dv, m255), (s & 0xFF) as i32);
        let g0 = bch(_mm256_and_si256(_mm256_srli_epi32(dv, 8), m255), ((s >> 8) & 0xFF) as i32);
        let r0 = bch(_mm256_and_si256(_mm256_srli_epi32(dv, 16), m255), ((s >> 16) & 0xFF) as i32);
        let dca = _mm256_srli_epi32(dv, 24);
        let pa = _mm256_mullo_epi32(dca, iv);
        let ta = _mm256_add_epi32(pa, m128);
        let dva = _mm256_srli_epi32(_mm256_add_epi32(ta, _mm256_srli_epi32(ta, 8)), 8);
        let va = _mm256_add_epi32(_mm256_set1_epi32((s >> 24) as i32), dva);
        let out = _mm256_or_si256(_mm256_or_si256(b0, sh8!(g0, 8)), _mm256_or_si256(sh8!(r0, 16), sh8!(va, 24)));
        _mm256_storeu_si256(dst.add(i) as *mut __m256i, out);
        i += 8;
    }
    while i < len {
        let p = dst.add(i);
        *p = blend_const(*p, s, inv);
        i += 1;
    }
}

/// 全窗背景一次写满：玻璃配色按预乘 alpha 满覆盖整块画布（含顶行/左列/左角），
/// 避免边界半 alpha 透出系统背景形成亮边/毛边。
pub fn fill_bg_glass(argb: u32) -> bool {
    if current_clip().is_some() { return false; }
    let (dst, dw, dh) = glass_target();
    if dst.is_null() || dw <= 0 || dh <= 0 { return false; }
    let sa = argb >> 24;
    let mut full = 0u32;
    for sh in [0, 8, 16] {
        full |= div255(((argb >> sh) & 0xFF) * sa) << sh;
    }
    full |= sa << 24;
    let n = dw as usize * dh as usize;
    unsafe { std::slice::from_raw_parts_mut(dst, n).fill(full); }
    true
}

/// 不透明模式全窗背景：alpha 固定 255，整块满覆盖。
pub fn fill_bg_opaque(argb: u32) -> bool {
    if current_clip().is_some() { return false; }
    let (dst, dw, dh) = glass_target();
    if dst.is_null() || dw <= 0 || dh <= 0 { return false; }
    let full = 0xFF00_0000 | (argb & 0x00FF_FFFF);
    let n = dw as usize * dh as usize;
    unsafe { std::slice::from_raw_parts_mut(dst, n).fill(full); }
    true
}

/// 计算像素缓冲非零 alpha 的最紧外接框（相对 0,0 的 x,y,w,h）；全透明返回 None。
pub fn scan_alpha_bbox(bits: *const u32, pw: i32, ph: i32) -> Option<(i32, i32, i32, i32)> {
    if bits.is_null() || pw <= 0 || ph <= 0 { return None; }
    let mut min_x = pw;
    let mut min_y = ph;
    let mut max_x = -1i32;
    let mut max_y = -1i32;
    unsafe {
        for y in 0..ph {
            let row = bits.add(y as usize * pw as usize);
            for x in 0..pw {
                if (*row.add(x as usize) >> 24) != 0 {
                    if x < min_x { min_x = x; }
                    if x > max_x { max_x = x; }
                    if y < min_y { min_y = y; }
                    if y > max_y { max_y = y; }
                }
            }
        }
    }
    if max_x < min_x { None } else { Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)) }
}