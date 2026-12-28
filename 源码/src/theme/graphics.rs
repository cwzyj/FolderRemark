//! GDI+ 上下文复用与圆角路径缓存：每帧玻璃 PArgb 画布共用同一 GpGraphics，几何相同的圆角路径跨填充/渐变/描边复用。
use core::ffi::c_void;
use crate::glass::glass_target;
use crate::win32::{
    GdipAddPathArc, GdipAddPathRectangle, GdipClosePathFigure, GdipCreateBitmapFromScan0, GdipCreateFromHDC,
    GdipCreatePath, GdipDeleteGraphics, GdipDeletePath, GdipDisposeImage, GdipFillPath, GdipDrawPath,
    GdipGetImageGraphicsContext, GdipResetClip, GdipResetPath, GdipSetCompositingMode, GdipSetSmoothingMode,
    GdipSetTextRenderingHint, GP_CUR, GP_PREMUL, HDC,
};
use crate::glass::sprite_cache::set_surface_clip;


pub(super) fn clear_graphics_caches() {
    clear_surface_graphics();
    clear_path_cache();
}
type SurfEntry = (*mut c_void, *mut c_void, usize, i32, i32);

thread_local! {
    static GP_SURFACE_CACHE: std::cell::RefCell<Option<SurfEntry>> = const { std::cell::RefCell::new(None) };
}

fn dispose_surface_entry(e: Option<SurfEntry>) {
    if let Some((b, g, _, _, _)) = e {
        unsafe {
    if !g.is_null() { GdipDeleteGraphics(g); }
    if !b.is_null() { GdipDisposeImage(b); }
}
    }
}

fn clear_surface_graphics() {
    let old = GP_SURFACE_CACHE.with(|c| c.borrow_mut().take());
    dispose_surface_entry(old);
}

fn put_surface_entry(s: SurfEntry) {
    let old = GP_SURFACE_CACHE.with(|c| { let mut g = c.borrow_mut(); g.replace(s) });
    dispose_surface_entry(old);
}

unsafe fn prep_graphics(g: *mut c_void) {
    set_surface_clip(None);
    GdipSetSmoothingMode(g, 4); // SmoothingModeAntiAlias
    GdipSetTextRenderingHint(g, 3); // TextRenderingHintAntiAliasGridFit
    GdipSetCompositingMode(g, 0); // CompositingModeSourceOver
}

/// 在当前绘制上下文挂上一个抗锯齿 GpGraphics；玻璃画布下复用最外层 GpBitmap/GpGraphics，每帧重置裁剪与绘图状态。
pub fn with_gp<F: FnOnce()>(hdc: HDC, f: F) {
    let (tbits, tw, th) = glass_target();
    if !tbits.is_null() && tw > 0 && th > 0 {
        let cached = GP_SURFACE_CACHE.with(|c| c.borrow_mut().take());
        if let Some((b, g, bbits, bw, bh)) = cached {
            if bbits == tbits as usize && bw == tw && bh == th && !g.is_null() {
                unsafe { GdipResetClip(g); prep_graphics(g); }
                GP_CUR.with(|c| c.set(g));
                GP_PREMUL.with(|c| c.set(g));
                f();
                GP_CUR.with(|c| c.set(std::ptr::null_mut()));
                GP_PREMUL.with(|c| c.set(std::ptr::null_mut()));
                put_surface_entry((b, g, tbits as usize, tw, th));
                return;
            }
            dispose_surface_entry(Some((b, g, bbits, bw, bh)));
        }
        unsafe {
            let mut bmp: *mut c_void = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(tw, th, tw * 4, 0x000E200B, tbits, &mut bmp) == 0 && !bmp.is_null() {
                let mut g: *mut c_void = std::ptr::null_mut();
                if GdipGetImageGraphicsContext(bmp, &mut g) == 0 && !g.is_null() {
                    prep_graphics(g);
                    let prev_g = GP_CUR.with(|c| { let p = c.get(); c.set(g); p });
                    let prev_pre = GP_PREMUL.with(|c| { let p = c.get(); c.set(g); p });
                    f();
                    GP_PREMUL.with(|c| c.set(prev_pre));
                    GP_CUR.with(|c| c.set(prev_g));
                    if prev_g.is_null() { put_surface_entry((bmp, g, tbits as usize, tw, th)); }
                    else { GdipDeleteGraphics(g); GdipDisposeImage(bmp); }
                    return;
                }
                GdipDisposeImage(bmp);
            }
        }
        f();
        return;
    }
    let mut g: *mut c_void = std::ptr::null_mut();
    if unsafe { GdipCreateFromHDC(hdc, &mut g) } == 0 && !g.is_null() {
        unsafe { prep_graphics(g); }
        let prev = GP_CUR.with(|c| { let p = c.get(); c.set(g); p });
        let prev_pre = GP_PREMUL.with(|c| { let p = c.get(); c.set(std::ptr::null_mut()); p });
        f();
        GP_PREMUL.with(|c| c.set(prev_pre));
        GP_CUR.with(|c| c.set(prev));
        unsafe { GdipDeleteGraphics(g); }
        return;
    }
    f();
}

unsafe fn gp_build_round_path(p: *mut c_void, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.max(0.0).min(w / 2.0).min(h / 2.0);
    if r <= 0.2 {
        GdipAddPathRectangle(p, x, y, w, h);
    } else {
        let d = r * 2.0;
        GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(p);
    }
}

thread_local! {
    static GP_ROUND_POOL: std::cell::Cell<*mut c_void> = const { std::cell::Cell::new(std::ptr::null_mut()) };
    /// 四路组相联圆角路径缓存：相同几何只构建一次，填充/高光/边框共用同一 GpPath。
    static GP_PATH_CACHE: std::cell::RefCell<Vec<(u64, *mut c_void)>> = const { std::cell::RefCell::new(Vec::new()) };
}
const PATH_CACHE_SLOTS: usize = 1024; // 256 组 × 4 路

fn path_key(x: f32, y: f32, w: f32, h: f32, r: f32) -> u64 {
    let mut acc: u64 = 0xcbf2_9ce4_8422_2325;
    for v in [x.to_bits(), y.to_bits(), w.to_bits(), h.to_bits(), r.to_bits()] {
        acc ^= v as u64; acc = acc.wrapping_mul(0x0000_0100_0000_01B3);
    }
    acc
}

fn clear_path_cache() {
    GP_PATH_CACHE.with(|c| {
        for (_, p) in c.borrow_mut().drain(..) { if !p.is_null() { unsafe { GdipDeletePath(p); } } }
    });
}

/// 获取几何已就绪且可复用的 GpPath（调用方不得修改其几何，也不可跨下一次缓存调用持有）。
/// # Safety
/// 返回的 GpPath 指针仅在 GDI+ 上下文存活且未触发路径缓存淘汰期间有效；调用方不得跨缓存清理长期持有。
pub unsafe fn cached_round_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut c_void {
    let key = path_key(x, y, w, h, r);
    let set = (((key >> 32) as usize) & (PATH_CACHE_SLOTS / 4 - 1)) * 4;
    GP_PATH_CACHE.with(|c| {
        let mut v = c.borrow_mut();
        if v.len() != PATH_CACHE_SLOTS { v.clear(); v.resize(PATH_CACHE_SLOTS, (0, std::ptr::null_mut())); }
        for i in 0..4 {
            if v[set + i].0 == key && !v[set + i].1.is_null() { return v[set + i].1; }
        }
        let slot = (0..4).map(|i| set + i).find(|&i| v[i].1.is_null()).unwrap_or(set);
        let mut p = v[slot].1;
        if p.is_null() || GdipResetPath(p) != 0 {
            if !p.is_null() { GdipDeletePath(p); }
            p = std::ptr::null_mut();
            if GdipCreatePath(0, &mut p) != 0 || p.is_null() { return std::ptr::null_mut(); }
        }
        gp_build_round_path(p, x, y, w, h, r);
        v[slot] = (key, p);
        p
    })
}
struct GpRoundPoolCleanup;
impl Drop for GpRoundPoolCleanup {
    fn drop(&mut self) {
        GP_ROUND_POOL.with(|c| { let p = c.get(); if !p.is_null() { unsafe { GdipDeletePath(p); } c.set(std::ptr::null_mut()); } });
    }
}
thread_local! { static GP_ROUND_POOL_GUARD: GpRoundPoolCleanup = const { GpRoundPoolCleanup }; }

/// 每线程复用一个 GpPath（非泛型单槽，GdipResetPath 复用几何缓冲），消除每个圆角框 CreatePath/DeletePath 开销。
/// brush 非空则填充，pen 非空则描边。
#[allow(clippy::too_many_arguments)] // 绘制/布局统一签名，参数均为几何或样式标量
/// # Safety
/// g 必须是有效的 GDI+ GpGraphics 指针，绘制过程在当前线程 GDI+ 上下文中同步完成。
pub unsafe fn pooled_round_draw(g: *mut c_void, x: f32, y: f32, w: f32, h: f32, r: f32, brush: *mut c_void, pen: *mut c_void) {
    if g.is_null() { return; }
    GP_ROUND_POOL_GUARD.with(|_| {});
    let mut p = GP_ROUND_POOL.with(|c| c.replace(std::ptr::null_mut()));
    if p.is_null() || GdipResetPath(p) != 0 {
        if !p.is_null() { GdipDeletePath(p); p = std::ptr::null_mut(); }
        if GdipCreatePath(0, &mut p) != 0 || p.is_null() { return; }
    }
    gp_build_round_path(p, x, y, w, h, r);
    if !brush.is_null() { GdipFillPath(g, brush, p); }
    if !pen.is_null() { GdipDrawPath(g, pen, p); }
    GP_ROUND_POOL.with(|c| c.set(p));
}

/// # Safety
/// 返回新建的 GpPath 句柄，所有权归调用方（需调用 GdipDeletePath 释放）；无失败安全外的隐式副作用。
pub unsafe fn gp_round_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut c_void {
    let mut p: *mut c_void = std::ptr::null_mut();
    if GdipCreatePath(0, &mut p) != 0 || p.is_null() { return std::ptr::null_mut(); }
    gp_build_round_path(p, x, y, w, h, r);
    p
}

// 基准测试旧版路径对照直接调用 gp_round_path（每次新建并删除）

