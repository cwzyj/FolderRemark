//! 换肤圆环的几何/对称/连续性回归测试：圆边界抗锯齿、八向对称、角向色带与径向权重连续。

use super::*;

fn plain_compose(w: usize, h: usize, cx: f32, cy: f32, r: f32) -> Vec<u32> {
    let old = vec![0xFF00_00FFu32; w * h]; // 红（BGRA）
    let new = vec![0xFF00_FF00u32; w * h]; // 绿
    let mut out = vec![0u32; w * h];
    let spec = RingSpec { cx, cy, r, max_r: 200.0, p: 0.0, now_ms: 0, scale: 1.0, dark_inside: false };
    unsafe { compose_frame(old.as_ptr(), new.as_ptr(), w, out.as_mut_ptr(), w as i32, h as i32, spec) };
    out
}

#[test]
fn plain_circle_boundary_is_antialiased_and_symmetric() {
    let w = 161usize;
    let h = 161usize;
    let out = plain_compose(w, h, 80.0, 80.0, 40.3);
    let at = |x: usize, y: usize| out[y * w + x];
    let red = 0xFF00_00FFu32;
    let green = 0xFF00_FF00u32;
    // 四个轴向边界像素：像素中心距 = 40.5 → d=0.2 → 覆盖率约 0.3，必须既非纯红也非纯绿且四向一致。
    let right = at(120, 80);
    assert!(right != red && right != green, "boundary must anti-alias: {right:#x}");
    assert_eq!(right, at(39, 80));
    assert_eq!(right, at(80, 120));
    assert_eq!(right, at(80, 39));
    assert_eq!((right >> 24) & 0xFF, 0xFF, "premultiplied alpha must stay opaque");
    let g = (right >> 8) & 0xFF;
    let b = right & 0xFF;
    assert!(g > 50 && g < 110 && b > 140 && b < 210, "expected partial mix of red and green, got g={g} b={b}");
    // 四角 45° 方向像素 (108,108) 同样落在边界上，四象限镜像一致。
    let diag = at(108, 108);
    assert!(diag != red && diag != green);
    assert_eq!(diag, at(51, 108));
    assert_eq!(diag, at(108, 51));
    assert_eq!(diag, at(51, 51));
    // 内侧与外侧至少 1px 的像素保持纯新帧/旧帧。
    assert_eq!(at(107, 107), green);
    assert_eq!(at(111, 111), red);
    assert_eq!(at(80, 80), green);
    assert_eq!(at(0, 0), red);
}

#[test]
fn angle_index_is_antipodal_and_continuous() {
    let mut prev = angle_idx(1.0, 0.0);
    for i in 1..=64 {
        let a = i as f32 / 64.0 * TAU;
        let idx = angle_idx(a.cos() * 50.0, a.sin() * 50.0);
        let opp = angle_idx(-a.cos() * 50.0, -a.sin() * 50.0);
        assert_eq!((idx + LUT_N / 2) & (LUT_N - 1), opp, "opposite direction must map half a turn away");
        let diff = (idx as i32 - prev as i32).abs();
        let diff = diff.min(LUT_N as i32 - diff);
        assert!(diff <= 16, "angle index jumped {diff} between adjacent samples");
        prev = idx;
    }
}

#[test]
fn ring_lut_and_radial_table_are_continuous() {
    for dark in [false, true] {
        let spec = RingSpec { cx: 0.0, cy: 0.0, r: 120.0, max_r: 400.0, p: 0.5, now_ms: 180, scale: 1.8, dark_inside: dark };
        let lut = RingLut::build(&spec);
        for i in 0..LUT_N {
            let j = (i + 1) % LUT_N;
            for layer in 0..4 {
                for c in 0..3 {
                    assert!(lut.col[i][layer][c].is_finite());
                    let jump = (lut.col[i][layer][c] - lut.col[j][layer][c]).abs();
                    assert!(jump < 36.0, "palette discontinuity {jump} at {i} layer {layer} ch {c}");
                }
            }
            assert!(lut.lum[i] >= 0.0 && lut.lum[i] <= 1.0);
        }
        let s = 1.8f32;
        let k = 0.6f32;
        let kin = 0.35 + 0.65 * k;
        let inner_w = 23.0 * s * kin;
        let outer_w = 13.0 * s * kin;
        let table = RadialTable::build(s, k, inner_w, outer_w);
        let (_, a_in) = table.sample(-inner_w, 0.5);
        let (_, a_out) = table.sample(outer_w, 0.5);
        assert!(a_in < 1e-4 && a_out < 1e-4, "radial alpha must vanish at band edges: {a_in}, {a_out}");
        let mut prev = table.sample(-inner_w, 1.0);
        let mut d = -inner_w + 0.5;
        while d <= outer_w {
            let cur = table.sample(d, 1.0);
            let da = (cur.1 - prev.1).abs();
            assert!(da < 0.5, "radial alpha jumped {da} at d={d}");
            prev = cur;
            d += 0.5;
        }
    }
}