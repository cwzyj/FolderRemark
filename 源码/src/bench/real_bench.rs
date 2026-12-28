//! 真实界面管线基准：在隐藏主窗的真实 `State` 上复用生产 `draw_ui` / `with_gp` / `GlassCache` 路径。
//! 不内嵌“故意慢的旧算法”伪造倍数；跨版本对比由外部把同一基准源注入基线快照编译后 A/B 运行。
use core::ffi::c_void;
use core::ptr::null_mut;
use std::time::Instant;
use crate::draw_ui::draw_ui;
use crate::glass::{set_glass_draw, set_target};
use crate::modcfg::mod_is_hidden;
use crate::state::State;
use crate::stepper::StepperKind;
use crate::theme::{set_glass_opacity, text_width_px, with_gp, DARK_MODE, GLASS_MODE, THEME_PERMILLE, THEME_PREV_DARK};
use crate::ui_types::Page;
use crate::win32::SelectClipRgn;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn TerminateProcess(h: *mut c_void, code: u32) -> i32;
}

/// CLI 专用快速退出：报告已完整写入并关闭文件，直接终止进程避免 GDI+ 线程与 ExitProcess 加载器锁互等。
pub fn exit_cli_now(code: u32) -> ! {
    unsafe { TerminateProcess(GetCurrentProcess(), code); }
    std::process::abort();
}

struct Scenario { name: &'static str, page: Page, ap_tab: u8, glass: bool, dark: bool, opacity: u32 }

const SCENARIOS: &[Scenario] = &[
    Scenario { name: "overview_glass25", page: Page::Overview, ap_tab: 0, glass: true, dark: false, opacity: 25 },
    Scenario { name: "general_glass25", page: Page::General, ap_tab: 0, glass: true, dark: false, opacity: 25 },
    Scenario { name: "shortcuts_glass25", page: Page::Shortcuts, ap_tab: 0, glass: true, dark: false, opacity: 25 },
    Scenario { name: "appearance_ui_glass25", page: Page::Appearance, ap_tab: 0, glass: true, dark: false, opacity: 25 },
    Scenario { name: "appearance_modules_glass25", page: Page::Appearance, ap_tab: 1, glass: true, dark: false, opacity: 25 },
    Scenario { name: "appearance_cards_glass25", page: Page::Appearance, ap_tab: 2, glass: true, dark: false, opacity: 25 },
    Scenario { name: "startup_glass25", page: Page::Startup, ap_tab: 0, glass: true, dark: false, opacity: 25 },
    Scenario { name: "mcp_glass25", page: Page::Mcp, ap_tab: 0, glass: true, dark: false, opacity: 25 },
    Scenario { name: "appearance_darkglass60", page: Page::Appearance, ap_tab: 0, glass: true, dark: true, opacity: 60 },
    Scenario { name: "appearance_opaque_light", page: Page::Appearance, ap_tab: 0, glass: false, dark: false, opacity: 60 },
];

fn median(sorted: &mut [f64]) -> f64 {
    if sorted.is_empty() { return 0.0; }
    sorted.sort_by(|a, b| a.total_cmp(b));
    sorted[sorted.len() / 2]
}

fn frame_hash(bits: *const u32, w: i32, h: i32) -> u64 {
    if bits.is_null() { return 0; }
    let mut hval: u64 = 0xCBF2_9CE4_8422_2325;
    for i in 0..(w.max(0) as usize * h.max(0) as usize) {
        let px = unsafe { *bits.add(i) }.to_le_bytes();
        for b in px { hval ^= b as u64; hval = hval.wrapping_mul(0x0000_0100_0000_01B3); }
    }
    hval
}

fn render_frame(st: &mut State, w: i32, h: i32, glass: bool) {
    let dc = st.glass.hdc();
    unsafe { SelectClipRgn(dc, null_mut()); }
    // 玻璃与不透明统一走 PArgb 画布；整窗背景由 draw_ui 首帧整幅覆写，无需预先清屏
    set_target(st.glass.bits(), w, h);
    with_gp(dc, || {
        set_glass_draw(glass);
        draw_ui(st, dc);
        set_glass_draw(false);
    });
    set_target(null_mut(), 0, 0);
}

pub fn run_real_bench(st: &mut State, out_path: &str) {
    st.apply_ui_scale(1.0);
    st.cw = 974;
    st.ch = 580;
    st.page_anim_t = 1.0;
    st.nav_bar_t = 1.0;
    st.path_drawer_prog = 0.0;
    st.sw_phys.clear();
    let w = st.cw;
    let h = st.ch;
    let _ = st.glass.ensure(w, h);

    let mut rows = Vec::new();
    for sc in SCENARIOS {
        DARK_MODE.store(sc.dark, std::sync::atomic::Ordering::Relaxed);
        GLASS_MODE.store(sc.glass, std::sync::atomic::Ordering::Relaxed);
        set_glass_opacity(sc.opacity);
        st.glass_opacity = sc.opacity;
        THEME_PREV_DARK.store(sc.dark, std::sync::atomic::Ordering::Relaxed);
        THEME_PERMILLE.store(1000, std::sync::atomic::Ordering::Relaxed);
        st.page = sc.page;
        st.ap_tab = sc.ap_tab;
        st.page_scroll = 0;
        st.ov_scroll = 0;
        st.layout();
        st.hover = if st.buttons.len() > 10 { Some(10) } else { None };
        st.pressed = None;

        let mut lt = Vec::with_capacity(120);
        for _ in 0..120 {
            let t0 = Instant::now();
            st.layout();
            lt.push(t0.elapsed().as_secs_f64() * 1e6);
        }
        st.hover = if st.buttons.len() > 10 { Some(10) } else { None };
        for _ in 0..6 { render_frame(st, w, h, sc.glass); }
        let mut ft = Vec::with_capacity(80);
        for _ in 0..80 {
            let t0 = Instant::now();
            render_frame(st, w, h, sc.glass);
            ft.push(t0.elapsed().as_secs_f64() * 1e6);
        }
        let hash = frame_hash(st.glass.bits(), w, h);
        rows.push(format!("{{\"name\":\"{}\",\"layout_us\":{:.3},\"frame_us\":{:.3},\"hash\":{}}}",
            sc.name, median(&mut lt), median(&mut ft), hash));
    }

    // 卡片步进器取值与模块显隐查询（各页面布局/绘制高频调用）
    st.page = Page::Appearance;
    st.ap_tab = 0;
    st.layout();
    for _ in 0..100 { std::hint::black_box(StepperKind::CardFont.value(st)); }
    let mut card_t = Vec::with_capacity(60);
    for _ in 0..60 {
        let t0 = Instant::now();
        for _ in 0..100 { std::hint::black_box(StepperKind::CardFont.value(st)); }
        card_t.push(t0.elapsed().as_secs_f64() * 1e6 / 100.0);
    }
    let mut mod_t = Vec::with_capacity(60);
    for _ in 0..60 {
        let t0 = Instant::now();
        for _ in 0..20_000 { std::hint::black_box(mod_is_hidden("gen_explorer")); }
        mod_t.push(t0.elapsed().as_secs_f64() * 1e9 / 20_000.0);
    }
    // 常用行标签真实字宽测量（稳态缓存命中路径）
    st.page = Page::General;
    st.layout();
    let labels: Vec<&str> = st.buttons.iter().filter(|b| !b.label.is_empty()).map(|b| b.label).collect();
    let dc = st.glass.hdc();
    for &s in labels.iter().take(24) { let _ = text_width_px(dc, st.font_label, s); }
    let mut tw_t = Vec::with_capacity(60);
    let sample: Vec<&str> = labels.into_iter().take(24).collect();
    for _ in 0..60 {
        let t0 = Instant::now();
        for _ in 0..500 {
            for &s in &sample { std::hint::black_box(text_width_px(dc, st.font_label, s)); }
        }
        tw_t.push(t0.elapsed().as_secs_f64() * 1e9 / (500.0 * sample.len().max(1) as f64));
    }

    let body = format!(
        "{{\"version\":2,\"card_value_us\":{:.4},\"mod_hidden_ns\":{:.3},\"text_width_ns\":{:.3},\"scenarios\":[{}]}}",
        median(&mut card_t), median(&mut mod_t), median(&mut tw_t), rows.join(",")
    );
    let _ = std::fs::write(out_path, body);
}
