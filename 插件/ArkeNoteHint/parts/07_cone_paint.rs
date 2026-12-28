// ---------------- 预测锥可视化图层（半透明、鼠标穿透、不抢焦点，纯 Rust 光栅化） ----------------
struct ConeGdi { memdc: HDC, bmp: P, old_bmp: P, bits: *mut u32, w: i32, h: i32, last: Option<ConePts>, vis: bool }
thread_local! {
    static CONE_GDI: RefCell<ConeGdi> = RefCell::new(ConeGdi { memdc: ptr::null_mut(), bmp: ptr::null_mut(), old_bmp: ptr::null_mut(), bits: ptr::null_mut(), w: 0, h: 0, last: None, vis: false });
}

extern "system" fn cone_layer_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        match msg {
            WM_NCHITTEST => -1, // HTTRANSPARENT：预测锥图形永不挡鼠标
            WM_MOUSEACTIVATE => 3,
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

#[inline]
fn premul_plug(r: u32, g: u32, b: u32, a: u32) -> u32 {
    let rp = (r * a + 127) / 255;
    let gp = (g * a + 127) / 255;
    let bp = (b * a + 127) / 255;
    (a << 24) | (rp << 16) | (gp << 8) | bp
}

unsafe fn cone_draw_line(bits: *mut u32, bw: i32, bh: i32, p1: (i32, i32), p2: (i32, i32), ox: i32, oy: i32, col: u32, rad: f64) {
    let dx = (p2.0 - p1.0).abs();
    let dy = (p2.1 - p1.1).abs();
    let steps = dx.max(dy).max(1);
    let r = rad.ceil() as i32;
    for s in 0..=steps {
        let t = s as f64 / steps as f64;
        let fx = p1.0 as f64 + (p2.0 - p1.0) as f64 * t - ox as f64;
        let fy = p1.1 as f64 + (p2.1 - p1.1) as f64 * t - oy as f64;
        let cx = fx.round() as i32;
        let cy = fy.round() as i32;
        for yy in (cy - r)..=(cy + r) {
            if yy < 0 || yy >= bh { continue; }
            for xx in (cx - r)..=(cx + r) {
                if xx < 0 || xx >= bw { continue; }
                let ddx = xx as f64 + 0.5 - fx;
                let ddy = yy as f64 + 0.5 - fy;
                if ddx * ddx + ddy * ddy <= rad * rad { *bits.offset((yy * bw + xx) as isize) = col; }
            }
        }
    }
}

fn draw_cone_layer(a: (i32, i32), b: (i32, i32), c: (i32, i32)) {
    let cw = CONE_HWND.load(Ordering::SeqCst) as HWND;
    if cw.is_null() { return; }
    CONE_GDI.with(|cell| {
        let mut g = cell.borrow_mut();
        if g.vis && g.last == Some((a, b, c)) { return; }
        let min_x = a.0.min(b.0.min(c.0)) - 6;
        let min_y = a.1.min(b.1.min(c.1)) - 6;
        let max_x = a.0.max(b.0.max(c.0)) + 6;
        let max_y = a.1.max(b.1.max(c.1)) + 6;
        let bw = (max_x - min_x).max(4);
        let bh = (max_y - min_y).max(4);
        unsafe {
            if g.memdc.is_null() || g.bw_missing() || g.w != bw || g.h != bh || g.bits.is_null() {
                if !g.bmp.is_null() {
                    if !g.old_bmp.is_null() { SelectObject(g.memdc, g.old_bmp); }
                    DeleteObject(g.bmp); g.bmp = ptr::null_mut(); g.old_bmp = ptr::null_mut();
                }
                if g.memdc.is_null() { g.memdc = CreateCompatibleDC(ptr::null_mut()); }
                let bmi = Bmi { hdr: Bih { size: 40, w: bw, h: -bh, planes: 1, bpp: 32, comp: 0, size_img: (bw * bh * 4) as u32, xppm: 0, yppm: 0, clr_used: 0, clr_imp: 0 }, colors: [0] };
                let mut bits_raw: *mut c_void = ptr::null_mut();
                let nbmp = CreateDIBSection(g.memdc, &bmi, 0, &mut bits_raw, ptr::null_mut(), 0);
                if nbmp.is_null() || bits_raw.is_null() { return; }
                g.old_bmp = SelectObject(g.memdc, nbmp);
                g.bmp = nbmp;
                g.bits = bits_raw as *mut u32;
                g.w = bw; g.h = bh;
            }
            let n = (bw * bh) as usize;
            for i in 0..n { *g.bits.add(i) = 0; }
            let fill_col = premul_plug(0x5E, 0x6A, 0xD2, 40);
            let line_col = premul_plug(0x5E, 0x6A, 0xD2, 150);
            let tri = [(a.0 as f64 - min_x as f64, a.1 as f64 - min_y as f64),
                       (b.0 as f64 - min_x as f64, b.1 as f64 - min_y as f64),
                       (c.0 as f64 - min_x as f64, c.1 as f64 - min_y as f64)];
            for y in 0..bh {
                let yc = y as f64 + 0.5;
                let mut xs: Vec<f64> = Vec::with_capacity(2);
                for i in 0..3 {
                    let (x1, y1) = tri[i];
                    let (x2, y2) = tri[(i + 1) % 3];
                    if (y1 <= yc && y2 > yc) || (y2 <= yc && y1 > yc) {
                        xs.push(x1 + (yc - y1) * (x2 - x1) / (y2 - y1));
                    }
                }
                if xs.len() == 2 {
                    let x0 = (xs[0].min(xs[1]) - 0.5).ceil().max(0.0) as i32;
                    let x1 = (xs[0].max(xs[1]) - 0.5).floor().min(bw as f64 - 1.0) as i32;
                    if x1 >= x0 {
                        let row = (y * bw) as isize;
                        for x in x0..=x1 { *g.bits.offset(row + x as isize) = fill_col; }
                    }
                }
            }
            cone_draw_line(g.bits, bw, bh, a, b, min_x, min_y, line_col, 1.15);
            cone_draw_line(g.bits, bw, bh, b, c, min_x, min_y, line_col, 1.15);
            cone_draw_line(g.bits, bw, bh, c, a, min_x, min_y, line_col, 1.15);
            // 起点标记圆点（鼠标刚才的位置）
            let (dx, dy, rr, dcol) = (a.0 - min_x, a.1 - min_y, 3, premul_plug(0x5E, 0x6A, 0xD2, 230));
            for yy in (dy - rr)..=(dy + rr) {
                if yy < 0 || yy >= bh { continue; }
                for xx in (dx - rr)..=(dx + rr) {
                    if xx < 0 || xx >= bw { continue; }
                    if (xx - dx) * (xx - dx) + (yy - dy) * (yy - dy) <= rr * rr {
                        *g.bits.offset((yy * bw + xx) as isize) = dcol;
                    }
                }
            }
            let blend = BlendFn { op: 0, flags: 0, alpha: 255, fmt: 1 };
            let dst = POINT { x: min_x, y: min_y };
            let size = ConeSize { cx: bw, cy: bh };
            let src = POINT { x: 0, y: 0 };
            UpdateLayeredWindow(cw, ptr::null_mut(), &dst, &size, g.memdc, &src, 0, &blend, 2); // ULW_ALPHA
            ShowWindow(cw, 4); // SW_SHOWNOACTIVATE
        }
        g.vis = true;
        g.last = Some((a, b, c));
    });
}

fn hide_cone_layer() {
    let cw = CONE_HWND.load(Ordering::SeqCst) as HWND;
    CONE_GDI.with(|cell| {
        let mut g = cell.borrow_mut();
        if g.vis {
            unsafe { ShowWindow(cw, 0); }
            g.vis = false;
        }
        g.last = None;
    });
}

impl ConeGdi { fn bw_missing(&self) -> bool { self.bmp.is_null() } }

fn cleanup_gdi() {
    GDI.with(|g| {
        let mut r = g.borrow_mut();
        unsafe {
            if !r.membm.is_null() { DeleteObject(r.membm); r.membm = ptr::null_mut(); }
            if !r.memdc.is_null() { DeleteDC(r.memdc); r.memdc = ptr::null_mut(); }
            if !r.font.is_null() { DeleteObject(r.font); r.font = ptr::null_mut(); }
            if !r.font_s.is_null() { DeleteObject(r.font_s); r.font_s = ptr::null_mut(); }
            if !r.brush.is_null() { DeleteObject(r.brush); r.brush = ptr::null_mut(); }
            if !r.pen.is_null() { DeleteObject(r.pen); r.pen = ptr::null_mut(); }
        }
        r.rgn_w = 0; r.rgn_h = 0;
        r.font_scale = 0.0;
        r.pen_w = 0;
    });
}
