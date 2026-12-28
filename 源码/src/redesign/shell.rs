//! 新版主界面外壳：侧栏（品牌/导航/深色开关/版本）、页头、页脚与窗口按钮。
use crate::consts::{APP_VERSION, BTN_DARK_MODE, BTN_NAV_BASE, C_WHITE, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FOOTER_TEXT, PAGES};
use crate::glass::{fill_rect_alpha, glass_draw_on, glass_hairline, glass_sidebar_alpha, GlassKind};
use crate::i18n::tr;
use crate::state::State;
use crate::theme::{C_ACCENT, C_ACCENT_TEXT, C_BG, C_DANGER, C_DANGER_BG, C_DANGER_TEXT, C_FAINT, C_MUTED, C_NAV_ACTIVE_BG, C_NAV_HOVER, C_ROW_BORDER, C_SIDEBAR_BG, C_TEXT2, C_TITLE, fill_rect_color, is_dark_mode, is_glass_mode, line, line_f, round_box, round_box_g, round_box_ring, text_in};
use crate::ui_types::{BtnKind, Page, page_label, page_subtitle};
use crate::win32::{HDC, RECT};
use crate::redesign::{geom, kit};

fn mix(h: &mut u64, v: u64) { *h ^= v; *h = h.wrapping_mul(0x0000_0100_0000_01B3); }

/// 侧栏图层 key：覆盖几何/主题/毛玻璃/不透明度/语言/当前页/悬停项/深色开关弹簧状态等全部绘制输入。
fn sidebar_key(st: &State) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    mix(&mut h, st.sidebar_px() as i64 as u64);
    mix(&mut h, st.ch as i64 as u64);
    mix(&mut h, (st.scale * 1000.0).round() as u64);
    mix(&mut h, st.page as u64);
    mix(&mut h, (is_dark_mode() as u64) | ((is_glass_mode() as u64) << 1) | ((glass_draw_on() as u64) << 2));
    mix(&mut h, crate::theme::glass_opacity() as u64);
    mix(&mut h, crate::i18n::LANG_MODE.load(std::sync::atomic::Ordering::Relaxed) as u64);
    let mut hov = 0u64;
    for (i, p) in PAGES.iter().enumerate() {
        if geom::hovered_id(st, BTN_NAV_BASE + *p as u32) { hov |= 1 << i; }
    }
    if geom::hovered_id(st, BTN_DARK_MODE) { hov |= 1 << 7; }
    mix(&mut h, hov);
    let (pos, vel) = st.switch_visual(BTN_DARK_MODE, is_dark_mode());
    mix(&mut h, pos.to_bits() as u64);
    mix(&mut h, vel.to_bits() as u64);
    h
}

pub fn draw_sidebar(st: &State, hdc: HDC) {
    let sw = st.sidebar_px();
    let key = sidebar_key(st);
    crate::glass::draw_cached_layer(0, key, (0, 0, sw + 2, st.ch), || draw_sidebar_content(st, hdc));
}

fn draw_sidebar_content(st: &State, hdc: HDC) {
    let h = st.ch;
    let sw = st.sidebar_px();
    let glass_ok = glass_draw_on() && is_glass_mode();
    let side = RECT { left: 0, top: 0, right: sw, bottom: h };
    if glass_ok { fill_rect_alpha(hdc, &side, C_SIDEBAR_BG(), glass_sidebar_alpha()); } else { fill_rect_color(hdc, &side, C_SIDEBAR_BG()); }
    line(hdc, sw, 0, sw, h, C_ROW_BORDER(), 1);
    // 玻璃质感的侧栏右缘受光边：让侧栏与主区之间有一条细亮的折射边而不是生硬分割线
    if glass_ok { glass_hairline(sw as f32 - 1.0, 0.0, sw as f32 - 1.0, h as f32, 0xFFFFFF, if is_dark_mode() { 18 } else { 72 }, 1.0); }

    // 品牌：40×40 靛蓝圆角块 + 三条便签线 + 名称
    let ts = st.px(40.0);
    let tile = geom::rect(st.px(22.0), st.px(22.0), ts, ts);
    round_box_g(hdc, &tile, st.px(10.0), C_ACCENT(), None, GlassKind::Accent);
    let ls = st.scale;
    let cx = tile.left as f32 + 20.0 * ls;
    let cy = tile.top as f32 + 20.0 * ls;
    let lw = (2.0 * ls).max(1.4);
    line_f(hdc, cx - 9.0 * ls, cy - 6.0 * ls, cx + 9.0 * ls, cy - 6.0 * ls, C_WHITE, lw);
    line_f(hdc, cx - 9.0 * ls, cy, cx + 9.0 * ls, cy, C_WHITE, lw);
    line_f(hdc, cx - 9.0 * ls, cy + 6.0 * ls, cx + 3.0 * ls, cy + 6.0 * ls, C_WHITE, lw);
    let mut rb = RECT { left: st.px(70.0), top: st.px(22.0), right: sw - st.px(8.0), bottom: st.px(62.0) };
    text_in(hdc, tr("文件夹备注"), &mut rb, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn, C_TITLE());

    // 导航
    for p in PAGES.iter().copied() {
        let rc = geom::nav_rect(st, p);
        let id = BTN_NAV_BASE + p as u32;
        let active = p == st.page;
        let hov = geom::hovered_id(st, id);
        if active {
            round_box_g(hdc, &rc, st.px(10.0), C_NAV_ACTIVE_BG(), None, GlassKind::Selected);
        } else if hov {
            round_box_g(hdc, &rc, st.px(10.0), C_NAV_HOVER(), None, GlassKind::SubtleHover);
        }
        let col = if active { C_ACCENT_TEXT() } else if hov { C_TEXT2() } else { C_MUTED() };
        let ix = rc.left + st.px(20.0);
        let iy = rc.top + (rc.bottom - rc.top) / 2;
        draw_nav_glyph(st, hdc, p, ix, iy, col);
        let mut rl = RECT { left: rc.left + st.px(38.0), top: rc.top, right: rc.right - st.px(6.0), bottom: rc.bottom };
        text_in(hdc, page_label(p), &mut rl, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            if active { st.font_btn_sm } else { st.font_label }, col);
    }

    // 左下角：深色模式整行 + 开关、版本号
    let dm = geom::dark_mode_rect(st);
    let dm_hov = geom::hovered_id(st, BTN_DARK_MODE);
    if dm_hov { round_box_g(hdc, &dm, st.px(9.0), C_NAV_HOVER(), None, GlassKind::SubtleHover); }
    let dx = dm.left + st.px(10.0);
    let dcy = dm.top + (dm.bottom - dm.top) / 2;
    draw_moon_glyph(st, hdc, dx + st.px(8.0), dcy, C_TEXT2());
    let mut rd = RECT { left: dm.left + st.px(32.0), top: dm.top, right: dm.right - st.px(48.0), bottom: dm.bottom };
    text_in(hdc, tr("深色模式"), &mut rd, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, C_TEXT2());
    let sw_rc = crate::state::dark_mode_switch_rect_for(dm, st.scale);
    kit::draw_switch_state(st, hdc, BTN_DARK_MODE, sw_rc.left, sw_rc.top, is_dark_mode());
    let mut rv = RECT { left: st.px(22.0), top: h - st.px(30.0), right: sw - st.px(12.0), bottom: h - st.px(12.0) };
    text_in(hdc, version_label(), &mut rv, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, C_FAINT());
}

fn draw_moon_glyph(st: &State, hdc: HDC, cx: i32, cy: i32, col: u32) {
    let r = st.px(6.0).max(4);
    let ring = geom::rect(cx - r, cy - r, r * 2, r * 2);
    round_box(hdc, &ring, r, C_BG(), Some(col));
    let dot = geom::rect(cx - r / 2, cy - r / 2, r.max(3), r.max(3));
    round_box_g(hdc, &dot, r / 2, col, None, GlassKind::Flat);
}

/// 与原型一致的 6 个侧栏线性图标（用统一线宽与圆角端点近似矢量描边）。
fn draw_nav_glyph(st: &State, hdc: HDC, p: Page, cx: i32, cy: i32, col: u32) {
    let s = st.scale;
    let lw = ((1.7 * s).round() as i32).max(1);
    let lf = |x1: f32, y1: f32, x2: f32, y2: f32| line_f(hdc, cx as f32 + x1 * s, cy as f32 + y1 * s, cx as f32 + x2 * s, cy as f32 + y2 * s, col, lw.max(2) as f32 * 0.7);
    match p {
        Page::Overview => {
            for (dx, dy) in [(-7.5, -7.5), (0.5, -7.5), (-7.5, 0.5), (0.5, 0.5)] {
                let rc = geom::rect(cx + (dx * s).round() as i32, cy + (dy * s).round() as i32, (7.0 * s).round() as i32, (7.0 * s).round() as i32);
                round_box_ring(hdc, &rc, (2.0 * s).round() as i32, C_SIDEBAR_BG(), col, lw);
            }
        }
        Page::General => {
            for (yy, dot_x) in [(-7.0f32, -2.0f32), (0.0, 4.0), (7.0, -3.0)] {
                lf(-9.0, yy, 9.0, yy);
                let r = (2.4 * s).round().max(2.0) as i32;
                let c = geom::rect(cx + (dot_x * s).round() as i32 - r, cy + (yy * s).round() as i32 - r, r * 2, r * 2);
                round_box(hdc, &c, r, col, None);
            }
        }
        Page::Shortcuts => {
            let rc = geom::rect(cx - (9.0 * s).round() as i32, cy - (6.0 * s).round() as i32, (18.0 * s).round() as i32, (12.0 * s).round() as i32);
            round_box_ring(hdc, &rc, (3.0 * s).round() as i32, C_SIDEBAR_BG(), col, lw);
            for dx in [-5.0f32, -0.5, 4.0] {
                let r = ((1.0 * s).round().max(1.0)) as i32;
                let d = geom::rect(cx + (dx * s).round() as i32 - r, cy - (2.0 * s).round() as i32 - r, r * 2, r * 2);
                round_box(hdc, &d, r, col, None);
            }
            lf(-4.5, 3.0, 4.5, 3.0);
        }
        Page::Startup => {
            lf(-4.0, -9.0, -4.0, -5.0);
            lf(4.0, -9.0, 4.0, -5.0);
            let rc = geom::rect(cx - (8.0 * s).round() as i32, cy - (5.0 * s).round() as i32, (16.0 * s).round() as i32, (11.0 * s).round() as i32);
            round_box_ring(hdc, &rc, (5.0 * s).round() as i32, C_SIDEBAR_BG(), col, lw);
            lf(0.0, 6.0, 0.0, 10.0);
        }
        Page::Mcp => {
            lf(0.0, -9.0, 2.6, -2.6); lf(2.6, -2.6, 9.0, 0.0); lf(9.0, 0.0, 2.6, 2.6); lf(2.6, 2.6, 0.0, 9.0);
            lf(0.0, 9.0, -2.6, 2.6); lf(-2.6, 2.6, -9.0, 0.0); lf(-9.0, 0.0, -2.6, -2.6); lf(-2.6, -2.6, 0.0, -9.0);
            lf(6.5, 5.5, 6.5, 9.5); lf(4.5, 7.5, 8.5, 7.5);
        }
        Page::Appearance => {
            let rc = geom::rect(cx - (9.0 * s).round() as i32, cy - (7.0 * s).round() as i32, (18.0 * s).round() as i32, (14.0 * s).round() as i32);
            round_box_ring(hdc, &rc, (3.0 * s).round() as i32, C_SIDEBAR_BG(), col, lw);
            lf(-2.0, -6.0, -2.0, 6.0);
            lf(-2.0, -1.0, 8.0, -1.0);
        }
    }
}

pub fn draw_header(st: &State, hdc: HDC) {
    let cx = st.content_x();
    let cw = st.content_w();
    let right = (cx + cw - st.px(84.0)).max(cx + st.px(80.0));
    let mut rt = RECT { left: cx, top: st.px(8.0), right, bottom: st.px(38.0) };
    text_in(hdc, page_label(st.page), &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_h1, C_TITLE());
    let mut rs = RECT { left: cx, top: st.px(38.0), right, bottom: st.px(56.0) };
    let sub = page_subtitle(st.page);
    text_in(hdc, sub, &mut rs, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, C_MUTED());
}

pub fn draw_footer(st: &State, hdc: HDC) {
    let cx = st.content_x();
    let cw = st.content_w();
    let fy = geom::footer_y(st);
    let cy = fy + st.px(13.0);
    let status = st.status.trim();
    let mut left_right = cx + cw;
    if !status.is_empty() {
        let sw = geom::text_w(st, status, 11.5).min(cw / 2 - st.px(8.0)).max(st.px(80.0));
        let sx = cx + cw - sw;
        let mut rs = RECT { left: sx, top: cy - st.px(10.0), right: cx + cw, bottom: cy + st.px(10.0) };
        let col = if st.status_ok { C_ACCENT_TEXT() } else { C_DANGER_TEXT() };
        text_in(hdc, status, &mut rs, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, col);
        left_right = sx - st.px(10.0);
    }
    let mut rl = RECT { left: cx, top: cy - st.px(10.0), right: left_right.max(cx + st.px(40.0)), bottom: cy + st.px(10.0) };
    text_in(hdc, tr(FOOTER_TEXT), &mut rl, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
}

pub fn draw_chrome_buttons(st: &State, hdc: HDC) {
    for b in st.buttons.iter().filter(|b| b.kind == BtnKind::Chrome && b.visible) {
        let rc = RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h };
        let hov = geom::hovered_id(st, b.id);
        let is_close = b.label == "close";
        if hov {
            round_box_g(hdc, &rc, st.px(8.0), if is_close { C_DANGER_BG() } else { C_NAV_HOVER() }, None, if is_close { GlassKind::Tinted } else { GlassKind::SubtleHover });
        }
        let col = if is_close && hov { C_DANGER() } else { C_TEXT2() };
        let cx0 = b.x + b.w / 2;
        let cy0 = b.y + b.h / 2;
        let d = st.px(4.5);
        let lw = ((1.4 * st.scale).round() as i32).max(1);
        if is_close {
            line_f(hdc, cx0 as f32 - d as f32, cy0 as f32 - d as f32, cx0 as f32 + d as f32, cy0 as f32 + d as f32, col, lw as f32);
            line_f(hdc, cx0 as f32 - d as f32, cy0 as f32 + d as f32, cx0 as f32 + d as f32, cy0 as f32 - d as f32, col, lw as f32);
        } else {
            line_f(hdc, cx0 as f32 - d as f32, cy0 as f32, cx0 as f32 + d as f32, cy0 as f32, col, lw as f32);
        }
    }
}

fn version_label() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| format!("v{}", APP_VERSION)).as_str()
}
