//! 快捷搜索浮窗的高度 morph 与行淡入计时：仅在动画进行时持有 16ms 定时器，结束立即 KillTimer。

use core::ptr::null;
use std::time::Instant;
use crate::consts::SW_HIDE;
use crate::ease::{motion_enabled, out_quint};
use crate::quickpick::QPState;
use crate::win32::{GetWindowRect, HWND, InvalidateRect, IsWindowVisible, KillTimer, RECT, SetTimer, SetWindowPos, ShowWindow};

pub const TIMER_QP_ANIM: usize = 0x53;
const DURATION_MS: f32 = 160.0;

fn qp_set_height(qp: &QPState, h: i32) {
    if qp.hwnd.is_null() { return; }
    unsafe {
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(qp.hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        SetWindowPos(qp.hwnd, (-1isize) as HWND, rc.left, rc.top, w, h.max(1), 0x0004 | 0x0010);
        InvalidateRect(qp.hwnd, null(), 0);
    }
}

pub fn qp_stop_anim(qp: &mut QPState) {
    qp.anim_t0 = None;
    if !qp.hwnd.is_null() {
        unsafe { KillTimer(qp.hwnd, TIMER_QP_ANIM); }
    }
}

pub fn qp_hide_window(qp: &mut QPState) {
    qp_stop_anim(qp);
    unsafe { ShowWindow(qp.hwnd, SW_HIDE); }
}

/// 结果数量变化时调整高度：隐藏/系统关闭动画时立即到位；可见时顶部固定，用 out_quint 平滑伸缩。
pub fn qp_animate_height(qp: &mut QPState, target_h: i32) {
    if qp.hwnd.is_null() { return; }
    let visible = unsafe { IsWindowVisible(qp.hwnd) != 0 };
    if !visible || !motion_enabled() {
        qp_stop_anim(qp);
        qp_set_height(qp, target_h);
        return;
    }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(qp.hwnd, &mut rc); }
    let cur_h = (rc.bottom - rc.top).max(1);
    if cur_h == target_h {
        if qp.anim_t0.take().is_some() {
            unsafe { KillTimer(qp.hwnd, TIMER_QP_ANIM); }
        }
        return;
    }
    if qp.anim_t0.is_some() && (qp.anim_to_h - target_h as f32).abs() < 0.5 { return; }
    qp.anim_from_h = cur_h as f32;
    qp.anim_to_h = target_h as f32;
    qp.anim_t0 = Some(Instant::now());
    unsafe { SetTimer(qp.hwnd, TIMER_QP_ANIM, 16, null()); }
}

/// 选中行变化时唤醒计时器，让行淡入跟随同一支 16ms 定时器。
pub fn qp_wake_timer(qp: &QPState) {
    if !qp.hwnd.is_null() && unsafe { IsWindowVisible(qp.hwnd) } != 0 {
        unsafe { SetTimer(qp.hwnd, TIMER_QP_ANIM, 16, null()); }
    }
}

pub fn qp_handle_anim_timer(qp: &mut QPState) {
    let now = qp.t0.elapsed().as_millis() as u64;
    let mut need = false;
    if let Some(t0) = qp.anim_t0 {
        if !motion_enabled() {
            qp.anim_t0 = None;
            qp_set_height(qp, qp.anim_to_h.round() as i32);
        } else {
            let t = (t0.elapsed().as_secs_f32() * 1000.0 / DURATION_MS).min(1.0);
            let h = qp.anim_from_h + (qp.anim_to_h - qp.anim_from_h) * out_quint(t);
            qp_set_height(qp, h.round().max(1.0) as i32);
            if t >= 1.0 {
                qp.anim_t0 = None;
                qp_set_height(qp, qp.anim_to_h.round() as i32);
            } else {
                need = true;
            }
        }
    }
    if qp.row_fx.active(now) {
        need = true;
        unsafe { InvalidateRect(qp.hwnd, null(), 0); }
    }
    if !need {
        qp.anim_t0 = None;
        if !qp.hwnd.is_null() {
            unsafe { KillTimer(qp.hwnd, TIMER_QP_ANIM); }
        }
    }
}