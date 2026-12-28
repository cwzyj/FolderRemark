//! 圆形换肤的收尾/中断状态结算与外圈区域兜底贴回（从 reveal.rs 拆出，保持单文件精简）。

use core::ffi::c_void;
use crate::glass::apply_acrylic;
use crate::glass::reveal_bits::SRCCOPY;
use crate::memtrim::acrylic_attach_allowed;
use crate::state::State;
use crate::theme::{is_dark_mode, is_glass_mode};
use crate::win32::{BitBlt, DeleteObject, DwmSetWindowAttribute, GdiFlush, HDC, InvalidateRect, UpdateWindow};
use super::GlassReveal;

mod raw {
    #[link(name = "gdi32", kind = "raw-dylib")]
    extern "system" {
        pub fn CreateRectRgn(l: i32, t: i32, r: i32, b: i32) -> *mut core::ffi::c_void;
        pub fn CreateEllipticRgn(l: i32, t: i32, r: i32, b: i32) -> *mut core::ffi::c_void;
        pub fn CombineRgn(dst: *mut core::ffi::c_void, src1: *mut core::ffi::c_void, src2: *mut core::ffi::c_void, mode: i32) -> i32;
        pub fn SelectClipRgn(hdc: *mut core::ffi::c_void, rgn: *mut core::ffi::c_void) -> i32;
    }
}
const RGN_DIFF: i32 = 4;

impl GlassReveal {
    /// 兼容兜底：把旧快照按「整窗减去圆」裁剪贴回外圈（合成失败时使用与单元测试）。
    pub fn blit_old_outside(&self, hdc: HDC, cur_w: i32, cur_h: i32, now: u64) -> bool {
        if !self.active || self.old.dc.is_null() || self.old.w != cur_w || self.old.h != cur_h { return false; }
        let r = self.radius_at(now);
        if r >= self.max_r { return false; }
        unsafe {
            let full = raw::CreateRectRgn(0, 0, cur_w, cur_h);
            if full.is_null() { return false; }
            if r >= 1.0 {
                let ir = r.round() as i32;
                let ix = self.cx.round() as i32;
                let iy = self.cy.round() as i32;
                let circle = raw::CreateEllipticRgn(ix - ir, iy - ir, ix + ir, iy + ir);
                if circle.is_null() {
                    DeleteObject(full);
                    return false;
                }
                raw::CombineRgn(full, full, circle, RGN_DIFF);
                DeleteObject(circle);
            }
            GdiFlush();
            raw::SelectClipRgn(hdc, full);
            BitBlt(hdc, 0, 0, cur_w, cur_h, self.old.dc, 0, 0, SRCCOPY);
            raw::SelectClipRgn(hdc, core::ptr::null_mut());
            DeleteObject(full);
        }
        true
    }
}

/// 按当前逻辑主题（target）同步系统外观：DWM 深色属性 + Acrylic tint/开关。
/// 反向收尾或切换过程中换皮延迟到动画结束后一次性对齐最终主题时使用。
pub fn sync_system_theme(st: &mut State) {
    if st.hwnd.is_null() { return; }
    if is_glass_mode() {
        if acrylic_attach_allowed(st) {
            st.acrylic = apply_acrylic(st.hwnd);
        }
    } else if st.acrylic {
        let _ = apply_acrylic(st.hwnd);
        st.acrylic = false;
    }
    let dark: u32 = if is_dark_mode() { 1 } else { 0 };
    unsafe {
        DwmSetWindowAttribute(st.hwnd, 20, &dark as *const u32 as *const c_void, 4);
    }
}

/// 自然结束圆形换肤。返回 true 表示已在本函数内完成最终干净整帧重画（反向收尾），
/// 调用方无需再触发下一帧重绘；false 表示保留了圆内新帧缓存供收尾帧直接提交。
/// - 正向（圆内新帧铺满）：保留缓存新帧、恢复搜索 EDIT 完整圆角，并按最终 GLASS_MODE 收尾 Acrylic；
/// - 反向（连点后收缩回圆外旧帧）：最终外观是旧快照主题（逻辑目标已是它），清缓存并立即用当前逻辑主题
///   重画干净整帧，同时补同步 DWM/Acrylic，让搜索 EDIT 与主窗同拍恢复。
pub fn finish_glass_reveal(st: &mut State) -> bool {
    let was = st.reveal.active();
    let ends_inside = st.reveal.ends_inside();
    let clipped = st.reveal.take_popups_clipped();
    if ends_inside {
        st.reveal.finish_keep_frame();
    } else {
        st.reveal.release();
    }
    if clipped {
        crate::wnd::restore_search_edit_regions(st);
        crate::wnd::refresh_visible_search_edits(st);
    }
    if !was || st.hwnd.is_null() || st.render_suspended { return true; }
    if ends_inside {
        let before = st.acrylic;
        settle_acrylic(st);
        // 若收尾才成功补挂/撤掉 Acrylic，缓存帧所在画布可能不匹配，放弃缓存让下一帧按当前模式重画
        if before != st.acrylic { st.reveal.clear_frame(); }
        false
    } else {
        sync_system_theme(st);
        st.reveal.clear_frame();
        unsafe {
            InvalidateRect(st.hwnd, core::ptr::null(), 0);
            UpdateWindow(st.hwnd);
        }
        true
    }
}

/// 结束或中止当前圆形换肤动画（切换/中断/隐藏）并让 Acrylic 回到与最终 GLASS_MODE 一致的状态。
pub fn abort_glass_reveal(st: &mut State) {
    let was = st.reveal.active();
    let clipped = st.reveal.take_popups_clipped();
    st.reveal.release();
    if clipped { crate::wnd::restore_search_edit_regions(st); }
    if !was || st.hwnd.is_null() || st.render_suspended { return; }
    settle_acrylic(st);
}

fn settle_acrylic(st: &mut State) {
    if is_glass_mode() {
        if !st.acrylic && acrylic_attach_allowed(st) {
            st.acrylic = apply_acrylic(st.hwnd);
        }
    } else if st.acrylic {
        let _ = apply_acrylic(st.hwnd);
        st.acrylic = false;
    }
}