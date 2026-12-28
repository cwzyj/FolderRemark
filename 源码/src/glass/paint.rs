pub use super::rect_fill::{fill_bg_glass, fill_bg_opaque, fill_rect_solid_fast};
use super::sprite_cache::surface_cache_active;
use core::ptr::null_mut;
use crate::consts::{DT_CALCRECT, GLASS_OPACITY_DEFAULT};
use crate::theme::{cached_gp_brush, fill_rect_color, glass_opacity, is_dark_mode, pooled_round_draw, to_argb};
use crate::win32::{GP_CUR, HDC, RECT};

// ---------------- 绘制辅助（theme.rs / draw_ui.rs 调用） ----------------

/// 给 0x00RRGGBB 颜色附加 GDI+ alpha（0=全透明，255=不透明）
#[inline]
pub fn argb_alpha(color: u32, alpha: u8) -> u32 {
    ((alpha as u32) << 24) | (to_argb(color) & 0x00FF_FFFF)
}

/// 当前不透明度相对默认值（60%）的倍率，所有毛玻璃层与系统 Acrylic tint 共用，保证调节时整体同步变化
#[inline]
pub fn glass_alpha_factor() -> f32 {
    (glass_opacity() as f32 / GLASS_OPACITY_DEFAULT as f32).clamp(0.35, 1.6)
}

thread_local! {
    /// 只有主界面/编辑小窗的 draw_ui 绘制期间允许半透明面板；悬停卡、快捷浮窗等分层窗口继续用不透明 GDI+ 绘制
    static GLASS_DRAW_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[inline]
pub fn set_glass_draw(on: bool) { GLASS_DRAW_ON.with(|c| c.set(on)); }

#[inline]
pub fn glass_draw_on() -> bool { GLASS_DRAW_ON.with(|c| c.get()) }

/// 临时关闭玻璃绘制执行闭包：界面页里的预览要用真实不透明的悬停卡/编辑小窗画法复刻，不能走主窗玻璃材质。
pub fn with_glass_draw_off<R>(f: impl FnOnce() -> R) -> R {
    let prev = glass_draw_on();
    set_glass_draw(false);
    let r = f();
    set_glass_draw(prev);
    r
}

#[inline]
pub fn glass_sidebar_alpha() -> u8 { crate::glass::glass_layer_alpha(if is_dark_mode() { 128 } else { 100 }, if is_dark_mode() { 204 } else { 186 }) }

/// 窗口底色叠在 Acrylic 上的透明度：保留较薄一层让 DWM 模糊透出来。
#[inline]
pub fn glass_tint_alpha() -> u8 { crate::glass::glass_layer_alpha(if is_dark_mode() { 56 } else { 42 }, if is_dark_mode() { 116 } else { 94 }) }

/// 在已有 GDI+ 上下文里用带 alpha 的实色铺满整个矩形
pub fn fill_rect_alpha(hdc: HDC, rc: &RECT, color: u32, alpha: u8) {
    let g = GP_CUR.with(|c| c.get());
    if !g.is_null() && alpha < 255 {
        let w = (rc.right - rc.left) as f32;
        let h = (rc.bottom - rc.top) as f32;
        if w <= 0.0 || h <= 0.0 { return; }
        unsafe {
            if surface_cache_active() && fill_rect_solid_fast(rc.left as f32, rc.top as f32, w, h, argb_alpha(color, alpha)) {
                return;
            }
            pooled_round_draw(
                g, rc.left as f32, rc.top as f32, w, h, 0.0,
                cached_gp_brush(argb_alpha(color, alpha)), null_mut(),
            );
        }
    } else {
        fill_rect_color(hdc, rc, color);
    }
}

// ---------------- GDI 文字 alpha 修复 ----------------
//
// GDI 的 DrawTextW 不写预乘 alpha（RGB 按位混合，alpha 字节要么保留旧值要么清零），
// 直接贴到带 alpha 的 DIB 上会出现文字发亮/鬼影。这里在文字矩形内记录绘制前像素，
// 绘制后只处理真正变化的像素：用文字颜色与旧预乘底色反推覆盖率 cov，
// 新 alpha = old_a + cov*(255-old_a)，新 RGB 保持 GDI 混合出的预乘结果并夹到 <= alpha。

thread_local! {
    static TARGET_BITS: std::cell::Cell<*mut u32> = const { std::cell::Cell::new(std::ptr::null_mut()) };
    static TARGET_W: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    static TARGET_H: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    static TEXT_SNAP: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// 释放文字 alpha 修复用的临时像素快照缓冲（隐藏/最小化时调用）。
pub fn clear_text_snapshot() {
    TEXT_SNAP.with(|cell| {
        let mut v = cell.borrow_mut();
        v.clear();
        v.shrink_to_fit();
    });
}

/// 进入/退出 ARGB 画布绘制时设置目标像素区；null 表示当前不是主窗玻璃画布（不做文字修复）。
pub fn set_target(bits: *mut u32, w: i32, h: i32) {
    TARGET_BITS.with(|c| c.set(bits));
    TARGET_W.with(|c| c.set(w));
    TARGET_H.with(|c| c.set(h));
}

/// 当前玻璃预乘画布指针与尺寸（供 `with_gp` 判断是否在预乘 ARGB 画布上绘制）。
pub fn glass_target() -> (*mut u32, i32, i32) {
    (TARGET_BITS.with(|c| c.get()), TARGET_W.with(|c| c.get()), TARGET_H.with(|c| c.get()))
}

/// 文字绘制前快照矩形内的预乘像素；返回 None 表示无需/无法修复。
pub fn text_snapshot(rc: &RECT, fmt: u32) -> Option<(i32, i32, i32, i32)> {
    if (fmt & DT_CALCRECT) != 0 { return None; }
    let bits = TARGET_BITS.with(|c| c.get());
    if bits.is_null() { return None; }
    let tw = TARGET_W.with(|c| c.get());
    let th = TARGET_H.with(|c| c.get());
    if tw <= 0 || th <= 0 { return None; }
    let l = rc.left.clamp(0, tw);
    let t = rc.top.clamp(0, th);
    let r = rc.right.clamp(l, tw);
    let b = rc.bottom.clamp(t, th);
    let rw = r - l;
    let rh = b - t;
    if rw <= 0 || rh <= 0 { return None; }
    TEXT_SNAP.with(|cell| {
        let mut v = cell.borrow_mut();
        let n = (rw as usize) * (rh as usize);
        v.clear();
        v.reserve(n);
        unsafe {
            for y in t..b {
                let row = std::slice::from_raw_parts(bits.add((y as usize) * (tw as usize) + l as usize), rw as usize);
                v.extend_from_slice(row);
            }
        }
        Some((l, t, rw, rh))
    })
}

/// 文字绘制后修复发生变化的像素 alpha。
pub fn text_repair(rect: (i32, i32, i32, i32), color: u32) {
    let (l, t, rw, rh) = rect;
    let bits = TARGET_BITS.with(|c| c.get());
    if bits.is_null() { return; }
    let tw = TARGET_W.with(|c| c.get());
    if tw <= 0 { return; }
    let tr = (color & 0xFF) as i32;          // 文字颜色为 COLORREF: 0x00BBGGRR
    let tg = ((color >> 8) & 0xFF) as i32;
    let tb = ((color >> 16) & 0xFF) as i32;
    TEXT_SNAP.with(|cell| {
        let v = cell.borrow();
        let mut idx = 0usize;
        for y in t..(t + rh) {
            let row = unsafe { std::slice::from_raw_parts_mut(bits.add((y as usize) * (tw as usize) + l as usize), rw as usize) };
            for px in row.iter_mut() {
                let o = v[idx];
                idx += 1;
                let n = *px;
                let ob = (o & 0xFF) as i32;
                let og = ((o >> 8) & 0xFF) as i32;
                let or = ((o >> 16) & 0xFF) as i32;
                let nb = (n & 0xFF) as i32;
                let ng = ((n >> 8) & 0xFF) as i32;
                let nr = ((n >> 16) & 0xFF) as i32;
                if nb == ob && ng == og && nr == or { continue; }
                let oa = ((o >> 24) & 0xFF) as i32;
                // 取各通道覆盖率的最大值，兼容 ClearType 子像素渲染造成的通道差异
                let mut cov = 0i32;
                let chans = [(tb, ob, nb), (tg, og, ng), (tr, or, nr)];
                for (tc, oc, nc) in chans {
                    let den = tc - oc;
                    if den.abs() > 8 {
                        let c = ((nc - oc) * 255) / den;
                        if c > cov { cov = c; }
                    }
                }
                cov = cov.clamp(0, 255);
                let na = oa + cov * (255 - oa) / 255;
                if na <= 0 { continue; }
                let nb = nb.min(na);
                let ng = ng.min(na);
                let nr = nr.min(na);
                *px = ((na as u32) << 24) | ((nr as u32) << 16) | ((ng as u32) << 8) | (nb as u32);
            }
        }
    });
}



