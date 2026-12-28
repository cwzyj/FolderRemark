//! 通用区域图层缓存：把固定区域的完整绘制结果（侧栏、预览舞台）按「上下文 key + 背景像素哈希」
//! 缓存为已合成像素；命中时校验背景后直接写回主 PArgb 画布，未命中时在同尺寸 Scratch 上重放绘制闭包、
//! 仅提取真正变化的像素外接框存回并同步到主画布。窗口/玻璃/不透明模式共用同一画布与同一套缓存规则。

use std::cell::{Cell, RefCell};
use crate::glass::{glass_target, set_target};
use crate::glass::sprite_cache::current_clip;
use crate::theme::scratch_canvas::{create_scratch, flush_scratch, Scratch};
use crate::win32::{
    GdipResetClip, GdipSetClipRect, GdipSetCompositingMode, GdipSetSmoothingMode, GdipSetTextRenderingHint,
    GP_CUR, GP_PREMUL,
};

struct Layer {
    key: u64,
    bbox: (i32, i32, i32, i32),
    bw: usize,
    bg_hash: u64,
    px: Vec<u32>,
}

const SLOTS: usize = 4;

thread_local! {
    static LAYERS: RefCell<[Option<Layer>; SLOTS]> = const { RefCell::new([None, None, None, None]) };
    static SCRATCH: RefCell<Option<Scratch>> = const { RefCell::new(None) };
    static ORIG: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static IN_LAYER: Cell<bool> = const { Cell::new(false) };
}

#[inline]
fn write_box(rect: (i32, i32, i32, i32), dw: i32, dh: i32) -> Option<(i32, i32, i32, i32)> {
    let mut x0 = rect.0.max(0);
    let mut y0 = rect.1.max(0);
    let mut x1 = rect.2.min(dw);
    let mut y1 = rect.3.min(dh);
    if let Some((cl, ct, cr, cb)) = current_clip() {
        x0 = x0.max(cl); y0 = y0.max(ct); x1 = x1.min(cr); y1 = y1.min(cb);
    }
    if x1 > x0 && y1 > y0 { Some((x0, y0, x1, y1)) } else { None }
}

#[inline]
fn box_salt(x0: i32, y0: i32, x1: i32, y1: i32) -> u64 {
    ((x0 as u64) << 32) ^ (y0 as u64) ^ ((x1 as u64) << 11) ^ (y1 as u64)
}

/// 4 路并行 u64 累加哈希（与 text_patch 同族算法，按行跨 stride 访问）。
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

/// 将条目 bbox 与当前可写框 b 的交集写回主画布。
unsafe fn copy_back(e: &Layer, dst: *mut u32, dw: usize, b: (i32, i32, i32, i32)) {
    let (bx0, by0, bx1, by1) = e.bbox;
    let x0 = bx0.max(b.0); let y0 = by0.max(b.1); let x1 = bx1.min(b.2); let y1 = by1.min(b.3);
    if x1 <= x0 || y1 <= y0 || e.bw == 0 { return; }
    let len = (x1 - x0) as usize;
    let sx = (x0 - bx0) as usize;
    for y in y0..y1 {
        std::ptr::copy_nonoverlapping(
            e.px.as_ptr().add((y - by0) as usize * e.bw + sx),
            dst.add(y as usize * dw + x0 as usize),
            len,
        );
    }
}

/// 在 slot 上绘制一个区域图层：key 标识全部外部绘制输入，背景哈希兜底校验。
/// 任何异常（无画布/区域不可见/临时画布分配失败/嵌套调用）都回退到直接执行 draw。
pub fn draw_cached_layer(slot: usize, key: u64, rect: (i32, i32, i32, i32), draw: impl FnOnce()) {
    let (dst, dw, dh) = glass_target();
    if dst.is_null() || dw <= 0 || dh <= 0 || slot >= SLOTS || IN_LAYER.with(|c| c.get()) {
        draw();
        return;
    }
    let Some(b) = write_box(rect, dw, dh) else { return; };
    let (bw, bh) = ((b.2 - b.0) as usize, (b.3 - b.1) as usize);

    // 命中校验：key 相同且当前背景像素哈希与构建期一致，通过即就地写回。
    let hit = LAYERS.with(|layers| {
        let tab = layers.borrow();
        let Some(e) = tab[slot].as_ref() else { return false; };
        if e.key != key || e.bbox.0 < b.0 || e.bbox.1 < b.1 || e.bbox.2 > b.2 || e.bbox.3 > b.3 { return false; }
        let (x0, y0, x1, y1) = e.bbox;
        if x1 > x0 && y1 > y0 {
            let p = unsafe { dst.add(y0 as usize * dw as usize + x0 as usize) };
            let esalt = box_salt(x0, y0, x1, y1);
            if hash_rows(p, dw as usize, (x1 - x0) as usize, (y1 - y0) as usize, esalt) != e.bg_hash { return false; }
        }
        unsafe { copy_back(e, dst, dw as usize, b); }
        true
    });
    if hit { return; }

    // 未命中：准备同尺寸 Scratch，拷贝背景并记录原始像素用于差分。
    let ok = SCRATCH.with(|s| {
        if s.borrow().as_ref().map(|x| (x.dw, x.dh)) != Some((dw, dh)) {
            *s.borrow_mut() = create_scratch(dw, dh);
        }
        s.borrow().is_some()
    });
    if !ok {
        draw();
        return;
    }
    let orig_n = bw * bh;
    ORIG.with(|o| {
        let mut o = o.borrow_mut();
        o.clear();
        o.reserve(orig_n);
        unsafe {
            for y in b.1..b.3 {
                let row = std::slice::from_raw_parts(dst.add(y as usize * dw as usize + b.0 as usize), bw);
                o.extend_from_slice(row);
            }
        }
    });
    let prev_g = GP_CUR.with(|c| c.get());
    let prev_pre = GP_PREMUL.with(|c| c.get());
    IN_LAYER.with(|c| c.set(true));
    let mut draw = Some(draw);
    SCRATCH.with(|s| {
        let sref = s.borrow();
        let Some(sc) = sref.as_ref() else { return; };
        let Some(f) = draw.take() else { return; };
        unsafe {
            for y in b.1..b.3 {
                let src = dst.add(y as usize * dw as usize + b.0 as usize);
                let d = sc.bits.add(y as usize * dw as usize + b.0 as usize);
                std::ptr::copy_nonoverlapping(src, d, bw);
            }
            GdipResetClip(sc.gpg);
            if let Some((cl, ct, cr, cb)) = current_clip() {
                GdipSetClipRect(sc.gpg, cl as f32, ct as f32, (cr - cl) as f32, (cb - ct) as f32, 0);
            }
            GdipSetSmoothingMode(sc.gpg, 4);
            GdipSetTextRenderingHint(sc.gpg, 3);
            GdipSetCompositingMode(sc.gpg, 0);
            GP_CUR.with(|c| c.set(sc.gpg));
            GP_PREMUL.with(|c| c.set(sc.gpg));
            set_target(sc.bits, dw, dh);
        }
        f();
        flush_scratch(sc);
        unsafe {
            GP_CUR.with(|c| c.set(prev_g));
            GP_PREMUL.with(|c| c.set(prev_pre));
            set_target(dst, dw, dh);

            // 差分求真正变化的外接框（相对整窗坐标）。
            let mut bbox = (b.0, b.1, b.0, b.1);
            let mut cw = 0usize;
            let mut bg_hash = 0u64;
            let mut px: Vec<u32> = Vec::new();
            ORIG.with(|o| {
                let orig = o.borrow();
                let (mut minx, mut maxx, mut miny, mut maxy) = (b.0, b.0, b.1, b.1);
                for yy in 0..bh {
                    let y = b.1 + yy as i32;
                    let srow = std::slice::from_raw_parts(sc.bits.add(y as usize * dw as usize + b.0 as usize), bw);
                    let orow = &orig[yy * bw..(yy + 1) * bw];
                    for xx in 0..bw {
                        if srow[xx] != orow[xx] {
                            if (b.0 as usize + xx) < minx as usize { minx = b.0 + xx as i32; }
                            if (b.0 as usize + xx) >= maxx as usize { maxx = b.0 + xx as i32 + 1; }
                            if y < miny { miny = y; }
                            maxy = y + 1;
                        }
                    }
                }
                cw = (maxx - minx).max(0) as usize;
                let ch = (maxy - miny).max(0) as usize;
                px = Vec::with_capacity(cw * ch);
                if cw > 0 && ch > 0 {
                    let off = (miny - b.1) as usize * bw + (minx - b.0) as usize;
                    bg_hash = hash_rows(orig.as_ptr().add(off), bw, cw, ch, box_salt(minx, miny, maxx, maxy));
                    for y in miny..maxy {
                        let srow = std::slice::from_raw_parts(sc.bits.add(y as usize * dw as usize + minx as usize), cw);
                        px.extend_from_slice(srow);
                        let drow = dst.add(y as usize * dw as usize + minx as usize);
                        std::ptr::copy_nonoverlapping(srow.as_ptr(), drow, cw);
                    }
                }
                bbox = (minx, miny, maxx, maxy);
            });
            let e = Layer { key, bbox, bw: cw, bg_hash, px };
            if e.px.len() <= 8_000_000 {
                LAYERS.with(|l| { l.borrow_mut()[slot] = Some(e); });
            }
        }
    });
    IN_LAYER.with(|c| c.set(false));
    if let Some(f) = draw { f(); }
}

/// 清空区域图层缓存（隐藏/最小化或换肤清理时调用）。
pub fn clear_layer_cache() {
    LAYERS.with(|l| { for s in l.borrow_mut().iter_mut() { *s = None; } });
    SCRATCH.with(|s| *s.borrow_mut() = None);
    ORIG.with(|o| { let mut v = o.borrow_mut(); v.clear(); v.shrink_to_fit(); });
}