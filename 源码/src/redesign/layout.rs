//! 新版主界面总布局与总绘制入口：只注册统一侧栏/深色开关/当前页按钮，并把绘制裁剪进内容视口。
use crate::consts::{BTN_DARK_MODE, BTN_NAV_BASE, PAGES};
use crate::draw_ui::draw_info_tooltip;
use crate::state::State;
use crate::theme::{gp_clip_reset, gp_clip_set};
use crate::ui_types::{Btn, BtnKind, Page};
use crate::ui_widgets::btn_rect;
use crate::win32::{HDC, IntersectClipRect, RECT, RestoreDC, SaveDC};
use crate::redesign::{geom, import_ui, kit, search_ui, shell, pages};

pub fn layout_main(st: &mut State) {
    for p in PAGES.iter() {
        let rc = geom::nav_rect(st, *p);
        st.buttons.push(Btn { x: rc.left, y: rc.top, w: rc.right - rc.left, h: rc.bottom - rc.top, id: BTN_NAV_BASE + *p as u32, label: "", kind: BtnKind::Nav, visible: true });
    }
    let dm = geom::dark_mode_rect(st);
    st.buttons.push(Btn { x: dm.left, y: dm.top, w: dm.right - dm.left, h: dm.bottom - dm.top, id: BTN_DARK_MODE, label: "深色模式", kind: BtnKind::Secondary, visible: true });
    pages::layout_page(st);
    pages::overview::sync_overview_search_box(st);
    search_ui::layout(st);
    import_ui::layout(st);
}

pub fn draw_main(st: &State, hdc: HDC) {
    shell::draw_sidebar(st, hdc);
    shell::draw_header(st, hdc);
    shell::draw_footer(st, hdc);
    let sw = st.sidebar_px();
    let clip = RECT { left: sw, top: geom::content_top(st), right: st.cw, bottom: geom::content_bottom(st) };
    unsafe {
        let saved = SaveDC(hdc);
        IntersectClipRect(hdc, clip.left, clip.top, clip.right, clip.bottom);
        gp_clip_set(&clip);
        pages::draw_page(st, hdc);
        search_ui::draw_highlight(st, hdc);
        gp_clip_reset();
        if saved != 0 { RestoreDC(hdc, saved); }
    }
    // 全局信息按钮（按需显示的小 i 提示）
    for b in st.buttons.iter() {
        if b.visible && b.kind == BtnKind::Info {
            kit::draw_info(st, hdc, btn_rect(b), geom::hovered_id(st, b.id));
        }
    }
    // 所有连体步进器（StepperKind::ALL 统一注册/绘制，禁止各页另画）
    kit::draw_steppers(st, hdc);
    shell::draw_chrome_buttons(st, hdc);
    if st.page != Page::Overview {
        kit::draw_scrollbar(st, hdc, geom::content_top(st), geom::content_bottom(st) - geom::content_top(st));
    }
    // 设置行「ⓘ」按需提示气泡（最顶层，覆盖在页面与动作条之上）
    if let Some(b) = st.hover.and_then(|i| st.buttons.get(i)).filter(|b| b.kind == BtnKind::Info && b.visible) {
        draw_info_tooltip(st, hdc, b);
    }
    // 设置搜索浮层（最顶层，盖在页面与提示之上；原生 EDIT 由系统画在浮层输入框位置）
    search_ui::draw_overlay(st, hdc);
    import_ui::draw_overlay(st, hdc);
    crate::draw_ui::draw_window_border(hdc, st.cw, st.ch);
}