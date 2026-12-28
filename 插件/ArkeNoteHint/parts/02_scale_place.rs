static CONTROL_HWND: AtomicIsize = AtomicIsize::new(0);
static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static HOTKEY_FLAG: AtomicBool = AtomicBool::new(false);
static WANT_GEN: AtomicU64 = AtomicU64::new(0);

/// 统一自适应缩放倍率（与主程序 uiscale.rs 公式完全一致）：
/// DPI/96 × clamp(sqrt(逻辑工作区面积 / (1920×1080)), 0.80, 1.25)，总范围 0.75..=3.0。
/// 让卡片在高分屏/大屏/小屏/不同放大倍率下观感一致。
fn adaptive_scale_pure(dpi: u32, work_w: i32, work_h: i32) -> f32 {
    let dpi = if dpi == 0 { 96 } else { dpi };
    let dpi_scale = (dpi as f32 / 96.0).clamp(0.75, 3.0);
    let (ww, wh) = if work_w > 0 && work_h > 0 { (work_w as f32, work_h as f32) } else { (1920.0, 1080.0) };
    let lw = ww / dpi_scale;
    let lh = wh / dpi_scale;
    let density = ((lw * lh) / (1920.0 * 1080.0)).sqrt();
    (dpi_scale * density.clamp(0.80, 1.25)).clamp(0.75, 3.0)
}

/// 主屏工作区尺寸（物理像素）：优先 SPI_GETWORKAREA，失败退回屏幕尺寸
fn primary_work_size() -> (i32, i32) {
    unsafe {
        let mut rc = RECT::default();
        if SystemParametersInfoW(0x0030 /*SPI_GETWORKAREA*/, 0, &mut rc as *mut RECT as *mut c_void, 0) != 0 {
            let w = (rc.right - rc.left).max(1);
            let h = (rc.bottom - rc.top).max(1);
            if w > 0 && h > 0 { return (w, h); }
        }
        (GetSystemMetrics(0).max(1), GetSystemMetrics(1).max(1))
    }
}

/// 指定屏幕坐标所在显示器的工作区（物理像素）：(left, top, width, height)
/// 与主程序 uiscale::work_area_for_point 一致；多屏/负坐标/任务栏在左或顶部时也能正确落位
fn work_area_for_point(x: i32, y: i32) -> (i32, i32, i32, i32) {
    unsafe {
        let hm = MonitorFromPoint(POINT { x, y }, 2 /*MONITOR_DEFAULTTONEAREST*/);
        if !hm.is_null() {
            let mut mi = MONITORINFO::default();
            mi.cb_size = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hm, &mut mi) != 0 {
                let w = (mi.rc_work.right - mi.rc_work.left).max(1);
                let h = (mi.rc_work.bottom - mi.rc_work.top).max(1);
                return (mi.rc_work.left, mi.rc_work.top, w, h);
            }
        }
        let (ww, wh) = primary_work_size();
        (0, 0, ww, wh)
    }
}

/// 指定坐标所在显示器的有效 DPI（PerMonitorV2）；失败时回退 96
fn monitor_dpi(x: i32, y: i32) -> u32 {
    unsafe {
        let hm = MonitorFromPoint(POINT { x, y }, 2 /*MONITOR_DEFAULTTONEAREST*/);
        if !hm.is_null() {
            let mut dx = 0u32;
            let mut dy = 0u32;
            if GetDpiForMonitor(hm, 0 /*MDT_EFFECTIVE_DPI*/, &mut dx, &mut dy) == 0 && dx > 0 {
                return dx;
            }
        }
        96
    }
}

/// 按光标所在显示器实时计算统一倍率（与主程序 uiscale::scale_for_point 完全一致），
/// 不再在启动时只按主屏算一次，换显示器/改分辨率/改缩放后会随当前位置变化。
fn scale_for_point(x: i32, y: i32) -> f32 {
    let (_, _, ww, wh) = work_area_for_point(x, y);
    adaptive_scale_pure(monitor_dpi(x, y), ww, wh)
}

/// 卡片统一最大宽度（物理像素）：不超过逻辑上限 380×s 与当前显示器工作区宽度的 42%
fn popup_max_w_px(s: f32, work_w: i32) -> i32 {
    let sc = if s > 0.2 { s } else { 1.0 };
    let cfg_w = (shared_cfg().max_w * sc).round();
    let screen_cap = (work_w.max(1) as f32 * 0.42).round();
    cfg_w.min(screen_cap).max((160.0 * sc).round()) as i32
}

/// 悬停卡统一定位公式（与主程序 uiscale::place_popup 完全一致）：
/// 默认光标右下 (+16,+24)×s；右/下放不下翻到左侧/上方 (-12,-12)×s；仍放不下夹紧到工作区（边距 8×s）
fn place_popup_formula(cx: i32, cy: i32, w: i32, h: i32, s: f32) -> (i32, i32) {
    let s = if s > 0.2 { s } else { 1.0 };
    let (wl, wt, sw, sh) = work_area_for_point(cx, cy);
    let margin = (8.0 * s).round() as i32;
    let gx = (16.0 * s).round() as i32;
    let gy = (24.0 * s).round() as i32;
    let fx = (12.0 * s).round() as i32;
    let fy = (12.0 * s).round() as i32;
    let min_l = wl + margin;
    let max_l = (wl + sw - margin - w).max(min_l);
    let min_t = wt + margin;
    let max_t = (wt + sh - margin - h).max(min_t);
    let right_limit = wl + sw - margin;
    let bottom_limit = wt + sh - margin;
    let mut left = cx + gx;
    if left > max_l || left + w > right_limit {
        let alt = cx - fx - w;
        left = if alt >= min_l && alt + w <= right_limit { alt } else { max_l };
    }
    left = left.clamp(min_l, max_l);
    let mut top = cy + gy;
    if top > max_t || top + h > bottom_limit {
        let alt = cy - fy - h;
        top = if alt >= min_t && alt + h <= bottom_limit { alt } else { max_t };
    }
    top = top.clamp(min_t, max_t);
    (left, top)
}
