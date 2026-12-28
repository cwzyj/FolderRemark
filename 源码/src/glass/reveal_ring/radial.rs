//! 环带径向层权重表：把 6 层径向光学剖面预计算成 1D 查找表（≤0.5px 步长线性插值）。
//!
//! 设计（Liquid Glass 边缘光）：一条窄而柔的白热芯 + 紧邻的内外色散晕 + 两侧体积柔光 + 内侧淡回波。
//! 不再使用细霓虹线 / 离散彗星拖尾：所有层都是 C1 连续的宽钟形，色相由圆周 LUT 提供。
//! 每个采样点存两份归一化权重：lum=0（暗弧）/ lum=1（亮弧）与各自的 alpha 总强度；
//! 逐像素按当前角向亮度线性插值，12 次乘加直接得到颜色，无需逐像素开方后再除总和。

const MAX_SAMPLES: usize = 512;

/// 单个径向位置的四层原始权重：core=白热芯，outer=外缘冷晕，inner=内缘暖晕，wash=体积晕+回波。
#[inline]
fn raw_layers(d: f32, s: f32, k: f32, lum: f32) -> [f32; 4] {
    let mut w = [0.0f32; 4];
    let kin = 0.35 + 0.65 * k;

    // 1) 白热芯：中心略偏新帧内侧，半宽约 1.35*s；亮弧更亮，暗弧保留柔和细芯。
    let cw = 1.35 * s * (0.85 + 0.15 * k);
    let tc = (d + 0.08 * s) / cw;
    if tc > -1.0 && tc < 1.0 {
        let u = 1.0 - tc * tc;
        w[0] += (0.50 + 0.30 * lum) * u * u * u.sqrt();
    }

    // 2) 外缘冷色散晕：紧贴外侧，半宽约 4.6*s*kin，保留饱满色相。
    let to = (d - 2.4 * s * kin) / (4.6 * s * kin);
    if to > -1.0 && to < 1.0 {
        let u = 1.0 - to * to;
        w[1] += 0.34 * (0.82 + 0.18 * lum) * u * u;
    }

    // 3) 内缘暖色散晕：伸进新帧一侧，半宽约 5.8*s*kin，让圆内像被光透过的玻璃。
    let ti = (d + 3.2 * s * kin) / (5.8 * s * kin);
    if ti > -1.0 && ti < 1.0 {
        let u = 1.0 - ti * ti;
        w[2] += 0.36 * (0.78 + 0.22 * lum) * u * u;
    }

    // 4) 体积柔光：内侧淡晕 + 外侧淡晕 + 一条更靠里的宽回波，全部并入 wash 层（权重刻意压低，保持色带通透）。
    let tw = (d + 9.5 * s * kin) / (13.0 * s * kin);
    if tw > -1.0 && tw < 1.0 {
        let u = 1.0 - tw * tw;
        w[3] += 0.12 * (0.80 + 0.20 * lum) * u * u * (0.55 + 0.45 * u);
    }
    let two = (d - 5.0 * s * kin) / (7.5 * s * kin);
    if two > -1.0 && two < 1.0 {
        let u = 1.0 - two * two;
        w[3] += 0.08 * (0.84 + 0.16 * lum) * u * u;
    }
    let echo = -13.0 * s * k;
    let te = (d - echo) / (6.0 * s * kin);
    if te > -1.0 && te < 1.0 {
        let u = 1.0 - te * te;
        w[3] += 0.09 * (0.45 + 0.55 * k) * (0.75 + 0.25 * lum) * u * u;
    }
    w
}

#[inline]
fn normalize(raw: [f32; 4]) -> ([f32; 4], f32) {
    let sum = raw[0] + raw[1] + raw[2] + raw[3];
    if sum <= 1e-6 {
        return ([0.0; 4], 0.0);
    }
    let inv = 1.0 / sum;
    ([raw[0] * inv, raw[1] * inv, raw[2] * inv, raw[3] * inv], sum)
}

/// 每项 5 个 f32：前 4 个是归一化颜色权重，第 5 个是 alpha 总强度（lum=0 基值 + lum 增量）。
pub(super) struct RadialTable {
    base: [[f32; 5]; MAX_SAMPLES],
    delta: [[f32; 5]; MAX_SAMPLES],
    n: usize,
    d0: f32,
    inv_step: f32,
}

impl RadialTable {
    pub fn build(s: f32, k: f32, inner_w: f32, outer_w: f32) -> Self {
        let mut out = Self {
            base: [[0.0; 5]; MAX_SAMPLES],
            delta: [[0.0; 5]; MAX_SAMPLES],
            n: MAX_SAMPLES,
            d0: -inner_w,
            inv_step: 1.0,
        };
        let band = inner_w + outer_w;
        let step = (band / (MAX_SAMPLES - 2) as f32).max(0.5);
        out.inv_step = 1.0 / step;
        out.n = ((band * out.inv_step).ceil() as usize + 2).min(MAX_SAMPLES);
        for j in 0..out.n {
            let d = out.d0 + j as f32 * step;
            let (n0, sum0) = normalize(raw_layers(d, s, k, 0.0));
            let (n1, sum1) = normalize(raw_layers(d, s, k, 1.0));
            out.base[j] = [n0[0], n0[1], n0[2], n0[3], sum0];
            out.delta[j] = [n1[0] - n0[0], n1[1] - n0[1], n1[2] - n0[2], n1[3] - n0[3], sum1 - sum0];
        }
        out
    }

    /// 返回 `(4 层归一化颜色权重, alpha 总强度)`，d 为到圆边界的径向偏移（px，内负外正）。
    #[inline]
    pub fn sample(&self, d: f32, lum: f32) -> ([f32; 4], f32) {
        let pos = ((d - self.d0) * self.inv_step).clamp(0.0, (self.n - 2) as f32);
        let i = pos as usize;
        let f = pos - i as f32;
        let b0 = &self.base[i];
        let b1 = &self.base[i + 1];
        let d0 = &self.delta[i];
        let d1 = &self.delta[i + 1];
        let mut w = [0.0f32; 4];
        for c in 0..4 {
            let base = b0[c] + (b1[c] - b0[c]) * f;
            let delta = d0[c] + (d1[c] - d0[c]) * f;
            w[c] = base + delta * lum;
        }
        let ab = b0[4] + (b1[4] - b0[4]) * f;
        let ad = d0[4] + (d1[4] - d0[4]) * f;
        (w, ab + ad * lum)
    }
}