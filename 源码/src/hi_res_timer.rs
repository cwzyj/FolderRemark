//! 系统计时器分辨率（1ms）按需持有：仅在拖拽缩放与 16ms 动画期间生效，空闲立即释放。
//! Windows 10 2004+ 计时器精度按进程生效，用引用计数兼容多个窗口（主窗/编辑窗）同时持有。
use std::sync::atomic::{AtomicUsize, Ordering};

static HOLDERS: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn acquire() {
    if HOLDERS.fetch_add(1, Ordering::SeqCst) == 0 {
        unsafe { timeBeginPeriod(1); }
    }
}

pub(crate) fn release() {
    if let Ok(prev) = HOLDERS.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)) {
        if prev == 1 {
            unsafe { timeEndPeriod(1); }
        }
    }
}

#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(period: u32) -> u32;
    fn timeEndPeriod(period: u32) -> u32;
}