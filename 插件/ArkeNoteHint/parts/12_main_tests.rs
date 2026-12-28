fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cls = wide(WND_CLASS);
    if args.iter().any(|a| a == "--quit") {
        unsafe {
            let t = wide(CTRL_TITLE);
            let h = FindWindowW(cls.as_ptr(), t.as_ptr());
            if !h.is_null() { PostMessageW(h, WM_CLOSE, 0, 0); }
        }
        return;
    }
    unsafe {
        let t = wide(CTRL_TITLE);
        if !FindWindowW(cls.as_ptr(), t.as_ptr()).is_null() { return; }
    }
    let mutex_name = wide("Local\\ArkeNoteHintSingleInstance");
    let mtx = unsafe { CreateMutexW(ptr::null_mut(), 1, mutex_name.as_ptr()) };
    unsafe { if GetLastError() == 183 { if !mtx.is_null() { CloseHandle(mtx); } return; } }

    unsafe {
        // PerMonitorV2：与 Arke 本体一致按物理像素 1:1 渲染，避免被 DWM 当作低 DPI 窗口位图放大发糊
        SetProcessDpiAwarenessContext(-4);
        SetProcessDPIAware();
        timeBeginPeriod(1);
    }
    // 不再缓存启动时的主屏倍率：每次弹卡按光标所在显示器实时计算（见 show_tip / scale_for_point）

    let (tx, rx) = mpsc::channel::<UiJob>();
    let _ = UI_TX.set(tx);
    let _ = UI_RX.set(Mutex::new(rx));

    let hinst = unsafe { GetModuleHandleW(ptr::null()) };
    let mut wc = WNDCLASSEXW {
        cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0x0020, // CS_HREDRAW? 保持与原版一致的 0x20（CS_HREDRAW 值不同也无碍，不刷新背景）
        lpfn_wndproc: wnd_proc as *const () as usize,
        cb_cls_extra: 0, cb_wnd_extra: 0,
        h_instance: hinst, h_icon: ptr::null_mut(), h_cursor: ptr::null_mut(), hbr_background: ptr::null_mut(),
        lpsz_menu_name: ptr::null(), lpsz_class_name: cls.as_ptr(), h_icon_sm: ptr::null_mut(),
    };
    wc.style = 0;
    unsafe { RegisterClassExW(&wc); }

    let t_ctrl = wide(CTRL_TITLE);
    let t_ov = wide(OVERLAY_TITLE);
    let control = unsafe { CreateWindowExW(0, cls.as_ptr(), t_ctrl.as_ptr(), 0x8000_0000, 0, 0, 0, 0, ptr::null_mut(), ptr::null_mut(), hinst, ptr::null_mut()) };
    if control.is_null() { return; }
    CONTROL_HWND.store(control as isize, Ordering::SeqCst);

    let exstyle = 0x0000_0080 | 0x0000_0008 | 0x0800_0000 | 0x0008_0000; // 卡片可点击直接编辑 + LAYERED 玻璃微透明
    let overlay = unsafe { CreateWindowExW(exstyle, cls.as_ptr(), t_ov.as_ptr(), 0x8000_0000, 0, 0, 10, 10, ptr::null_mut(), ptr::null_mut(), hinst, ptr::null_mut()) };
    if overlay.is_null() { return; }
    OVERLAY_HWND.store(overlay as isize, Ordering::SeqCst);

    let cone_cls_name = wide("ArkeNoteConeLayer");
    let mut wc_cone = WNDCLASSEXW {
        cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0,
        lpfn_wndproc: cone_layer_proc as *const () as usize,
        cb_cls_extra: 0, cb_wnd_extra: 0,
        h_instance: hinst, h_icon: ptr::null_mut(), h_cursor: ptr::null_mut(), hbr_background: ptr::null_mut(),
        lpsz_menu_name: ptr::null(), lpsz_class_name: cone_cls_name.as_ptr(), h_icon_sm: ptr::null_mut(),
    };
    wc_cone.cb_size = std::mem::size_of::<WNDCLASSEXW>() as u32;
    unsafe {
        RegisterClassExW(&wc_cone);
        let cex = 0x0008_0000u32 | 0x0000_0020 | 0x0800_0000 | 0x0000_0080; // LAYERED|TRANSPARENT|NOACTIVATE|TOOLWINDOW
        let cw = CreateWindowExW(cex, cone_cls_name.as_ptr(), ptr::null(), 0x8000_0000, -32000, -32000, 10, 10, ptr::null_mut(), ptr::null_mut(), hinst, ptr::null_mut());
        CONE_HWND.store(cw as isize, Ordering::SeqCst);
    }

    unsafe { RegisterHotKey(control, 1, 0x0002 | 0x0001 | 0x4000, 0x4E); }

    thread::spawn(state_poller);
    thread::spawn(hover_worker);

    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        timeEndPeriod(1);
        if !mtx.is_null() { CloseHandle(mtx); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plug_cone_geometry_and_near_corners() {
        let card = (600, 100, 900, 400);
        let (b, c) = cone_near_corners(card, (150, 220));
        assert_eq!((b, c), ((600, 100), (600, 400)));
        assert!(cone_in_triangle((380, 250), (150, 220), b, c));
        assert!(!cone_in_triangle((550, 80), (150, 220), b, c));
        assert_eq!(cone_near_corners(card, (950, 250)), ((900, 100), (900, 400)));
        assert_eq!(cone_near_corners(card, (700, 50)), ((600, 100), (900, 100)));
        assert_eq!(cone_near_corners(card, (700, 500)), ((600, 400), (900, 400)));
        assert!(!cone_in_triangle((5, 5), (0, 0), (5, 5), (10, 10)));
    }
    #[test]
    fn plug_cone_diagonal_both_near_edges() {
        let card = (600, 400, 900, 700);
        let o = (500, 250);
        let (b, c) = cone_near_corners(card, o);
        assert_eq!((b, c), ((900, 400), (600, 700)));
        assert!(cone_in_triangle((625, 400), o, b, c));
        for k in 1..=8 {
            let p = (o.0 + (750 - o.0) * k / 10, o.1 + (550 - o.1) * k / 10);
            assert!(cone_in_triangle(p, o, b, c), "plug diagonal step {} {:?}", k, p);
        }
        assert!(!cone_in_triangle((960, 320), o, b, c));
        assert_eq!(cone_near_corners(card, (1000, 250)), ((600, 400), (900, 700)));
        assert_eq!(cone_near_corners(card, (500, 850)), ((900, 700), (600, 400)));
        assert_eq!(cone_near_corners(card, (1000, 850)), ((600, 700), (900, 400)));
        let mut ct = ConeTrack::new(o, 100);
        assert_eq!(ct.update((625, 400), card, 140), ConeAct::Keep);
    }
    #[test]
    fn plug_cache_and_cone_helpers() {
        let o = (500, 250);
        let mut ct = ConeTrack::new(o, 10);
        assert_eq!(ct.update((560, 320), (600, 400, 900, 700), 20), ConeAct::Keep);
        assert_eq!(ct.corners(), cone_near_corners((600, 400, 900, 700), o));
        // 移到 AABB 之外立即 SwitchNow
        assert_eq!(ct.update((1300, 1300), (600, 400, 900, 700), 30), ConeAct::SwitchNow);
        // 卡片移动后顶点缓存随之更新
        let mut ct2 = ConeTrack::new(o, 10);
        assert_eq!(ct2.update((570, 330), (700, 420, 1000, 720), 20), ConeAct::Keep);
        assert_eq!(ct2.corners(), cone_near_corners((700, 420, 1000, 720), o));
    }
    #[test]
    fn plug_cone_dwell_300ms_and_exit() {
        let card = (600, 100, 900, 400);
        let mut cone = ConeTrack::new((150, 250), 100);
        assert_eq!(cone.update((380, 250), card, 120), ConeAct::Keep);
        assert_eq!(cone.update((381, 250), card, 320), ConeAct::Keep); // 299ms 微动不重置
        assert_eq!(cone.update((381, 250), card, 420), ConeAct::DwellSwitch); // 从 120ms 起满 300ms
        assert!(!cone.active);
        let mut c2 = ConeTrack::new((150, 250), 0);
        assert_eq!(c2.update((610, 410), card, 10), ConeAct::SwitchNow);
        assert_eq!(c2.update((380, 250), card, 11), ConeAct::Inactive);
    }
    #[test]
    fn plug_sanitize_collapses_space() {
        assert_eq!(sanitize_note_local("  测试 \r\n 备注 \t 内容  "), "测试 备注 内容");
        assert_eq!(sanitize_note_local("   "), "");
    }
    #[test]
    fn plug_hover_tip_pure_text_without_footer() {
        let (_, _, sw, _) = work_area_for_point(0, 0);
        let (_w, h, pad_x, pad_y, body_h) = measure_tip("简短备注文字", true, 1.0, sw);
        assert_eq!(h, body_h + pad_y * 2, "hover card must have no footer hint bar");
        assert_eq!(pad_x, 12, "hover padding matches main default 12px");
        assert_eq!(pad_y, 10, "hover padding matches main default 10px");
    }
    #[test]
    fn plug_hover_size_matches_main_formula_and_caps_long_notes() {
        let (_, _, sw, _) = work_area_for_point(0, 0);
        let s = 1.0f32;
        // 短备注：宽度落在主程序同款 238..=380 逻辑像素区间
        let (w1, _h1, _, _, _) = measure_tip("短备注", true, s, sw);
        assert!(w1 >= 238 && w1 <= 380, "short card width={w1} should match main range");
        // 超长备注：宽度不超过 380×s，正文高度不超过 10 行，不会把卡片撑出屏幕
        let long = "很长的备注内容 ".repeat(300);
        let (w2, h2, _px, py, body_h) = measure_tip(&long, true, s, sw);
        assert!(w2 <= 380, "long card width={w2} must be capped at 380");
        let line_h = (14.0f32 * 1.42).ceil() as i32;
        assert!(body_h <= line_h * 10, "hover body capped at 10 lines, got {body_h}");
        assert_eq!(h2, body_h + py * 2);
        // 小屏/高倍缩放：宽度同时受工作区 42% 限制
        let (w3, _, _, _, _) = measure_tip(&long, true, 2.0, 1280);
        assert!(w3 <= (1280.0f32 * 0.42).round() as i32, "width={w3} must respect 42% work area cap");
    }
    #[test]
    fn plug_edit_box_covers_full_body_and_click_maps_to_caret() {
        let o = OvState {
            text: "x".into(), visible: true, w: 400, h: 100, pad_x: 24, pad_y: 16, body_h: 20, mode: "hover",
            folder: "x".into(), editing: true, edit: ptr::null_mut(), edit_brush: ptr::null_mut(),
            pre_edit_h: 100, pre_edit_w: 400, flash: String::new(), flash_ok: true,
            edit_started_ms: 0, scale: 1.0,
        };
        let er = edit_box_rect(&o);
        assert_eq!(er.left, o.pad_x);
        assert_eq!(er.right, o.w - o.pad_x, "edit spans full text width, no pin gutter");
        assert_eq!(er.top, o.pad_y, "edit overlays original text top");
        assert!(er.bottom >= o.pad_y + o.body_h);
        // 点击文字中段 → 相对输入框的 lParam（屏幕 x=100, y=21 → 本地 x=76, y=5）
        assert_eq!(edit_click_lparam(er, 100, 21), Some((5 << 16) | 76));
        assert_eq!(edit_click_lparam(er, 10, 21), None);
    }
    #[test]
    fn plug_popup_place_formula_fixed_gap_and_edges() {
        let (wl, wt, sw, sh) = work_area_for_point(400, 300);
        let s = 1.0f32;
        // 屏幕中：固定右下 16/24 像素
        if sw > 800 && sh > 500 {
            assert_eq!(place_popup_formula(wl + 400, wt + 300, 300, 80, s), (wl + 416, wt + 324));
            // 靠右：翻到光标左侧，仍与光标保持 12px
            let (l, _) = place_popup_formula(wl + sw - 20, wt + 300, 300, 80, s);
            assert_eq!(l, wl + sw - 20 - 12 - 300);
            // 靠下：翻到光标上方
            let (_, t) = place_popup_formula(wl + 400, wt + sh - 20, 300, 80, s);
            assert_eq!(t, wt + sh - 20 - 12 - 80);
        }
    }
    #[test]
    fn plug_scale_follows_monitor_formula() {
        let (_, _, sw, sh) = work_area_for_point(0, 0);
        assert_eq!(adaptive_scale_pure(96, sw, sh), {
            let dpi_scale = 1.0f32;
            let density = ((sw as f32 * sh as f32) / (1920.0 * 1080.0)).sqrt();
            (dpi_scale * density.clamp(0.80, 1.25)).clamp(0.75, 3.0)
        });
        assert!((adaptive_scale_pure(192, 3840, 2160) - 2.0).abs() < 0.01);
    }
}
