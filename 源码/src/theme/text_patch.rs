//! 玻璃预乘画布的原生文字贴片缓存：缓存的是 GDI+ 在原坐标上的真实输出，渲染效果逐位不变。
//!
//! 原理与避坑：项目 GpFont 的 em 为小数（px*0.94），GDI+ 内部用 f32 累加布局坐标，坐标跨过
//! 2 的幂（如 1024）时 ULP 改变会翻转舍入。因此缓存条目不在 (0,0) 原点重画字，而是在与主画布
//! 同尺寸同原点的共享 Scratch 画布（`scratch_canvas`）上、用完全相同的 rf 坐标/裁剪/字体参数画
//! 一次，再按 `sc != dst` 提取精确墨水外接框 `bbox` 存为纯像素数组。命中时仅对 `bbox` 内当前背
//! 景像素做 4 路并行哈希并与构建期 `bg_hash` 比对，一致才把 `bbox` 像素 memcpy 写回；`bbox` 外
//! SourceOver 逐点混色本就不改，严格等价。最小化/隐藏统一经 `clear_text_caches` 释放。

use core::ffi::c_void;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;
use crate::glass::glass_target;
use crate::glass::sprite_cache::{current_clip, surface_cache_active};
use crate::win32::{
    GdipDrawString, GdipResetClip, GdipSetClipRect, GdipSetCompositingMode,
    GdipSetSmoothingMode, GdipSetTextRenderingHint, RECT,
};
use super::scratch_canvas::{create_scratch, flush_scratch, Scratch};

struct FastHasher(u64);
impl Default for FastHasher { fn default() -> Self { Self(0xcbf2_9ce4_8422_2325) } }
impl Hasher for FastHasher {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes { self.0 = (self.0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3); }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct OuterKey {
    gp_font: usize, sf: usize, color: u32, fmt: u32, w: i32, h: i32,
    ox: i32, oy: i32, dw: i32, dh: i32, text_hash: u64, clip: Option<(i32, i32, i32, i32)>,
}

struct TextPatch {
    text: String,
    bbox: (i32, i32, i32, i32),
    bw: usize,
    bg_hash: u64,
    px: Box<[u32]>,
}

type PatchMap = HashMap<OuterKey, Vec<Rc<TextPatch>>, BuildHasherDefault<FastHasher>>;
const MAX_CACHE_PIXELS: usize = 16_000_000;
const MAX_ENTRIES: usize = 4096;
const MAX_BUCKET: usize = 8;

thread_local! {
    static PATCHES: RefCell<PatchMap> = RefCell::new(PatchMap::default());
    static PATCH_PIXELS: Cell<usize> = const { Cell::new(0) };
    static SCRATCH: RefCell<Option<Scratch>> = const { RefCell::new(None) };
}

#[inline]
fn write_box(rc: &RECT, dw: i32, dh: i32) -> Option<(i32, i32, i32, i32)> {
    let mut x0 = rc.left.max(0);
    let mut y0 = rc.top.max(0);
    let mut x1 = rc.right.min(dw);
    let mut y1 = rc.bottom.min(dh);
    if let Some((cl, ct, cr, cb)) = current_clip() {
        x0 = x0.max(cl); y0 = y0.max(ct); x1 = x1.min(cr); y1 = y1.min(cb);
    }
    if x1 > x0 && y1 > y0 { Some((x0, y0, x1, y1)) } else { None }
}

#[inline]
fn box_salt(x0: i32, y0: i32, x1: i32, y1: i32) -> u64 {
    ((x0 as u64) << 32) ^ (y0 as u64) ^ ((x1 as u64) << 11) ^ (y1 as u64)
}

/// 4 路独立累加链并行哈希（无串行乘法等待），混合 64 位输出与框盐。
fn hash_rows(data: *const u32, stride: usize, w: usize, h: usize, salt: u64) -> u64 {
    if w == 0 || h == 0 { return salt; }
    let mut h0 = 0x9E37_79B9_7F4A_7C15u64 ^ salt;
    let mut h1 = 0xBF58_476D_1CE4_E5B9u64;
    let mut h2 = 0x94D0_49BB_1331_11EBu64;
    let mut h3 = 0x2545_F491_4F6C_DD1Du64;
    const M: u64 = 0xD6E8_FEB8_6659_FD93;
    unsafe {
        for r in 0..h {
            let row = data.add(r * stride);
            let mut i = 0usize;
            while i + 8 <= w {
                h0 = (h0 ^ (*row.add(i) as u64 | ((*row.add(i + 1) as u64) << 32))).wrapping_mul(M);
                h1 = (h1 ^ (*row.add(i + 2) as u64 | ((*row.add(i + 3) as u64) << 32))).wrapping_mul(M);
                h2 = (h2 ^ (*row.add(i + 4) as u64 | ((*row.add(i + 5) as u64) << 32))).wrapping_mul(M);
                h3 = (h3 ^ (*row.add(i + 6) as u64 | ((*row.add(i + 7) as u64) << 32))).wrapping_mul(M);
                i += 8;
            }
            while i < w {
                h0 = (h0 ^ (*row.add(i) as u64)).wrapping_mul(M).rotate_left(17);
                i += 1;
            }
        }
    }
    let mut z = h0 ^ h1.rotate_left(13) ^ h2.rotate_left(29) ^ h3.rotate_left(47) ^ (salt << 7);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn text_hash(s: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in s.as_bytes() { h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3); }
    h
}

/// 将条目 `bbox` 与当前可写框 `b` 的交集写回主画布（源目标同步偏移，绝不越界）。
unsafe fn copy_back(entry: &TextPatch, dst: *mut u32, dw: usize, b: (i32, i32, i32, i32)) {
    let (bx0, by0, bx1, by1) = entry.bbox;
    let x0 = bx0.max(b.0);
    let y0 = by0.max(b.1);
    let x1 = bx1.min(b.2);
    let y1 = by1.min(b.3);
    if x1 <= x0 || y1 <= y0 || entry.bw == 0 { return; }
    let len = (x1 - x0) as usize;
    let src_x = (x0 - bx0) as usize;
    for y in y0..y1 {
        std::ptr::copy_nonoverlapping(
            entry.px.as_ptr().add((y - by0) as usize * entry.bw + src_x),
            dst.add(y as usize * dw + x0 as usize),
            len,
        );
    }
}

/// 在共享 Scratch 全尺寸画布上以完全相同的 `rf` 坐标与裁剪画一次，提取墨水精确外接框。
fn render_entry(rc: &RECT, b: (i32, i32, i32, i32), sz: (i32, i32), text: &str, argb: u32, gp_font: *mut c_void, sf: *mut c_void) -> Option<Rc<TextPatch>> {
    let (w, h) = sz;
    let (dst, dw, dh) = glass_target();
    if dst.is_null() { return None; }
    SCRATCH.with(|s| {
        if s.borrow().as_ref().map(|x| (x.dw, x.dh)) != Some((dw, dh)) {
            *s.borrow_mut() = create_scratch(dw, dh);
        }
        let borrow = s.borrow();
        let sc = borrow.as_ref()?;
        unsafe {
            GdipResetClip(sc.gpg);
            if let Some((cl, ct, cr, cb)) = current_clip() {
                GdipSetClipRect(sc.gpg, cl as f32, ct as f32, (cr - cl) as f32, (cb - ct) as f32, 0);
            }
            GdipSetSmoothingMode(sc.gpg, 4);
            GdipSetTextRenderingHint(sc.gpg, 3);
            GdipSetCompositingMode(sc.gpg, 0);
            for y in b.1..b.3 {
                std::ptr::copy_nonoverlapping(
                    dst.add(y as usize * dw as usize + b.0 as usize),
                    sc.bits.add(y as usize * dw as usize + b.0 as usize),
                    (b.2 - b.0) as usize,
                );
            }
            let rf = crate::win32::GpRectF { x: rc.left as f32, y: rc.top as f32, w: w as f32, h: h as f32 };
            super::text::with_wide(text, |p, len| {
                GdipDrawString(sc.gpg, p, len, gp_font, &rf, sf, crate::theme::cached_gp_brush(argb));
            });
            flush_scratch(sc);

            let (bx0, by0, bx1, by1) = b;
            let (mut minx, mut maxx, mut miny, mut maxy) = (bx1, bx0, by1, by0);
            for y in by0..by1 {
                let base = y as usize * dw as usize;
                for x in bx0..bx1 {
                    if *sc.bits.add(base + x as usize) != *dst.add(base + x as usize) {
                        if x < minx { minx = x; }
                        if x >= maxx { maxx = x + 1; }
                        if y < miny { miny = y; }
                        maxy = y + 1;
                    }
                }
            }
            let bw = (maxx - minx).max(0) as usize;
            let bh = (maxy - miny).max(0) as usize;
            let mut out: Vec<u32> = Vec::with_capacity(bw * bh);
            for y in miny..maxy {
                let src = sc.bits.add(y as usize * dw as usize + minx as usize);
                out.extend_from_slice(std::slice::from_raw_parts(src, bw));
            }
            let build_hash = hash_rows(dst.add(miny as usize * dw as usize + minx as usize), dw as usize, bw, bh, box_salt(minx, miny, maxx, maxy));
            Some(Rc::new(TextPatch {
                text: text.to_owned(), bbox: (minx, miny, maxx, maxy), bw, bg_hash: build_hash,
                px: out.into_boxed_slice(),
            }))
        }
    })
}

pub fn draw_text_patch(text: &str, color: u32, fmt: u32, rc: &RECT, gp_font: *mut c_void, sf: *mut c_void) -> bool {
    if !surface_cache_active() { return false; }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w <= 1 || h <= 1 || (w as usize) * (h as usize) > 400_000 { return false; }
    let (dst, dw, dh) = glass_target();
    if dst.is_null() || dw <= 0 || dh <= 0 { return false; }
    let Some(b) = write_box(rc, dw, dh) else { return true; };
    let key = OuterKey {
        gp_font: gp_font as usize, sf: sf as usize, color, fmt, w, h,
        ox: rc.left, oy: rc.top, dw, dh, text_hash: text_hash(text), clip: current_clip(),
    };
    let found: Option<Rc<TextPatch>> = unsafe {
        PATCHES.with(|m| {
            let tab = m.borrow();
            let bucket = tab.get(&key)?;
            for e in bucket {
                if e.text == text {
                    let (x0, y0, x1, y1) = e.bbox;
                    if x1 <= x0 || y1 <= y0 { return Some(e.clone()); }
                    let p = dst.add(y0 as usize * dw as usize + x0 as usize);
                    let bh = hash_rows(p, dw as usize, (x1 - x0) as usize, (y1 - y0) as usize, box_salt(x0, y0, x1, y1));
                    if bh == e.bg_hash { return Some(e.clone()); }
                }
            }
            None
        })
    };
    if let Some(entry) = found {
        unsafe { copy_back(&entry, dst, dw as usize, b); }
        return true;
    }
    let argb = crate::theme::to_argb(color);
    let Some(entry) = render_entry(rc, b, (w, h), text, argb, gp_font, sf) else { return false; };
    unsafe { copy_back(&entry, dst, dw as usize, b); }
    let new_px = entry.bw * ((entry.bbox.3 - entry.bbox.1).max(0) as usize);
    PATCHES.with(|m| {
        let mut tab = m.borrow_mut();
        let cur = PATCH_PIXELS.with(|c| c.get());
        if cur + new_px > MAX_CACHE_PIXELS || tab.len() >= MAX_ENTRIES {
            tab.clear();
            PATCH_PIXELS.with(|c| c.set(0));
        }
        let bucket = tab.entry(key).or_default();
        if bucket.len() >= MAX_BUCKET { bucket.remove(0); }
        bucket.push(entry);
        PATCH_PIXELS.with(|c| c.set(c.get() + new_px));
    });
    true
}

pub fn clear_text_patches() {
    PATCHES.with(|m| m.borrow_mut().clear());
    PATCH_PIXELS.with(|c| c.set(0));
    SCRATCH.with(|s| *s.borrow_mut() = None);
}
