//! 换肤合成光效层：整窗圆形扩散 + Liquid Glass 极光边缘光（白热软芯 / 冷暖色散晕 / 体积柔光 / 内侧淡回波）。
//!
//! 几何不变量：光效层与「圆内新帧 / 圆外旧帧」共用同一个解析圆（圆心 cx,cy、半径 r，像素中心采样），
//! 圆边界 ±0.5px 内按径向覆盖率线性混合新旧帧，彻底消除硬切楼梯边造成的「不够圆 / 错位」观感。
//! 环带外整行 memcpy；环带内单一距离场 + 1 次查表 + 12 次乘加，不使用逐像素三角函数或除法。
//! 径向层权重与圆周颜色分别在 build 期预算成 1D LUT；暗底加色发光、亮底染色叠透。

use core::f32::consts::{FRAC_PI_2, PI, TAU};

mod lut;
mod radial;
use lut::{RingLut, LUT_N};
use radial::RadialTable;

/// 一帧合成所需的几何、进度与主题参数（从 `GlassReveal` 读取，不持有状态）。
#[derive(Clone, Copy)]
pub(super) struct RingSpec {
    pub cx: f32, pub cy: f32, pub r: f32, pub max_r: f32, pub p: f32,
    pub now_ms: u64, pub scale: f32, pub dark_inside: bool,
}

#[inline]
fn smooth01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    smooth01((x - a) / (b - a))
}

#[inline]
fn pack_rgb(c: [f32; 3]) -> u32 {
    let r = (c[0].clamp(0.0, 255.0) + 0.5) as u32;
    let g = (c[1].clamp(0.0, 255.0) + 0.5) as u32;
    let b = (c[2].clamp(0.0, 255.0) + 0.5) as u32;
    (r << 16) | (g << 8) | b
}

/// 快速 atan2（误差 < 1e-3 rad）→ 512 级圆周索引；驱动平滑连续的极光色带流动。
#[inline]
fn angle_idx(dx: f32, dy: f32) -> usize {
    if dx == 0.0 && dy == 0.0 { return 0; }
    let ax = dx.abs();
    let ay = dy.abs();
    let (z, swap) = if ax >= ay { (ay / ax.max(1e-12), false) } else { (ax / ay.max(1e-12), true) };
    let z2 = z * z;
    let mut ang = z * (0.999_965 + z2 * (-0.330_30 + z2 * (0.180_14 + z2 * (-0.085_13 + z2 * 0.020_835))));
    if swap { ang = FRAC_PI_2 - ang; }
    if dx < 0.0 { ang = PI - ang; }
    if dy < 0.0 { ang = -ang; }
    let u = ang * (1.0 / TAU) + 0.5;
    (((u * LUT_N as f32) as i32) as usize) & (LUT_N - 1)
}

/// 预乘 PArgb 线性混合（cov=0 旧帧，cov=1 新帧）；仅用于圆边界 1px 抗锯齿带。
#[inline]
fn mix_premul(old: u32, new: u32, cov: f32) -> u32 {
    let c = (cov.clamp(0.0, 1.0) * 256.0) as u32;
    let ic = 256 - c;
    let mut out = 0u32;
    for sh in [0u32, 8, 16, 24] {
        let a = ((old >> sh) & 0xFF) * ic;
        let b = ((new >> sh) & 0xFF) * c;
        out |= (((a + b + 128) >> 8) & 0xFF) << sh;
    }
    out
}

/// 亮底染色叠透（预乘 SourceOver）。
#[inline]
fn overlay_tint(base: u32, rgb: u32, a: u32) -> u32 {
    if a == 0 { return base; }
    if a >= 255 { return 0xFF00_0000 | (rgb & 0x00FF_FFFF); }
    let inv = 255 - a;
    let sb = ((rgb & 0xFF) * a + 127) / 255;
    let sg = (((rgb >> 8) & 0xFF) * a + 127) / 255;
    let sr = (((rgb >> 16) & 0xFF) * a + 127) / 255;
    let bb = base & 0xFF;
    let bg = (base >> 8) & 0xFF;
    let br = (base >> 16) & 0xFF;
    let ba = (base >> 24) & 0xFF;
    let ob = (sb + (bb * inv + 127) / 255).min(255);
    let og = (sg + (bg * inv + 127) / 255).min(255);
    let or = (sr + (br * inv + 127) / 255).min(255);
    let oa = (a + (ba * inv + 127) / 255).min(255);
    ob | (og << 8) | (or << 16) | (oa << 24)
}

/// 暗底加色发光：把光直接叠加到预乘基色上，并同步抬高 alpha 保持 PArgb 合法。
#[inline]
fn overlay_add(base: u32, rgb: u32, a: u32) -> u32 {
    if a == 0 { return base; }
    let inv = 255 - a;
    let ba = (base >> 24) & 0xFF;
    let oa = (a + (ba * inv + 127) / 255).min(255);
    let add_b = ((rgb & 0xFF) * a + 127) / 255;
    let add_g = (((rgb >> 8) & 0xFF) * a + 127) / 255;
    let add_r = (((rgb >> 16) & 0xFF) * a + 127) / 255;
    let bb = base & 0xFF;
    let bg = (base >> 8) & 0xFF;
    let br = (base >> 16) & 0xFF;
    let ob = (bb + add_b).min(oa);
    let og = (bg + add_g).min(oa);
    let or = (br + add_r).min(oa);
    ob | (og << 8) | (or << 16) | (oa << 24)
}

#[inline]
fn base_is_dark(base: u32) -> bool {
    let b = base & 0xFF;
    let g = (base >> 8) & 0xFF;
    let r = (base >> 16) & 0xFF;
    r * 2 + g * 5 + b < 1000
}

/// 纯圆内/圆外按径向覆盖率抗锯齿合成（光效未入场或已退场时使用，避免无谓环带扫描）。
/// 圆外整行直接 memcpy 旧帧；圆边 ±0.5px 内逐像素混合，避免大半径浅弧出现台阶/断线。
#[allow(clippy::too_many_arguments)]
unsafe fn compose_plain(
    old: *const u32, new: *const u32, new_stride: usize, out: *mut u32,
    w: usize, h: usize, cx: f32, cy: f32, r: f32,
) {
    let r_hi = (r + 0.5).max(0.0);
    let r_lo = (r - 0.5).max(0.0);
    let r_hi2 = r_hi * r_hi;
    let r_lo2 = r_lo * r_lo;
    for y in 0..h {
        let dy = y as f32 + 0.5 - cy;
        let dy2 = dy * dy;
        let out_row = out.add(y * w);
        if dy2 >= r_hi2 {
            std::ptr::copy_nonoverlapping(old.add(y * w), out_row, w);
            continue;
        }
        let dx_hi = (r_hi2 - dy2).sqrt();
        let l_hi = ((cx - dx_hi - 0.5).ceil() as i32).clamp(0, w as i32) as usize;
        let re_hi = ((cx + dx_hi - 0.5).floor() as i32 + 1).clamp(0, w as i32) as usize;
        if l_hi > 0 { std::ptr::copy_nonoverlapping(old.add(y * w), out_row, l_hi); }
        if re_hi < w { std::ptr::copy_nonoverlapping(old.add(y * w + re_hi), out_row.add(re_hi), w - re_hi); }
        if l_hi >= re_hi { continue; }
        // 完全在 r_lo 内的整段直接拷贝新帧；左右两侧各剩 1~2px 边界像素做覆盖率混合。
        let (l_lo, re_lo) = if dy2 < r_lo2 {
            let dx_lo = (r_lo2 - dy2).sqrt();
            let a = ((cx - dx_lo - 0.5).ceil() as i32).clamp(0, w as i32) as usize;
            let b = ((cx + dx_lo - 0.5).floor() as i32 + 1).clamp(0, w as i32) as usize;
            (a.max(l_hi), b.min(re_hi))
        } else {
            (l_hi, l_hi)
        };
        if l_lo < re_lo {
            std::ptr::copy_nonoverlapping(new.add(y * new_stride + l_lo), out_row.add(l_lo), re_lo - l_lo);
        }
        for &(x0, x1) in &[(l_hi, l_lo), (re_lo, re_hi)] {
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let d = (dx * dx + dy2).sqrt() - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                *out_row.add(x) = mix_premul(*old.add(y * w + x), *new.add(y * new_stride + x), cov);
            }
        }
    }
}

/// 环带内合成单行区间：径向查表权重 + 角向查表四层颜色；圆边界处新旧帧先按覆盖率混合。
#[allow(clippy::too_many_arguments)]
#[inline]
unsafe fn blend_band(
    old_row: *const u32, new_row: *const u32, out_row: *mut u32,
    dy: f32, dy2: f32, cx: f32, r: f32,
    x0: usize, x1: usize, lut: &RingLut, table: &RadialTable,
    alpha_scale: f32, dark_inside: bool,
) {
    for x in x0..x1 {
        let dx = x as f32 + 0.5 - cx;
        let d = (dx * dx + dy2).sqrt() - r;
        let old_px = *old_row.add(x);
        let base = if d <= -0.5 {
            *new_row.add(x)
        } else if d >= 0.5 {
            old_px
        } else {
            mix_premul(old_px, *new_row.add(x), 0.5 - d)
        };
        let idx = angle_idx(dx, dy);
        let (w, alpha) = table.sample(d, lut.lum[idx]);
        if alpha <= 0.004 { *out_row.add(x) = base; continue; }
        let cs = &lut.col[idx];
        let rgb = pack_rgb([
            w[0] * cs[0][0] + w[1] * cs[1][0] + w[2] * cs[2][0] + w[3] * cs[3][0],
            w[0] * cs[0][1] + w[1] * cs[1][1] + w[2] * cs[2][1] + w[3] * cs[3][1],
            w[0] * cs[0][2] + w[1] * cs[1][2] + w[2] * cs[2][2] + w[3] * cs[3][2],
        ]);
        let a = (alpha * alpha_scale).round().clamp(0.0, 255.0) as u32;
        let dark_base = if d < 0.0 { dark_inside } else { base_is_dark(base) };
        *out_row.add(x) = if dark_base { overlay_add(base, rgb, a) } else { overlay_tint(base, rgb, a) };
    }
}

/// 逐行合成：圆内取新帧（保留 alpha）、圆外取旧帧；环带内叠 Liquid Glass 极光边缘光。
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn compose_frame(
    old: *const u32, new: *const u32, new_stride: usize, out: *mut u32,
    w: i32, h: i32, spec: RingSpec,
) {
    let wu = w.max(0) as usize;
    let hu = h.max(0) as usize;
    if wu == 0 || hu == 0 { return; }
    let r = spec.r;
    if r <= 0.0 {
        for y in 0..hu { std::ptr::copy_nonoverlapping(old.add(y * wu), out.add(y * wu), wu); }
        return;
    }
    if r >= spec.max_r {
        for y in 0..hu { std::ptr::copy_nonoverlapping(new.add(y * new_stride), out.add(y * wu), wu); }
        return;
    }
    let s = spec.scale.max(0.4);
    let p = spec.p.clamp(0.0, 1.0);
    let fade_in = smoothstep(0.0, 0.035, p) * (r / (22.0 * s)).clamp(0.0, 1.0);
    let remain = (spec.max_r - r).max(0.0);
    let fade_cover = smoothstep(0.0, 1.0, (remain / (58.0 * s)).clamp(0.0, 1.0));
    let env = fade_in * fade_cover;
    if env <= 0.002 {
        compose_plain(old, new, new_stride, out, wu, hu, spec.cx, spec.cy, r);
        return;
    }
    let lut = RingLut::build(&spec);
    let k = (r / (42.0 * s)).clamp(0.0, 1.0);
    let kin = 0.35 + 0.65 * k;
    let inner_w = 23.0 * s * kin;
    let outer_w = 13.0 * s * kin;
    let table = RadialTable::build(s, k, inner_w, outer_w);
    let alpha_max = if spec.dark_inside { 0.86 } else { 0.66 };
    let alpha_scale = env * alpha_max * 255.0;
    let r_out = r + outer_w;
    let r_out2 = r_out * r_out;
    let r_in = (r - inner_w).max(0.0);
    let r_in2 = r_in * r_in;
    for y in 0..hu {
        let dy = y as f32 + 0.5 - spec.cy;
        let dy2 = dy * dy;
        let old_row = old.add(y * wu);
        let new_row = new.add(y * new_stride);
        let out_row = out.add(y * wu);
        if dy2 >= r_out2 {
            std::ptr::copy_nonoverlapping(old_row, out_row, wu);
            continue;
        }
        let dx_out = (r_out2 - dy2).sqrt();
        let l_out = ((spec.cx - dx_out - 0.5).ceil() as i32).clamp(0, wu as i32) as usize;
        let re_out = ((spec.cx + dx_out - 0.5).floor() as i32 + 1).clamp(0, wu as i32) as usize;
        if l_out >= re_out {
            std::ptr::copy_nonoverlapping(old_row, out_row, wu);
            continue;
        }
        if l_out > 0 { std::ptr::copy_nonoverlapping(old_row, out_row, l_out); }
        if re_out < wu { std::ptr::copy_nonoverlapping(old_row.add(re_out), out_row.add(re_out), wu - re_out); }
        let mut has_inner = false;
        let mut l_in = l_out;
        let mut re_in = re_out;
        if r_in > 0.0 && dy2 < r_in2 {
            let dx_in = (r_in2 - dy2).sqrt();
            let a = ((spec.cx - dx_in - 0.5).ceil() as i32).clamp(0, wu as i32) as usize;
            let b = ((spec.cx + dx_in - 0.5).floor() as i32 + 1).clamp(0, wu as i32) as usize;
            l_in = a.max(l_out);
            re_in = b.min(re_out);
            if l_in < re_in {
                has_inner = true;
                std::ptr::copy_nonoverlapping(new_row.add(l_in), out_row.add(l_in), re_in - l_in);
            }
        }
        if has_inner {
            if l_out < l_in {
                blend_band(old_row, new_row, out_row, dy, dy2, spec.cx, r, l_out, l_in, &lut, &table, alpha_scale, spec.dark_inside);
            }
            if re_in < re_out {
                blend_band(old_row, new_row, out_row, dy, dy2, spec.cx, r, re_in, re_out, &lut, &table, alpha_scale, spec.dark_inside);
            }
        } else {
            blend_band(old_row, new_row, out_row, dy, dy2, spec.cx, r, l_out, re_out, &lut, &table, alpha_scale, spec.dark_inside);
        }
    }
}

#[cfg(test)]
mod tests;