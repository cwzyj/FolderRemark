//! 文本绘制热路径的有界缓存：GpStringFormat、字体描述键、四路组相联字宽缓存与 HFONT→GpFont 直查。
//! 所有 GDI+ 对象在窗口隐藏/最小化时由 `clear_theme_caches()` 统一释放；宽字符串复用槽内容量不重新分配。

use core::ffi::c_void;
use core::ptr::null_mut;
use std::cell::RefCell;
use std::hash::{BuildHasherDefault, Hasher};
use crate::win32::{GdipCloneStringFormat, GdipDeleteStringFormat, GdipSetStringFormatAlign, GdipSetStringFormatFlags, GdipSetStringFormatLineAlign, GdipSetStringFormatTrimming, GdipStringFormatGetGenericTypographic, HFONT};

const SF_SLOTS: usize = 72;
const W_SETS: usize = 1024; // × 4 路 = 4096 条字宽缓存
const FONT_KEY_SLOTS: usize = 1024;
const HFONT_GP_SETS: usize = 256; // × 4 路 = 1024 条句柄直查

pub(super) struct FastHasher(u64);
impl Default for FastHasher { fn default() -> Self { Self(0xcbf2_9ce4_8422_2325) } }
impl Hasher for FastHasher {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, bytes: &[u8]) {
        let mut h = self.0;
        for &b in bytes { h ^= b as u64; h = h.wrapping_mul(0x0000_0100_0000_01B3); }
        self.0 = h;
    }
}
pub(super) type FastMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<FastHasher>>;

pub(super) fn hash_bytes(b: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &x in b { h ^= x as u64; h = h.wrapping_mul(0x0000_0100_0000_01B3); }
    h
}

#[derive(Default)]
struct WidthSlot { fk: u64, hash: u64, w: i32, text: String }

thread_local! {
    static GP_SF_CACHE: RefCell<[*mut c_void; SF_SLOTS]> = const { RefCell::new([null_mut(); SF_SLOTS]) };
    static GP_WIDTH_CACHE: RefCell<Vec<WidthSlot>> = const { RefCell::new(Vec::new()) };
    static FONT_KEYS: RefCell<[(usize, u64); FONT_KEY_SLOTS]> = const { RefCell::new([(0, 0); FONT_KEY_SLOTS]) };
    static HFONT_GP: RefCell<[(usize, usize); HFONT_GP_SETS * 4]> = const { RefCell::new([(0, 0); HFONT_GP_SETS * 4]) };
}

pub(crate) fn font_desc_key(px: i32, weight: i32, face: &str) -> u64 {
    let hash = hash_bytes(face.as_bytes());
    let mut k = hash ^ (px as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    k = k.rotate_left(23) ^ (weight as u32 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    k & !0x7
}

fn key_slot(font: HFONT) -> usize {
    ((font as usize) >> 4).wrapping_mul(0x9E37_79B1) & (FONT_KEY_SLOTS - 1)
}

/// `theme::make_font` 创建字体后登记描述键；字宽测量按字体描述键索引，不怕句柄值跨 DPI 重建后复用。
pub(super) fn register_font(font: HFONT, px: i32, weight: i32, face: &str) {
    if font.is_null() { return; }
    let h = font as usize;
    let key = font_desc_key(px, weight, face);
    let start = key_slot(font);
    FONT_KEYS.with(|m| {
        let mut a = m.borrow_mut();
        let mut target = start;
        for i in 0..8 {
            let idx = (start + i) & (FONT_KEY_SLOTS - 1);
            if a[idx].0 == h { a[idx].1 = key; return; }
            if a[idx].0 == 0 { target = idx; break; }
        }
        a[target] = (h, key);
    });
}

pub(super) fn font_key(font: HFONT) -> Option<u64> {
    let h = font as usize;
    if h == 0 { return None; }
    let start = key_slot(font);
    FONT_KEYS.with(|m| {
        let a = m.borrow();
        for i in 0..8 {
            let e = a[(start + i) & (FONT_KEY_SLOTS - 1)];
            if e.0 == h { return Some(e.1); }
        }
        None
    })
}

pub(super) fn forget_font(font: HFONT) {
    let h = font as usize;
    if h == 0 { return; }
    let start = key_slot(font);
    FONT_KEYS.with(|m| {
        let mut a = m.borrow_mut();
        for i in 0..8 {
            let e = &mut a[(start + i) & (FONT_KEY_SLOTS - 1)];
            if e.0 == h { *e = (0, 0); break; }
        }
    });
    let s = ((h >> 4).wrapping_mul(0x85EB_CA6B) & (HFONT_GP_SETS - 1)) * 4;
    HFONT_GP.with(|m| {
        let mut a = m.borrow_mut();
        for i in 0..4 { if a[s + i].0 == h { a[s + i] = (0, 0); } }
    });
}

pub(super) fn hfont_gp_get(font: HFONT) -> Option<*mut c_void> {
    let h = font as usize;
    if h == 0 { return None; }
    let s = ((h >> 4).wrapping_mul(0x85EB_CA6B) & (HFONT_GP_SETS - 1)) * 4;
    HFONT_GP.with(|m| {
        let a = m.borrow();
        for i in 0..4 { if a[s + i].0 == h && a[s + i].1 != 0 { return Some(a[s + i].1 as *mut c_void); } }
        None
    })
}

pub(super) fn hfont_gp_set(font: HFONT, gp: *mut c_void) {
    let h = font as usize;
    if h == 0 || gp.is_null() { return; }
    let s = ((h >> 4).wrapping_mul(0x85EB_CA6B) & (HFONT_GP_SETS - 1)) * 4;
    HFONT_GP.with(|m| {
        let mut a = m.borrow_mut();
        for i in 0..4 { if a[s + i].0 == h || a[s + i].0 == 0 { a[s + i] = (h, gp as usize); return; } }
        a[s] = (h, gp as usize);
    });
}

fn sf_slot(single: bool, align: i32, lalign: i32, trim: i32) -> usize {
    let trim_idx = match trim { 3 => 1, 4 => 2, _ => 0 };
    (single as usize) * 36 + (align.clamp(0, 2) as usize) * 12 + (lalign.clamp(0, 2) as usize) * 4 + trim_idx
}

/// 按 (单行, 水平对齐, 垂直对齐, 裁剪方式) 复用 GpStringFormat，避免每次绘制文字 Create/Delete。
pub(super) fn cached_gp_string_format(single: bool, align: i32, lalign: i32, trim: i32) -> *mut c_void {
    let idx = sf_slot(single, align, lalign, trim);
    GP_SF_CACHE.with(|cell| {
        let mut slots = cell.borrow_mut();
        let hit = slots[idx];
        if !hit.is_null() { return hit; }
        let mut base: *mut c_void = null_mut();
        unsafe {
            if GdipStringFormatGetGenericTypographic(&mut base) != 0 || base.is_null() { return null_mut(); }
            let mut sf: *mut c_void = null_mut();
            if GdipCloneStringFormat(base, &mut sf) != 0 || sf.is_null() {
                GdipDeleteStringFormat(base);
                return null_mut();
            }
            GdipDeleteStringFormat(base);
            let mut flags: i32 = if single { 0x0000_1000 } else { 0 };
            flags |= 0x0000_2000 | 0x0000_0004 | 0x0000_0800;
            let mut bad = false;
            bad |= GdipSetStringFormatFlags(sf, flags) != 0;
            bad |= GdipSetStringFormatAlign(sf, align) != 0;
            bad |= GdipSetStringFormatLineAlign(sf, lalign) != 0;
            bad |= GdipSetStringFormatTrimming(sf, trim) != 0;
            if bad {
                GdipDeleteStringFormat(sf);
                return null_mut();
            }
            slots[idx] = sf;
            sf
        }
    })
}

fn width_base(fk: u64, hash: u64) -> usize {
    ((hash ^ fk.rotate_left(17)) & (W_SETS as u64 - 1)) as usize * 4
}

pub(super) fn lookup_text_width(font: HFONT, s: &str) -> Option<i32> {
    let fk = font_key(font)?;
    let h = hash_bytes(s.as_bytes());
    let b = width_base(fk, h);
    GP_WIDTH_CACHE.with(|cell| {
        let v = cell.borrow();
        if v.len() != W_SETS * 4 { return None; }
        for i in 0..4 {
            let e = &v[b + i];
            if e.fk == fk && e.hash == h && e.text == s { return Some(e.w); }
        }
        None
    })
}

pub(super) fn save_text_width(font: HFONT, s: &str, w: i32) {
    let Some(fk) = font_key(font) else { return; };
    let h = hash_bytes(s.as_bytes());
    let b = width_base(fk, h);
    GP_WIDTH_CACHE.with(|cell| {
        let mut v = cell.borrow_mut();
        if v.len() != W_SETS * 4 { v.clear(); v.resize_with(W_SETS * 4, WidthSlot::default); }
        for i in 0..4 {
            if v[b + i].fk == fk && v[b + i].hash == h && v[b + i].text == s {
                v[b + i].w = w;
                return;
            }
        }
        let slot = if v[b].fk == 0 { b } else if v[b + 1].fk == 0 { b + 1 }
            else if v[b + 2].fk == 0 { b + 2 } else if v[b + 3].fk == 0 { b + 3 } else { b };
        let e = &mut v[slot];
        e.fk = fk; e.hash = h; e.w = w;
        e.text.clear(); e.text.push_str(s);
    });
}

pub(super) fn clear_hfont_gp_cache() {
    HFONT_GP.with(|cell| cell.borrow_mut().fill((0, 0)));
}

/// 释放当前线程的文本缓存（隐藏到托盘时调用；下次绘制自动重建）。
pub(super) fn clear_text_caches() {
    super::text_patch::clear_text_patches();
    GP_SF_CACHE.with(|cell| {
        let mut slots = cell.borrow_mut();
        for p in slots.iter_mut() {
            if !p.is_null() { unsafe { GdipDeleteStringFormat(*p); } *p = null_mut(); }
        }
    });
    GP_WIDTH_CACHE.with(|cell| { let mut v = cell.borrow_mut(); v.clear(); v.shrink_to_fit(); });
}
