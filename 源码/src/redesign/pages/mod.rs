//! 新版页面模块表：每个页面只暴露 layout / draw，由 redesign::layout_main 与 draw_main 统一调度。
pub mod overview;
pub mod overview_draw;
pub mod overview_rows;
pub mod overview_detail;
pub mod general;
pub mod shortcuts;
pub mod interaction_hover;
pub mod system_integration;
pub mod startup;
pub mod mcp;
pub mod appearance;
pub mod appearance_tab0;
pub mod appearance_preview;
pub mod hover_card_art;
pub mod editor_card_art;
pub mod appearance_mod;
pub mod appearance_mod_preview;

use crate::state::State;
use crate::ui_types::Page;
use crate::win32::HDC;

/// 页面调度表：下标 = Page 判别值（General=0 .. Appearance=5），新增页面只需补一行实现。
pub struct PageImpl {
    pub layout: fn(&mut State),
    pub draw: fn(&State, HDC),
}

pub const PAGE_IMPLS: [PageImpl; 6] = [
    PageImpl { layout: general::layout, draw: general::draw },
    PageImpl { layout: shortcuts::layout, draw: shortcuts::draw },
    PageImpl { layout: startup::layout, draw: startup::draw },
    PageImpl { layout: mcp::layout, draw: mcp::draw },
    PageImpl { layout: overview::layout, draw: overview::draw },
    PageImpl { layout: appearance::layout, draw: appearance::draw },
];

#[inline]
fn page_impl(p: Page) -> &'static PageImpl { &PAGE_IMPLS[p as usize] }

pub fn layout_page(st: &mut State) {
    (page_impl(st.page).layout)(st);
}

pub fn draw_page(st: &State, hdc: HDC) {
    (page_impl(st.page).draw)(st, hdc);
}