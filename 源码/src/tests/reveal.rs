//! 圆形扩散换肤（毛玻璃 / 深色模式）：圆内保留新帧、圆外贴切换前旧帧且不越界；开关圆心与绘制同源。

use crate::consts::SWITCH_W;
use crate::glass::GlassReveal;
use crate::state::{dark_mode_switch_rect_for, dark_mode_toggle_center_for};
use crate::win32::RECT;

mod raw {
    use core::ffi::c_void;
    #[link(name = "gdi32", kind = "raw-dylib")]
    extern "system" {
        pub fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        pub fn DeleteDC(hdc: *mut c_void) -> i32;
        pub fn DeleteObject(obj: *mut c_void) -> i32;
        pub fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
        pub fn CreateDIBSection(hdc: *mut c_void, bmi: *const Bmi, usage: u32, bits: *mut *mut c_void, hsec: *mut c_void, offset: u32) -> *mut c_void;
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Bih {
        pub size: u32, pub w: i32, pub h: i32, pub planes: u16, pub bpp: u16,
        pub comp: u32, pub size_img: u32, pub xppm: i32, pub yppm: i32, pub clr_used: u32, pub clr_imp: u32,
    }
    #[repr(C)]
    pub struct Bmi { pub hdr: Bih, pub colors: [u32; 1] }
}

fn make_target(w: i32, h: i32, px: u32) -> (*mut core::ffi::c_void, *mut core::ffi::c_void, *mut u32) {
    unsafe {
        let dc = raw::CreateCompatibleDC(core::ptr::null_mut());
        let bmi = raw::Bmi {
            hdr: raw::Bih {
                size: std::mem::size_of::<raw::Bih>() as u32,
                w, h: -h, planes: 1, bpp: 32, comp: 0, size_img: 0,
                xppm: 0, yppm: 0, clr_used: 0, clr_imp: 0,
            },
            colors: [0],
        };
        let mut ptr: *mut core::ffi::c_void = core::ptr::null_mut();
        let bmp = raw::CreateDIBSection(dc, &bmi, 0, &mut ptr, core::ptr::null_mut(), 0);
        raw::SelectObject(dc, bmp);
        let bits = ptr as *mut u32;
        for i in 0..(w as usize * h as usize) { *bits.add(i) = px; }
        (dc, bmp, bits)
    }
}

#[test]
fn reveal_blits_old_frame_outside_circle_only() {
    let mut rv = GlassReveal::new();
    assert!(rv.test_surface(100, 80));
    rv.test_fill(0xFF00_00FF); // 旧帧：红（BGRA）
    let (dc, bmp, bits) = make_target(100, 80, 0xFF00_FF00); // 新帧：绿
    rv.start(0, 50.0, 40.0, 100, 80, 1, true, 1.0);
    // t=0 半径 0：整屏都应是旧帧
    assert!(rv.blit_old_outside(dc, 100, 80, 0));
    unsafe {
        assert_eq!(*bits & 0x00FF_FFFF, 0x0000_00FF);
        assert_eq!(*bits.add(50 + 40 * 100) & 0x00FF_FFFF, 0x0000_00FF);
    }
    // 重置新帧为绿，t=300ms：圆外旧帧、圆内保留新帧
    for i in 0..(100usize * 80) { unsafe { *bits.add(i) = 0xFF00_FF00; } }
    assert!(rv.blit_old_outside(dc, 100, 80, 300));
    unsafe {
        assert_eq!(*bits & 0x00FF_FFFF, 0x0000_00FF); // 最远角在圆外 → 旧帧红
        assert_eq!(*bits.add(50 + 40 * 100) & 0x00FF_FFFF, 0x0000_FF00); // 圆心 → 新帧绿
    }
    // 尺寸变化不贴旧帧
    assert!(!rv.blit_old_outside(dc, 90, 80, 300));
    // 动画结束不再贴旧帧
    assert!(!rv.blit_old_outside(dc, 100, 80, 700));
    unsafe {
        raw::DeleteObject(bmp);
        raw::DeleteDC(dc);
    }
}

#[test]
fn reveal_radius_covers_farthest_corner_and_finishes() {
    let mut rv = GlassReveal::new();
    assert!(rv.test_surface(200, 100));
    rv.start(1000, 20.0, 50.0, 200, 100, 1, true, 1.0);
    assert_eq!(rv.current_radius(1000), 0.0);
    // 临界阻尼弹簧：起步不瞬移（100ms 半径不足最远角一半），中段持续推进，约 0.6s 内以像素级误差停稳
    let early = rv.current_radius(1100);
    let mid = rv.current_radius(1300);
    assert!(early > 0.0 && early < 100.0);
    assert!(mid > early && mid < 188.0);
    assert!(!rv.finished(1100));
    let mut t = 1300;
    while !rv.finished(t) && t < 3000 { t += 10; }
    assert!(t < 2400, "spring should settle within a bounded time, got {t}ms");
    // 圆心 (20,50) 到最远角 (200,100) 距离约 186.8，加 2px 余量后停稳半径误差 ≤1px → 必须盖住全客户区
    assert!(rv.current_radius(t) >= 187.0);
}

#[test]
fn reveal_compose_puts_new_frame_inside_circle_and_old_outside() {
    let mut rv = GlassReveal::new();
    assert!(rv.test_surface(100, 80));
    rv.test_fill(0xFF00_00FF); // 旧帧：红（BGRA）
    let new_bits = vec![0xFF00_FF00u32; 100 * 80]; // 新帧：绿
    rv.start(0, 50.0, 40.0, 100, 80, 1, true, 1.0);
    assert!(rv.test_compose(new_bits.as_ptr(), 100, 80, 0));
    unsafe {
        let out = rv.test_comp_bits();
        assert_eq!(*out & 0x00FF_FFFF, 0x0000_00FF); // t=0 半径 0：整屏旧帧
        assert_eq!(*out.add(50 + 40 * 100) & 0x00FF_FFFF, 0x0000_00FF);
    }
    // t=165ms：圆未扩到最远角，且角点在环带外 → 角点保留旧帧红、圆心保留新帧绿
    assert!(rv.test_compose(new_bits.as_ptr(), 100, 80, 165));
    unsafe {
        let out = rv.test_comp_bits();
        assert_eq!(*out & 0x00FF_FFFF, 0x0000_00FF);
        assert_eq!(*out.add(50 + 40 * 100) & 0x00FF_FFFF, 0x0000_FF00);
    }
    assert!(rv.test_compose(new_bits.as_ptr(), 100, 80, 700));
    unsafe {
        let out = rv.test_comp_bits();
        assert_eq!(*out & 0x00FF_FFFF, 0x0000_FF00); // 动画结束：整屏新帧
        assert_eq!(*out.add(99 + 79 * 100) & 0x00FF_FFFF, 0x0000_FF00);
    }
}

#[test]
fn skin_reveal_requires_clean_idle_state_to_start() {
    // 只有“无动画的干净稳态”才允许抓屏启动新一轮扩散；动画进行中的点击走同帧反向重定向，不重抓屏。
    use crate::actions_kernel::skin_reveal_allowed;
    assert!(skin_reveal_allowed(true, true, true, true, false, true, 974, 580, false));
    assert!(!skin_reveal_allowed(true, true, true, true, false, true, 974, 580, true)); // 动画进行中 → 走反向重定向，不重抓屏
    assert!(!skin_reveal_allowed(false, true, true, true, false, true, 974, 580, false)); // 系统关动画
    assert!(!skin_reveal_allowed(true, false, true, true, false, true, 974, 580, false)); // 值未变
    assert!(!skin_reveal_allowed(true, true, false, true, false, true, 974, 580, false)); // 窗口不可见
    assert!(!skin_reveal_allowed(true, true, true, false, false, true, 974, 580, false)); // 非配置页
    assert!(!skin_reveal_allowed(true, true, true, true, true, true, 974, 580, false)); // 渲染挂起
    assert!(!skin_reveal_allowed(true, true, true, true, false, false, 974, 580, false)); // 减少动效
    assert!(!skin_reveal_allowed(true, true, true, true, false, true, 0, 580, false)); // 无客户区
}

#[test]
fn dark_mode_toggle_center_matches_sidebar_switch() {
    // 侧栏深色行：开关右缘 = 行右缘 - 10 逻辑 px，垂直居中；换肤圆心必须取同一矩形中心。
    let row = RECT { left: 12, top: 498, right: 220, bottom: 532 };
    let sw = dark_mode_switch_rect_for(row, 1.0);
    assert_eq!(sw.right, 210);
    assert_eq!(sw.left, 210 - SWITCH_W.round() as i32);
    assert_eq!((sw.top + sw.bottom) as f32 * 0.5, 515.0);
    let (cx, cy) = dark_mode_toggle_center_for(row, 1.0);
    assert_eq!(cx, (sw.left + sw.right) as f32 * 0.5);
    assert_eq!(cy, 515.0);
    // 1.5 倍缩放：右内缩 15px、开关宽按 px 四舍五入
    let row2 = RECT { left: 18, top: 747, right: 330, bottom: 798 };
    let sw2 = dark_mode_switch_rect_for(row2, 1.5);
    let sw_w2 = (SWITCH_W as f32 * 1.5).round() as i32;
    assert_eq!(sw2.right, 330 - 15);
    assert_eq!(sw2.left, sw2.right - sw_w2);
    let (cx2, cy2) = dark_mode_toggle_center_for(row2, 1.5);
    assert_eq!(cx2, (sw2.left + sw2.right) as f32 * 0.5);
    assert_eq!(cy2, (sw2.top + sw2.bottom) as f32 * 0.5);
}
#[test]
fn reveal_retarget_reverses_continuously_and_finishes_outside() {
    let mut rv = GlassReveal::new();
    assert!(rv.test_surface(100, 80));
    rv.test_fill(0xFF00_00FF); // 圆外旧帧：红（BGRA）
    let new_bits = vec![0xFF00_FF00u32; 100 * 80]; // 圆内新帧：绿
    rv.start(0, 50.0, 40.0, 100, 80, 7, true, 1.0);
    let r_before = rv.current_radius(100);
    assert!(r_before > 0.0);
    // 动画中再次点击：逻辑目标翻回圆外主题 → 不换帧，半径与径向速度同时连续（先自然减速再回卷）
    assert!(rv.retarget(100, false));
    assert!((rv.current_radius(100) - r_before).abs() < 0.001);
    assert!(rv.current_radius(101) > r_before, "退回应先保留原径向速度，不能瞬间反向变速");
    assert!(!rv.ends_inside());
    assert!(!rv.finished(100));
    let mut t = 100;
    while !rv.finished(t) && t < 2000 { t += 10; }
    assert!(t < 1500, "reverse spring should settle within a bounded time, got {t}ms");
    assert!(rv.test_compose(new_bits.as_ptr(), 100, 80, t));
    unsafe {
        let out = rv.test_comp_bits();
        assert_eq!(*out & 0x00FF_FFFF, 0x0000_00FF);
        assert_eq!(*out.add(99 + 79 * 100) & 0x00FF_FFFF, 0x0000_00FF);
    }
    // 收缩途中再点一次：恢复扩张，半径与速度同样连续，最终以圆内主题结束
    let mut rv2 = GlassReveal::new();
    assert!(rv2.test_surface(100, 80));
    rv2.test_fill(0xFF00_00FF);
    rv2.start(0, 50.0, 40.0, 100, 80, 7, true, 1.0);
    assert!(rv2.retarget(100, false));
    let r159 = rv2.current_radius(159);
    let rb = rv2.current_radius(160);
    let slope_before = rb - r159;
    assert!(rv2.retarget(160, true));
    assert!((rv2.current_radius(160) - rb).abs() < 0.001);
    let slope_after = rv2.current_radius(161) - rb;
    assert!((slope_after - slope_before).abs() < 0.15, "重定向瞬间径向速度必须连续: {slope_before} -> {slope_after}");
    assert!(rv2.ends_inside());
    let mut t2 = 160;
    while !rv2.finished(t2) && t2 < 2000 { t2 += 10; }
    assert!(t2 < 1800, "restored spring should settle within a bounded time, got {t2}ms");
}

#[test]
fn reveal_ring_lights_edge_without_touching_core_or_far_corner() {
    let (w, h) = (200i32, 160i32);
    let mut rv = GlassReveal::new();
    assert!(rv.test_surface(w, h));
    rv.test_fill(0xFF00_00FF); // 圆外旧帧：红
    let new_bits = vec![0xFF00_FF00u32; (w * h) as usize]; // 圆内新帧：绿
    rv.start(0, 100.0, 140.0, w, h, 1, true, 1.0);
    assert!(rv.test_compose(new_bits.as_ptr(), w, h, 120));
    let r = rv.current_radius(120);
    assert!(r > 10.0 && r < 100.0);
    unsafe {
        let out = rv.test_comp_bits();
        assert_eq!(*out & 0x00FF_FFFF, 0x0000_00FF); // 最远角仍为旧帧红
        assert_eq!(*out.add(100usize + 140 * 200) & 0x00FF_FFFF, 0x0000_FF00); // 圆心仍是干净新帧绿
        let xb = (100.0 - r).round() as i32;
        let mut lit = false;
        for x in (xb - 8).max(0)..(xb + 9).min(w) {
            let p = *out.add(x as usize + 140 * 200) & 0x00FF_FFFF;
            if p != 0x0000_00FF && p != 0x0000_FF00 { lit = true; }
        }
        assert!(lit, "ring band should overlay luminous color on the leading edge");
    }
}

#[test]
fn reveal_retarget_at_same_time_keeps_ring_frame_identical() {
    let (w, h) = (200i32, 160i32);
    let mut rv = GlassReveal::new();
    assert!(rv.test_surface(w, h));
    rv.test_fill(0xFF00_00FF);
    let new_bits = vec![0xFF00_FF00u32; (w * h) as usize];
    rv.start(0, 100.0, 140.0, w, h, 7, true, 1.0);
    assert!(rv.test_compose(new_bits.as_ptr(), w, h, 150));
    let before = unsafe { std::slice::from_raw_parts(rv.test_comp_bits(), (w * h) as usize).to_vec() };
    assert!(rv.retarget(150, false));
    assert!(rv.test_compose(new_bits.as_ptr(), w, h, 150));
    let after = unsafe { std::slice::from_raw_parts(rv.test_comp_bits(), (w * h) as usize).to_vec() };
    assert_eq!(before, after, "retarget must keep the current ring frame identical (single wave, no jump)");
}