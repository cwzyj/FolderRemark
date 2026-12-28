use crate::consts::{CONTENT_PAD_X, SIDEBAR_W};
#[cfg(test)] use crate::consts::{WIN_MIN_H, WIN_MIN_W};


/// 将逻辑尺寸按统一倍率换算后限制在工作区内（保留 margin * scale 的边距，且不小于最小逻辑尺寸）
#[allow(clippy::too_many_arguments)] // 绘制/布局统一签名，参数均为几何或样式标量
pub fn fit_logical_to_work(
    lw: f32, lh: f32, scale: f32, work_w: i32, work_h: i32,
    margin: f32, min_w: f32, min_h: f32,
) -> (f32, f32) {
    let sc = if scale > 0.1 { scale } else { 1.0 };
    let mut w = lw.max(min_w);
    let mut h = lh.max(min_h);
    let avail_w = ((work_w as f32) - margin * sc).max(min_w * sc * 0.75);
    let avail_h = ((work_h as f32) - margin * sc).max(min_h * sc * 0.75);
    let pw = w * sc;
    let ph = h * sc;
    if pw > avail_w || ph > avail_h {
        let k = (avail_w / pw).min(avail_h / ph);
        w = (w * k).max(min_w * 0.75).floor();
        h = (h * k).max(min_h * 0.75).floor();
    }
    (w, h)
}

/// 侧栏宽度固定为 208 逻辑像素，不随窗口拖拽跳档，保证内容区坐标连续、1px 拖拽只移动 1px。
pub fn sidebar_logical_w(_logical_window_w: f32) -> f32 {
    SIDEBAR_W
}

/// 内容区可用逻辑宽度（随窗口宽度连续线性变化，最小窗宽下为 496 逻辑像素）。
pub fn content_logical_layout(logical_window_w: f32) -> (f32, f32) {
    let sw = sidebar_logical_w(logical_window_w);
    let cx = sw + CONTENT_PAD_X;
    let cw = (logical_window_w - cx - CONTENT_PAD_X).max(200.0);
    (cx, cw)
}

pub fn popup_max_width(scale: f32, cfg_max_logical: f32, work_w: i32) -> i32 {
    let sc = if scale > 0.1 { scale } else { 1.0 };
    let cfg_w = (cfg_max_logical * sc).round();
    let screen_cap = (work_w as f32 * 0.42).round();
    cfg_w.min(screen_cap).max((160.0 * sc).round()) as i32
}

/// 浮层窗口最大高度：不超过工作区高度的 60%
pub fn popup_max_height(work_h: i32) -> i32 {
    ((work_h as f32) * 0.60).round().max(120.0) as i32
}

/// 悬停浮窗统一定位公式（纯函数，便于测试）：
/// - 默认锚在光标右下方：水平 +16×scale，垂直 +24×scale；
/// - 右侧放不下先尝试翻到光标左侧（间隔 12×scale），下方放不下翻到上方（间隔 12×scale）；
/// - 翻侧仍放不下（小屏/超宽卡）则夹紧到工作区内，边距 8×scale。
///
/// 返回工作区物理像素坐标 (left, top)。
pub fn place_popup(cx: i32, cy: i32, w: i32, h: i32, scale: f32, area: (i32, i32, i32, i32)) -> (i32, i32) {
    let sc = if scale > 0.2 { scale } else { 1.0 };
    let (wl, wt, sw, sh) = area;
    let margin = (8.0 * sc).round() as i32;
    let gx = (16.0 * sc).round() as i32;
    let gy = (24.0 * sc).round() as i32;
    let flip_x = (12.0 * sc).round() as i32;
    let flip_y = (12.0 * sc).round() as i32;
    let min_l = wl + margin;
    let max_l = (wl + sw - margin - w).max(min_l);
    let min_t = wt + margin;
    let max_t = (wt + sh - margin - h).max(min_t);
    let right_limit = wl + sw - margin;
    let bottom_limit = wt + sh - margin;
    let mut left = cx + gx;
    if left > max_l || left + w > right_limit {
        let alt = cx - flip_x - w;
        left = if alt >= min_l && alt + w <= right_limit { alt } else { max_l };
    }
    left = left.clamp(min_l, max_l);
    let mut top = cy + gy;
    if top > max_t || top + h > bottom_limit {
        let alt = cy - flip_y - h;
        top = if alt >= min_t && alt + h <= bottom_limit { alt } else { max_t };
    }
    top = top.clamp(min_t, max_t);
    (left, top)
}

#[cfg(test)]
mod uiscale_tests {
    use super::*;
    use crate::uiscale::{adaptive_scale_pure, UI_SCALE_MAX, UI_SCALE_MIN};

    #[test]
    fn place_popup_is_deterministic_and_flips_at_edges() {
        let area = (0, 0, 1920, 1040);
        // 屏幕中间：稳定落在光标右下方
        assert_eq!(place_popup(400, 300, 300, 80, 1.0, area), (416, 324));
        // 右边缘：翻到光标左侧
        assert_eq!(place_popup(1800, 300, 300, 80, 1.0, area), (1488, 324));
        // 下边缘：翻到光标上方
        assert_eq!(place_popup(400, 1000, 300, 80, 1.0, area), (416, 908));
        // 右下角同时翻侧
        assert_eq!(place_popup(1800, 1000, 300, 80, 1.0, area), (1488, 908));
        // 高倍缩放间隔同步放大，且始终夹紧在工作区内
        let (l, t) = place_popup(400, 300, 700, 200, 1.6, (0, 0, 1280, 720));
        assert!(l >= 13 && l + 700 <= 1280 - 13);
        assert!(t >= 13 && t + 200 <= 720 - 13);
        // 超宽卡片（大于工作区）也不会跑出左/上边界
        let (l, t) = place_popup(10, 10, 2000, 80, 1.0, area);
        assert_eq!(l, 8);
        assert!(t >= 8 && t <= 34);
    }

    #[test]
    fn scale_follows_dpi_and_logical_density() {
        // 1920x1080@100%：基准
        let s = adaptive_scale_pure(96, 1920, 1080);
        assert!((s - 1.0).abs() < 0.001, "baseline = {}", s);
        // 3840x2160@200%：逻辑工作区仍是 1920x1080，按 2 倍 DPI
        let s = adaptive_scale_pure(192, 3840, 2160);
        assert!((s - 2.0).abs() < 0.001, "4k@200 = {}", s);
        // 2560x1600@200%（逻辑 1280x800）：密度 0.70 -> 下界 0.90，收紧到 1.8
        let s = adaptive_scale_pure(192, 2560, 1600);
        assert!((s - 1.8).abs() < 0.001, "2560x1600@200 = {}", s);
        // 4K@150%（逻辑 2560x1440）：密度 >1，上限 1.25 -> 1.875
        let s = adaptive_scale_pure(144, 3840, 2160);
        assert!((s - 1.875).abs() < 0.01, "4k@150 = {}", s);
        // 1366x768@100%：密度 0.71 -> 下界 0.90（保证小屏中文字号不再过小）
        let s = adaptive_scale_pure(96, 1366, 768);
        assert!((s - 0.9).abs() < 0.001, "1366x768 = {}", s);
        // 极端 DPI 不越界
        assert!(adaptive_scale_pure(480, 7680, 4320) <= UI_SCALE_MAX);
        assert!(adaptive_scale_pure(48, 800, 600) >= UI_SCALE_MIN);
    }

    #[test]
    fn popup_bounds_respect_work_area() {
        let w = popup_max_width(1.6, 380.0, 2560);
        assert_eq!(w, 608);
        let small = popup_max_width(1.6, 680.0, 1366);
        assert!(small <= (1366.0 * 0.42) as i32 + 1);
        assert!(popup_max_height(800) >= 120);
    }

    #[test]
    fn fit_window_inside_work_area() {
        let (lw, lh) = fit_logical_to_work(900.0, 600.0, 1.6, 2560, 1600, 48.0, 760.0, 500.0);
        assert!(lw * 1.6 <= 2560.0 - 48.0 * 1.6 + 2.0);
        assert!(lh * 1.6 <= 1600.0 - 48.0 * 1.6 + 2.0);
        // 空间足够时保持原逻辑尺寸
        let (a, b) = fit_logical_to_work(900.0, 600.0, 1.6, 2560, 1600, 48.0, 760.0, 500.0);
        assert_eq!((a, b), (900.0, 600.0));
    }

    #[test]
    fn responsive_layout_budget() {
        // 侧栏固定 208，无断点跳变；内容区原点固定，宽度随窗口严格 1:1 连续变化
        for lw in [760.0, 899.0, 900.0, 901.0, 1400.0] {
            assert_eq!(sidebar_logical_w(lw), SIDEBAR_W);
        }
        let (cx_min, cw_min) = content_logical_layout(WIN_MIN_W);
        assert!((cw_min - 496.0).abs() < 0.01, "min content width = {cw_min}");
        let (cx_a, cw_a) = content_logical_layout(999.0);
        let (cx_b, cw_b) = content_logical_layout(1000.0);
        assert!((cx_b - cx_a).abs() < 0.01 && (cw_b - cw_a - 1.0).abs() < 0.01);
        assert_eq!(cx_a, cx_min);
        // 最小高度需保证各设置页分组完整可滚动、控件与页脚不重叠（PATH 抽屉展开也不压状态/页脚）
        assert!(WIN_MIN_H >= 580.0);
    }
}
