//! 离屏浮层几何碰撞扫描：覆盖悬停卡、快捷搜索浮窗、钉住卡三类独立浮窗。
//! 不创建真实 HWND，仅用统一 place_popup 公式验证在典型工作区×DPI 缩放×边缘光标下不会越出工作区。
use crate::uiscale::{place_popup, popup_max_height, popup_max_width};

pub fn scan_popup_bounds() -> (usize, Vec<String>) {
    // (名称, 逻辑宽, 逻辑高)
    let kinds = [("悬停卡", 420.0f32, 190.0f32), ("快捷搜索", 640.0f32, 420.0f32), ("钉住卡", 360.0f32, 280.0f32)];
    let areas = [(0, 0, 1366, 728), (-1920, 0, 1920, 1040), (0, 0, 2560, 1400), (0, 0, 3840, 2100)];
    let scales = [0.8f32, 1.0, 1.25, 1.5, 1.75, 2.0];
    let mut cases = 0usize;
    let mut issues = Vec::new();
    for &area in &areas {
        let (wl, wt, sw, sh) = area;
        for &(kind, lw, lh) in &kinds {
            for &sc in &scales {
                let pad = ((16.0 * sc).round() as i32).max(1);
                let w = popup_max_width(sc, lw, sw).min((sw - pad).max(1));
                let h = ((lh * sc).round() as i32).min(popup_max_height(sh)).min((sh - pad).max(1));
                let pts = [
                    (wl + sw / 2, wt + sh / 2),
                    (wl + 1, wt + 1),
                    (wl + sw - 1, wt + sh - 1),
                    (wl + sw / 2, wt + sh - 1),
                    (wl + sw - 1, wt + sh / 2),
                ];
                let margin = (8.0 * sc).round() as i32;
                for (cx, cy) in pts {
                    cases += 1;
                    let (l, t) = place_popup(cx, cy, w, h, sc, area);
                    let ok = l >= wl + margin && l + w <= wl + sw - margin
                        && t >= wt + margin && t + h <= wt + sh - margin;
                    if !ok {
                        issues.push(format!("{kind} sc={sc} area={area:?} cursor=({cx},{cy}) popup=({l},{t},{w}x{h}) margin={margin}"));
                    }
                }
            }
        }
    }
    (cases, issues)
}