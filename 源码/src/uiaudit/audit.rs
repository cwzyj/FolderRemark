use core::ptr::null_mut;
use std::sync::atomic::Ordering;
use std::time::Instant;
use crate::config::note_card_on;
use crate::consts::{BTN_AP_MODROW_BASE, ED_MIN_H, ED_MIN_W, NAV_GAP, NAV_H, NAV_TOP, PAGES, WIN_MIN_H, WIN_MIN_W};
use crate::glass::GlassCache;
use crate::i18n::tr;
use crate::state::State;
use crate::theme::{DARK_MODE, GLASS_MODE, set_glass_opacity, text_width_px, THEME_PERMILLE, THEME_PREV_DARK};
use crate::ui_types::{Btn, BtnKind, Mode, Page, page_index};
use crate::win32::{GetDC, HDC, ReleaseDC};
use super::render::{rebuild_fonts_for_scale, render_to_bmp};
use std::collections::HashMap;
use std::path::Path;

pub fn rect_contains(cx: i32, cy: i32, r: &Btn) -> bool {
    cx >= r.x && cx <= r.x + r.w && cy >= r.y && cy <= r.y + r.h
}

pub fn is_row_container(b: &Btn) -> bool {
    if b.kind == BtnKind::Row { return true; }
    b.id >= BTN_AP_MODROW_BASE && b.id < BTN_AP_MODROW_BASE + 100
}

/// 返回 `(描述, 签名)` 列表（同一布局状态内的违规）
pub fn check_state_issues(st: &mut State, gc_hdc: HDC) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let vis: Vec<&Btn> = st.buttons.iter().filter(|b| b.visible).collect();
    for (i, a) in vis.iter().enumerate() {
        if a.x < -1 || a.y < -1 || a.x + a.w > st.cw + 1 || a.y + a.h > st.ch + 1 {
            let sig = format!("oob_{}", a.id);
            out.push((format!("按钮越出客户区 id={} rect=({},{} {}x{}) cw={} ch={}", a.id, a.x, a.y, a.w, a.h, st.cw, st.ch), sig));
        }
        if matches!(a.kind, BtnKind::Secondary | BtnKind::Primary) && !a.label.is_empty() {
            let lbl = tr(a.label);
            if lbl != "val" && !lbl.starts_with('−') && lbl != "-" && lbl != "+" {
                let tw = text_width_px(gc_hdc, st.font_btn, lbl);
                if tw > a.w - st.px(10.0) {
                    let sig = format!("txtfit_{}_{}", a.id, lbl);
                    out.push((format!("按钮文本超出可用宽 label=\"{}\" 文字宽={} 按钮宽={} (id={})", lbl, tw, a.w, a.id), sig));
                }
            }
        }
        for b in vis.iter().skip(i + 1) {
            let ix = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
            let iy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
            if ix <= 2 || iy <= 2 { continue; }
            // 容器行包含内部控件：子控件中心落在行容器内视为合法父子包含
            if is_row_container(a) && rect_contains(b.x + b.w / 2, b.y + b.h / 2, a) { continue; }
            if is_row_container(b) && rect_contains(a.x + a.w / 2, a.y + a.h / 2, b) { continue; }
            // 同一连体步进器里 minus/val/plus 彼此紧邻不重叠；若重叠则属于异常，不豁免
            let (lo, hi) = if a.id <= b.id { (a.id, b.id) } else { (b.id, a.id) };
            let sig = format!("ovl_{}_{}_{}x{}", lo, hi, ix.min(999), iy.min(999));
            out.push((format!("按钮重叠 idA={}(kind={}) rectA=({},{} {}x{}) 与 idB={}(kind={}) rectB=({},{} {}x{}) 重叠 {}x{}", a.id, a.kind as u32, a.x, a.y, a.w, a.h, b.id, b.kind as u32, b.x, b.y, b.w, b.h, ix, iy), sig));
        }
    }
    out
}

pub struct Variant { name: &'static str, page: Page, drawer: bool, ov_mode: u8, ap_tab: u8 }

pub fn run_ui_audit(st: &mut State, out_dir: &str) {
    let t0 = Instant::now();
    let _ = std::fs::create_dir_all(out_dir);
    let root = Path::new(out_dir);
    let img_dir = root.join("imgs");
    let _ = std::fs::create_dir_all(&img_dir);

    // 固定测试环境：页动画/开关动画/路径抽屉动画停在终态，避免中途帧偏移
    st.page_anim_t = 1.0;
    st.nav_bar_t = 1.0;
    st.sw_phys.clear();
    let hdc_screen = unsafe { GetDC(null_mut()) };

    // ---- Part 1: 视觉图库（按页 × 多尺寸 × 毛玻璃低透明/毛玻璃常规/深色毛玻璃/关闭毛玻璃浅色/关闭毛玻璃深色）----
    let variants_gallery = [
        ("glass25", true, false, 25u32),
        ("glass60", true, false, 60u32),
        ("darkglass25", true, true, 25u32),
        ("opaque_light", false, false, 60u32),
        ("opaque_dark", false, true, 60u32),
    ];
    let sizes = [
        ("min", WIN_MIN_W as i32, WIN_MIN_H as i32),      // 760×580 逻辑（最小极限）
        ("n760p", 933, 580),                               // 物理约 764 宽（总览折行临界点）
        ("cur974", 974, 580),                              // 用户当前宽度
        ("wide1240", 1240, 720),
    ];
    for &(mname, glass, dark, opacity) in &variants_gallery {
        DARK_MODE.store(dark, Ordering::Relaxed);
        GLASS_MODE.store(glass, Ordering::Relaxed);
        set_glass_opacity(opacity);
        st.glass_opacity = opacity;
        THEME_PREV_DARK.store(dark, Ordering::Relaxed);
        THEME_PERMILLE.store(1000, Ordering::Relaxed);
        st.ap_tab = 0;
        st.ov_tab_undo = false;
        st.ov_health_only = false;
        st.path_drawer_open = false;
        st.path_drawer_prog = 0.0;
        st.delay_dim = if note_card_on() { 1.0 } else { 0.0 };
        for &(sname, lw, lh) in &sizes {
            let s = (lw as f32 * st.scale).round() as i32;
            let sh = (lh as f32 * st.scale).round() as i32;
            for &pg in &PAGES {
                st.page = pg;
                st.cw = s;
                st.ch = sh;
                st.page_anim_t = 1.0;
                st.nav_bar_pos = (st.px(NAV_TOP) + (page_index(pg) as i32) * (st.px(NAV_H) + st.px(NAV_GAP)) + st.px(NAV_H) / 2) as f32;
                st.layout();
                st.ov_scroll = 0;
                let ptag = match pg {
                    Page::Overview => "ov",
                    Page::General => "gen",
                    Page::Shortcuts => "sc",
                    Page::Startup => "st",
                    Page::Mcp => "mcp",
                    Page::Appearance => "ap",
                };
                let fname = format!("{}_{}_{}_{}.bmp", mname, ptag, sname, s);
                render_to_bmp(st, &img_dir.join(fname));
            }
        }
    }

    // 附加特定状态：备注体检、撤销中心、PATH 抽屉展开、外观页其余标签页
    DARK_MODE.store(false, Ordering::Relaxed);
    GLASS_MODE.store(true, Ordering::Relaxed);
    set_glass_opacity(25);
    st.ap_tab = 1;
    st.page = Page::Appearance;
    st.cw = 623; st.ch = 475;
    st.layout(); render_to_bmp(st, &img_dir.join("extra_ap_tab1_min_glass25.bmp"));
    st.cw = 797; st.layout();
    render_to_bmp(st, &img_dir.join("extra_ap_tab1_797_glass25.bmp"));
    st.ap_tab = 2; st.layout();
    render_to_bmp(st, &img_dir.join("extra_ap_tab2_797_glass25.bmp"));
    // tab2 在真实最小宽与当前默认宽高下的实图（双列 list-detail：左模块列表 + 右实时预览）
    let min_w = (WIN_MIN_W * st.scale).round() as i32;
    let min_h = (WIN_MIN_H * st.scale).round() as i32;
    st.cw = min_w; st.ch = min_h; st.layout();
    render_to_bmp(st, &img_dir.join(format!("extra_ap_tab2_min_{}_glass25.bmp", min_w)));
    st.cw = (974.0 * st.scale).round() as i32; st.ch = (605.0 * st.scale).round() as i32; st.layout();
    render_to_bmp(st, &img_dir.join(format!("extra_ap_tab2_cur_{}_glass25.bmp", st.cw)));
    // 选中悬停卡片模块时右侧切换为真实悬停卡片预览（无伪标题/文件夹图标）
    st.ap_sel_key = "hc_tags".into(); st.layout();
    render_to_bmp(st, &img_dir.join(format!("extra_ap_tab2_hover_{}_glass25.bmp", st.cw)));
    st.ap_sel_key.clear();
    DARK_MODE.store(true, Ordering::Relaxed);
    st.layout();
    render_to_bmp(st, &img_dir.join(format!("extra_ap_tab2_dark_{}_glass25.bmp", st.cw)));
    DARK_MODE.store(false, Ordering::Relaxed);

    // tab0 在真实最小宽（左压缩设置 + 右侧固定真实悬停预览）、当前默认宽与滚动后预览吸顶下的实图
    st.ap_tab = 0;
    st.cw = min_w; st.ch = min_h; st.layout();
    render_to_bmp(st, &img_dir.join(format!("extra_ap_tab0_min_{}_glass25.bmp", min_w)));
    st.page_scroll = st.page_scroll_max;
    st.layout();
    render_to_bmp(st, &img_dir.join(format!("extra_ap_tab0_min_scrolled_{}_glass25.bmp", min_w)));
    st.page_scroll = 0;
    st.cw = (974.0 * st.scale).round() as i32; st.ch = (605.0 * st.scale).round() as i32; st.layout();
    render_to_bmp(st, &img_dir.join(format!("extra_ap_tab0_cur_{}_glass25.bmp", st.cw)));
    DARK_MODE.store(true, Ordering::Relaxed);
    st.layout();
    render_to_bmp(st, &img_dir.join(format!("extra_ap_tab0_dark_{}_glass25.bmp", st.cw)));
    DARK_MODE.store(false, Ordering::Relaxed);

    st.ap_tab = 0;
    st.page = Page::General; st.path_drawer_open = true; st.path_drawer_prog = 1.0;
    st.cw = 623; st.ch = 475; st.layout(); render_to_bmp(st, &img_dir.join("extra_gen_drawer_min_glass25.bmp"));
    st.cw = 797; st.layout(); render_to_bmp(st, &img_dir.join("extra_gen_drawer_797_glass25.bmp"));
    st.path_drawer_open = false; st.path_drawer_prog = 0.0;

    st.page = Page::Overview;
    st.ov_tab_undo = true; st.ov_health_only = false;
    st.cw = 623; st.ch = 475; st.layout(); render_to_bmp(st, &img_dir.join("extra_ov_undo_min_glass25.bmp"));
    st.cw = 797; st.layout(); render_to_bmp(st, &img_dir.join("extra_ov_undo_797_glass25.bmp"));
    st.ov_tab_undo = false; st.ov_health_only = true;
    st.layout(); render_to_bmp(st, &img_dir.join("extra_ov_health_797_glass25.bmp"));
    st.ov_health_only = false;

    // 编辑小窗（默认 560×420 逻辑 & 最小 384×240 逻辑）明暗两色
    for &dark in &[false, true] {
        DARK_MODE.store(dark, Ordering::Relaxed);
        st.page = Page::General;
        for &(lname, lw, lh) in &[("ed_def", 560, 420), ("ed_min", ED_MIN_W as i32, ED_MIN_H as i32), ("ed_narrow", 440, 320)] {
            let sw = (lw as f32 * st.scale).round() as i32;
            let sh = (lh as f32 * st.scale).round() as i32;
            // 编辑小窗布局走 Mode::Editor
            let prev_mode = st.mode;
            st.mode = Mode::Editor;
            st.cw = sw; st.ch = sh;
            st.layout();
            render_to_bmp(st, &img_dir.join(format!("{}_{}_{}.bmp", if dark { "dark" } else { "light" }, lname, sw)));
            st.mode = prev_mode;
        }
    }
    DARK_MODE.store(false, Ordering::Relaxed);
    
    st.mode = Mode::Config;

    // ---- Part 2: 细粒度几何碰撞 / 越界 / 文本溢出扫描 ----
    let layout_buf: Vec<(String, String, String, i32, i32)> = Vec::new(); // (variant, scale_str, sig, min_lw, max_lw) 后续聚合
    let mut sig_ranges: HashMap<(String, String, String), (i32, i32, String)> = HashMap::new();
    let sweep_defs: Vec<Variant> = vec![
        Variant { name: "base", page: Page::Overview, drawer: false, ov_mode: 0, ap_tab: 0 },
        Variant { name: "ov_undo", page: Page::Overview, drawer: false, ov_mode: 1, ap_tab: 0 },
        Variant { name: "ov_health", page: Page::Overview, drawer: false, ov_mode: 2, ap_tab: 0 },
        Variant { name: "gen_drawer0", page: Page::General, drawer: false, ov_mode: 0, ap_tab: 0 },
        Variant { name: "gen_drawer1", page: Page::General, drawer: true, ov_mode: 0, ap_tab: 0 },
        Variant { name: "sc", page: Page::Shortcuts, drawer: false, ov_mode: 0, ap_tab: 0 },
        Variant { name: "st", page: Page::Startup, drawer: false, ov_mode: 0, ap_tab: 0 },
        Variant { name: "mcp", page: Page::Mcp, drawer: false, ov_mode: 0, ap_tab: 0 },
        Variant { name: "ap0", page: Page::Appearance, drawer: false, ov_mode: 0, ap_tab: 0 },
        Variant { name: "ap1", page: Page::Appearance, drawer: false, ov_mode: 0, ap_tab: 1 },
        Variant { name: "ap2", page: Page::Appearance, drawer: false, ov_mode: 0, ap_tab: 2 },
    ];
    let scales = [0.80f32, 1.0, 1.25, 1.5];
    let mut gc = GlassCache::new();
    gc.ensure(64, 64);
    let thdc = gc.hdc();
    let min_lw = WIN_MIN_W as i32;
    let min_lh = WIN_MIN_H as i32;
    for sc in scales {
        rebuild_fonts_for_scale(st, sc);
        for vd in &sweep_defs {
            let vkey = format!("{}_s{:.2}", vd.name, sc);
            for lw in (min_lw..=1700).step_by(4) {
                st.page = vd.page;
                st.ov_tab_undo = vd.ov_mode == 1;
                st.ov_health_only = vd.ov_mode == 2;
                st.path_drawer_open = vd.drawer;
                st.path_drawer_prog = if vd.drawer { 1.0 } else { 0.0 };
                st.ap_tab = vd.ap_tab;
                st.cw = (lw as f32 * sc).round() as i32;
                st.ch = (min_lh as f32 * sc).round() as i32;
                st.page_anim_t = 1.0;
                st.layout();
                let issues = check_state_issues(st, thdc);
                for (desc, sig) in issues {
                    let key = (vkey.clone(), vd.name.to_string(), sig);
                    let ent = sig_ranges.entry(key).or_insert((lw, lw, desc));
                    if lw < ent.0 { ent.0 = lw; }
                    if lw > ent.1 { ent.1 = lw; }
                }
            }
            // 纵向最小高度已覆盖；对无滚动页补查非最小高度下的底部越界（固定 ch=最小高 已是最坏情况）
            let _ = layout_buf.len();
        }
    }
    gc.release_canvas();
    unsafe { ReleaseDC(null_mut(), hdc_screen); }

    let (popup_cases, popup_issues) = super::popups::scan_popup_bounds();
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("UI Audit 报告（耗时 {:.1}s）", t0.elapsed().as_secs_f64()));
    lines.push(format!("去重后的违规模式数量：{}（按变体×缩放聚合）", sig_ranges.len()));
    lines.push(format!("浮层碰撞扫描（悬停卡/快捷搜索/钉住卡）：{popup_cases} 组，越界 {} 组", popup_issues.len()));
    for iss in popup_issues.iter().take(20) { lines.push(format!("  [popup] {iss}")); }
    let mut sorted: Vec<_> = sig_ranges.into_iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    for ((vkey, vname, _sig), (lo, hi, desc)) in sorted {
        let _ = vname;
        lines.push(format!("[{}] 逻辑宽 {}..={} : {}", vkey, lo, hi, desc));
    }
    let _ = std::fs::write(root.join("report.txt"), lines.join("\r\n"));
}






