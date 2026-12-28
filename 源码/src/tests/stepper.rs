use crate::consts::{GLASS_OPACITY_STEP, HOVER_DELAY_STEP, STEP_BTN, STEP_VAL};
use crate::stepper::{frac, knob_x, rects, StepperKind, track_geom, value_at};

// ---------- 步进器/量程滑轨统一模块（stepper.rs）纯几何与映射测试 ----------

#[test]
fn stepper_ids_ranges_and_fine_step_are_consistent() {
    assert_eq!(HOVER_DELAY_STEP, 1);
    assert_eq!(GLASS_OPACITY_STEP, 1);
    let mut seen: Vec<u32> = Vec::new();
    for k in StepperKind::ALL {
        let ids = k.ids();
        for id in [ids.minus, ids.val, ids.plus, ids.track] {
            assert!(!seen.contains(&id), "步进器按钮 ID 重复: {}", id);
            seen.push(id);
        }
        assert_eq!(StepperKind::from_minus_id(ids.minus), Some(k));
        assert_eq!(StepperKind::from_track_id(ids.track), Some(k));
        let (lo, hi) = k.range();
        assert!(lo < hi);
        assert_eq!((hi - lo) % k.step(), 0, "量程必须能被最小刻度整除");
        let expected = match k {
            StepperKind::HoverDelay => format!("{} ms", hi),
            StepperKind::GlassOpacity | StepperKind::CardOpacity | StepperKind::CardBorder => format!("{}%", hi),
            StepperKind::CardFont | StepperKind::CardMaxW => format!("{} px", hi),
            StepperKind::CardMaxLines => format!("{} 行", hi),
        };
        assert_eq!(k.display(hi), expected);
    }
    assert!(StepperKind::from_minus_id(9999).is_none());
    assert!(StepperKind::from_track_id(9999).is_none());
}

#[test]
fn stepper_rects_are_contiguous_and_track_fills_row_bottom() {
    for &sc in &[0.75f32, 1.0, 1.25, 1.5] {
        let rh = (52.0 * sc).round() as i32;
        let sb = (STEP_BTN * sc).round() as i32;
        let sv = (STEP_VAL * sc).round() as i32;
        let sy = (rh - sb) / 2;
        let rc = rects(300, sy, sb, sv, rh);
        assert_eq!(rc.minus.right, rc.val.left);
        assert_eq!(rc.val.right, rc.plus.left);
        assert_eq!(rc.minus.top, rc.val.top);
        assert_eq!(rc.val.top, rc.plus.top);
        assert_eq!(rc.minus.bottom, rc.plus.bottom);
        assert_eq!(rc.track.left, rc.minus.left);
        assert_eq!(rc.track.right, rc.plus.right);
        assert_eq!(rc.track.top, rc.minus.bottom);
        assert_eq!(rc.track.bottom, rh);
        assert!(rc.minus.right <= rc.track.right);
    }
}

#[test]
fn stepper_value_at_hits_both_ends_and_is_monotonic_on_step_grid() {
    for k in StepperKind::ALL {
        let (lo, hi) = k.range();
        let step = k.step();
        let (x0, x1) = (10, 122);
        assert_eq!(value_at(k, x0 - 500, x0, x1), lo);
        assert_eq!(value_at(k, x1 + 500, x0, x1), hi);
        assert_eq!(value_at(k, x0, x0, x1), lo);
        assert_eq!(value_at(k, x1, x0, x1), hi);
        let mut prev = lo;
        for x in (x0 - 20)..=(x1 + 20) {
            let v = value_at(k, x, x0, x1);
            assert!(v >= prev, "value_at 必须单调非降 kind={:?} x={} v={} prev={}", k, x, v, prev);
            assert!(v >= lo && v <= hi);
            assert_eq!((v - lo) % step, 0, "结果必须落在最小刻度上");
            prev = v;
        }
        assert_eq!(prev, hi);
        // 中点附近落在最近的最小刻度格点（如 CardMaxW 步长 20，中点 470 会量化到 480）
        let mid = value_at(k, (x0 + x1) / 2, x0, x1);
        let mid_target = lo + ((hi - lo) / step).div_ceil(2) * step;
        assert_eq!(mid, mid_target, "kind={:?} mid={} target={}", k, mid, mid_target);
    }
}

#[test]
fn stepper_track_geom_keeps_knob_inside_track_at_all_scales() {
    for &sc in &[0.75f32, 0.82, 1.0, 1.25, 1.5, 1.75, 2.0] {
        let rh = (52.0 * sc).round() as i32;
        let sb = (STEP_BTN * sc).round() as i32;
        let sv = (STEP_VAL * sc).round() as i32;
        let sy = (rh - sb) / 2;
        let rc = rects(300, sy, sb, sv, rh);
        let g = track_geom(&rc.track, sc);
        assert!(g.bar.left == rc.track.left && g.bar.right == rc.track.right);
        assert!(g.bar.top >= rc.track.top && g.bar.bottom <= rc.track.bottom, "轨道越出槽 sc={}", sc);
        assert!(g.bar.bottom - g.bar.top >= 2);
        assert_eq!(g.x0 - g.r, rc.track.left);
        assert_eq!(g.x1 + g.r, rc.track.right);
        assert!(g.cy - g.r >= rc.track.top && g.cy + g.r <= rc.track.bottom, "滑块垂直越出滑轨热区 sc={}", sc);
        assert_eq!(knob_x(&g, 0.0), g.x0);
        assert_eq!(knob_x(&g, 1.0), g.x1);
        for k in StepperKind::ALL {
            let (lo, hi) = k.range();
            let step = k.step();
            // 端点与中途若干刻度：由数值 → 比例 → 圆心 → 反算，误差不超过 1 像素对应的刻度跨度
            for &(num, den) in &[(0u32, 4u32), (1, 4), (2, 4), (3, 4), (4, 4)] {
                let raw = lo + (hi - lo) * num / den;
                let v = (lo + ((raw - lo + step / 2) / step) * step).min(hi);
                let kx = knob_x(&g, frac(k, v));
                assert!(kx >= g.x0 && kx <= g.x1);
                let back = value_at(k, kx, g.x0, g.x1);
                let px_span = ((hi - lo) as f32 / (g.x1 - g.x0) as f32).ceil() as i32;
                assert!((back as i32 - v as i32).abs() <= px_span + 1, "kind={:?} sc={} v={} back={}", k, sc, v, back);
            }
            assert_eq!(value_at(k, knob_x(&g, frac(k, lo)), g.x0, g.x1), lo);
            assert_eq!(value_at(k, knob_x(&g, frac(k, hi)), g.x0, g.x1), hi);
        }
    }
}
