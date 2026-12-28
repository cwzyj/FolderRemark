//! 轻量缓动与系统动画偏好：所有自绘过渡共用，系统关闭动画时自动退化为瞬时完成。

use core::ffi::c_void;
use std::sync::atomic::{AtomicI8, Ordering};
use crate::win32::SystemParametersInfoW;

pub fn out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn out_quint(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(5)
}

static MOTION: AtomicI8 = AtomicI8::new(-1);

/// 系统「显示动画效果」开关（SPI_GETCLIENTAREAANIMATION），首次查询后缓存。
pub fn motion_enabled() -> bool {
    let cached = MOTION.load(Ordering::Relaxed);
    if cached >= 0 { return cached != 0; }
    let mut on: i32 = 1;
    let ok = unsafe { SystemParametersInfoW(0x1042, 0, &mut on as *mut i32 as *mut c_void, 0) };
    let enabled = if ok != 0 { on != 0 } else { true };
    MOTION.store(enabled as i8, Ordering::Relaxed);
    enabled
}

pub fn refresh_motion_pref() {
    MOTION.store(-1, Ordering::Relaxed);
}