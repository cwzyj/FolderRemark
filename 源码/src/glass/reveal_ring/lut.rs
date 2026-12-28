//! 环形光效的圆周色彩/亮度 LUT（512 项，每帧构建一次，零堆分配）。
//!
//! 观感目标（参考 iOS 27.3 Siri 边缘光 / Liquid Glass 折射光，而非细线霓虹或离散彗星）：
//! - 一整圈连续柔和的极光色带：冰青→天蓝→长春花蓝→紫→玫粉→杏橙→薄荷，再回到冰青；
//! - 两条速度/方向不同的宽波制造缓慢呼吸的明暗流动，再叠微弱高频微光，避免「三颗点在跑」的廉价感；
//! - 色带相位随圆周做低频有机扭曲（liquid warp），让流动像液体而不是规则旋转的色轮；
//! - 每个角向槽位预计算 4 层颜色（白热芯 / 外缘冷色散 / 内缘暖色散 / 柔和体积晕），
//!   逐像素只做 4 次查表 + 12 次乘加，无三角函数、无逐像素调色。

use super::RingSpec;
use core::f32::consts::TAU;

pub(super) const LUT_N: usize = 512;

/// 7 色循环极光色板（RGB 0..255）。暖色段只占约 3/7，整体保持冷调高级感。
const DARK_STOPS: [[f32; 3]; 7] = [
    [98.0, 226.0, 255.0],   // 冰青
    [86.0, 164.0, 255.0],   // 天蓝
    [124.0, 126.0, 255.0],  // 长春花蓝
    [184.0, 116.0, 252.0],  // 紫
    [255.0, 126.0, 190.0],  // 玫粉
    [255.0, 184.0, 132.0],  // 杏橙
    [128.0, 236.0, 206.0],  // 薄荷
];

/// 亮底（浅色主题新帧）用更深一档的色板：叠透在浅玻璃上仍然清晰有色，不被白底冲淡。
const LIGHT_STOPS: [[f32; 3]; 7] = [
    [52.0, 172.0, 224.0],
    [58.0, 118.0, 228.0],
    [104.0, 92.0, 230.0],
    [158.0, 84.0, 216.0],
    [224.0, 86.0, 152.0],
    [228.0, 140.0, 74.0],
    [72.0, 190.0, 156.0],
];

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// 周期 Catmull-Rom 采样色板：跨色标一阶连续，没有线性插值的折角/色带断层。
#[inline]
fn palette(u: f32, stops: &[[f32; 3]; 7]) -> [f32; 3] {
    let x = u.rem_euclid(1.0) * 7.0;
    let j = (x as usize).min(6);
    let t = x - j as f32;
    let t2 = t * t;
    let t3 = t2 * t;
    let p0 = stops[(j + 6) % 7];
    let p1 = stops[j];
    let p2 = stops[(j + 1) % 7];
    let p3 = stops[(j + 2) % 7];
    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let v = 0.5 * ((2.0 * p1[c])
            + (-p0[c] + p2[c]) * t
            + (2.0 * p0[c] - 5.0 * p1[c] + 4.0 * p2[c] - p3[c]) * t2
            + (-p0[c] + 3.0 * p1[c] - 3.0 * p2[c] + p3[c]) * t3);
        out[c] = v.clamp(0.0, 255.0);
    }
    out
}

/// 单个角向槽位的四层颜色：0=白热芯 1=外缘冷色散 2=内缘暖色散 3=柔和体积晕。
pub(super) struct RingLut {
    pub col: [[[f32; 3]; 4]; LUT_N],
    pub lum: [f32; LUT_N],
}

impl RingLut {
    pub(super) fn build(spec: &RingSpec) -> Self {
        let stops = if spec.dark_inside { &DARK_STOPS } else { &LIGHT_STOPS };
        let t = spec.now_ms as f32 * 0.001;
        // 两条主波方向相反（圈/秒）：亮区缓慢沿圆周巡游，且同时存在两个宽峰，不出现离散彗头。
        let flow_a = t * 0.034;
        let flow_b = t * 0.021;
        let color_phase = t * 0.026;
        let mut out = Self { col: [[[0.0; 3]; 4]; LUT_N], lum: [0.0; LUT_N] };
        for i in 0..LUT_N {
            let u = i as f32 / LUT_N as f32;
            // 低频有机扭曲：把色带边界揉成液体弧线，仍保持 0..1 周期连续。
            let warp = 0.030 * (TAU * (2.0 * u + flow_b * 0.6)).sin()
                + 0.014 * (TAU * (3.0 * u - flow_a * 0.5)).sin();
            let cu = (u - color_phase + warp).rem_euclid(1.0);
            let w1 = 0.5 + 0.5 * (TAU * (u - flow_a)).cos();
            let w2 = 0.5 + 0.5 * (TAU * (2.0 * u + flow_b)).cos();
            let lum = (0.40 + 0.40 * w1 + 0.20 * w2).clamp(0.0, 1.0);
            let shimmer = 0.045 * (TAU * (7.0 * u + t * 0.21)).sin()
                + 0.025 * (TAU * (11.0 * u - t * 0.17)).sin();
            let hot = ((lum + shimmer - 0.48) / 0.52).clamp(0.0, 1.0);
            let cm = palette(cu, stops);
            // 色相沿径向轻微错位（外冷内暖）+ 固定棱镜偏色，形成玻璃折射的层次而不是硬色边。
            let co = mix3(palette(cu + 0.055, stops), [104.0, 224.0, 255.0], 0.16);
            let ci = mix3(palette(cu - 0.070, stops), [255.0, 148.0, 210.0], 0.14);
            let core = mix3(mix3(cm, [255.0, 246.0, 255.0], 0.50 + 0.22 * hot), [255.0, 255.0, 255.0], 0.16 * hot);
            let mut wash = mix3(cm, [255.0, 255.0, 255.0], 0.14);
            if !spec.dark_inside {
                // 浅色底的白雾感会降低对比，不加白，保持色带清晰有色。
                wash = mix3(wash, cm, 0.5);
            }
            out.col[i] = [core, co, ci, wash];
            out.lum[i] = lum;
        }
        out
    }
}