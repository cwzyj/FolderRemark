//! 圆形换肤的临界阻尼弹簧运动核：位移与径向速度全程连续，支持任意时刻可逆重定向。

/// 临界阻尼弹簧固有频率（1/ms）：单次切换约 0.7s 收敛，速度不过冲；中途重定向保留当前半径与速度，
/// 反转时先自然减速再回卷，不会出现 out_cubic 的「瞬间变速」。
const SPRING_W: f32 = 0.013;
/// 收敛判据换算成像素：距目标 ≤1px 且径向速度 ≤0.04px/ms 即视为停稳。
const SETTLE_PX: f32 = 1.0;
const SETTLE_VPX: f32 = 0.04;

pub(super) struct RevealSpring {
    t0: u64,
    p0: f32,
    v0: f32,
    p_to: f32,
}

impl RevealSpring {
    pub fn new() -> Self {
        Self { t0: 0, p0: 0.0, v0: 0.0, p_to: 1.0 }
    }

    pub fn reset(&mut self) {
        self.t0 = 0;
        self.p0 = 0.0;
        self.v0 = 0.0;
        self.p_to = 1.0;
    }

    pub fn start(&mut self, now: u64) {
        self.t0 = now;
        self.p0 = 0.0;
        self.v0 = 0.0;
        self.p_to = 1.0;
    }

    #[inline]
    pub fn to_inside(&self) -> bool { self.p_to > 0.5 }

    #[inline]
    pub fn target(&self) -> f32 { self.p_to }

    /// t 毫秒后的临界阻尼弹簧位移：x(t) = p_to + (d0 + (v0 + w·d0)·t)·e^(-w·t)。
    #[inline]
    fn raw_p(&self, now: u64) -> f32 {
        let t = now.saturating_sub(self.t0) as f32;
        let d0 = self.p0 - self.p_to;
        let e = (-SPRING_W * t).exp();
        self.p_to + (d0 + (self.v0 + SPRING_W * d0) * t) * e
    }

    /// 对应径向速度（进度/ms）：v(t) = (v0 - w·(v0 + w·d0)·t)·e^(-w·t)。
    #[inline]
    fn raw_v(&self, now: u64) -> f32 {
        let t = now.saturating_sub(self.t0) as f32;
        let d0 = self.p0 - self.p_to;
        let k = self.v0 + SPRING_W * d0;
        (self.v0 - SPRING_W * k * t) * (-SPRING_W * t).exp()
    }

    /// 以当前时刻的半径进度和速度重设弹簧初值（重定向 / 首帧上屏后对齐时钟共用）。
    pub fn rebase(&mut self, now: u64) {
        let p = self.raw_p(now).clamp(0.0, 1.0);
        let mut v = self.raw_v(now);
        if (p <= 0.0 && v < 0.0) || (p >= 1.0 && v > 0.0) { v = 0.0; }
        self.p0 = p;
        self.v0 = v;
        self.t0 = now;
    }

    /// 动画中切换逻辑目标：以即时半径和径向速度为新初值继续弹簧推进，位移与速度同时连续。
    pub fn retarget(&mut self, now: u64, expand: bool) {
        self.rebase(now);
        self.p_to = if expand { 1.0 } else { 0.0 };
    }

    #[inline]
    pub fn p(&self, now: u64) -> f32 {
        self.raw_p(now).clamp(0.0, 1.0)
    }

    /// 停稳判定按像素误差与像素速度换算，保证圆真正盖住最远角、收尾无肉眼可见跳变。
    pub fn finished(&self, now: u64, max_r: f32) -> bool {
        if now <= self.t0 { return false; }
        let scale = max_r.max(1.0);
        let perr = (self.raw_p(now) - self.p_to).abs() * scale;
        let verr = self.raw_v(now).abs() * scale;
        perr <= SETTLE_PX && verr <= SETTLE_VPX
    }
}