//! 主界面与编辑小窗的绘制入口：Config 页统一交给 `redesign::draw_main`，
//! 本文件只保留背景与 Editor 模式按钮/窗口边框，避免再维护一套废弃的旧设置页绘制分支。
use crate::consts::{BTN_COPY_ED_PATH, BTN_DELETE, BTN_SAVE, C_WHITE, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER};
use crate::editor::draw_editor_compact;
use crate::glass::{argb_alpha, fill_bg_glass, fill_bg_opaque, fill_rect_alpha, glass_draw_on, glass_tint_alpha, GlassKind};
use crate::i18n::tr;
use crate::state::State;
use crate::theme::{C_ACCENT, C_ACCENT_DARK, C_ACCENT_DARKER, C_ACCENT_SOFT, C_ACCENT_TEXT, C_BG, C_DANGER, C_DANGER_BG, C_DANGER_BORDER, C_DANGER_PRESS, C_DANGER_SOLID_HOVER, C_DANGER_TEXT, C_GREEN, C_GREEN_TEXT, C_NAV_HOVER, C_PRESS_LIGHT, C_SECONDARY_BG, C_SECONDARY_HOVER, C_TEXT2, C_TITLE, fill_rect_color, is_glass_mode, line, round_box, round_box_fa, round_box_g, text_in};
use crate::ui_types::{BtnKind, Mode};
use crate::win32::{HDC, RECT};

mod tooltip;

pub use tooltip::*;
pub(crate) use tooltip::draw_window_border;

pub fn draw_ui(st: &State, hdc: HDC) {
    let w = st.cw;
    let h = st.ch;
    let full = RECT { left: 0, top: 0, right: w, bottom: h };
    // 毛玻璃开启且原生 Acrylic 生效：画布是 32bpp 预乘 ARGB，底层只铺一层薄窗口底色，
    // 主题 tint 由系统 Acrylic 承担、模糊由 DWM 在窗口背后实时合成；关闭/不支持时走不透明纯色背景
    let glass_ok = glass_draw_on() && is_glass_mode();
    if glass_ok {
        if !fill_bg_glass(argb_alpha(C_BG(), glass_tint_alpha())) {
            fill_rect_alpha(hdc, &full, C_BG(), glass_tint_alpha());
        }
    } else if !fill_bg_opaque(crate::theme::to_argb(C_BG())) {
        fill_rect_color(hdc, &full, C_BG());
    }
    let now = st.now_ms();

    if st.mode == Mode::Config {
        crate::redesign::draw_main(st, hdc);
        return;
    }

    if st.mode == Mode::Editor {
        draw_editor_compact(st, hdc);
    }

    // Editor 模式按钮 + 自绘窗口按钮（Config 页的 Row/Nav/Info/Slider 由 redesign 自己绘制）
    for (i, b) in st.buttons.iter().enumerate() {
        if !b.visible {
            continue;
        }
        let hovered = st.hover == Some(i);
        let pressed = st.pressed == Some(i);
        let rc = RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h };
        match b.kind {
            BtnKind::Custom | BtnKind::Row | BtnKind::Nav | BtnKind::Info | BtnKind::Slider => {}
            BtnKind::Chrome => {
                let is_close = b.label == "close";
                if hovered {
                    let bg = if is_close { C_DANGER_BG() } else { C_NAV_HOVER() };
                    round_box_g(hdc, &rc, st.px(7.0), bg, None, if is_close { GlassKind::Tinted } else { GlassKind::SubtleHover });
                }
                let col = if is_close && hovered { C_DANGER() } else { C_TEXT2() };
                let cx0 = b.x + b.w / 2;
                let cy0 = b.y + b.h / 2;
                let d = st.px(5.0);
                let lw = ((1.2 * st.scale).round() as i32).max(2);
                if is_close {
                    line(hdc, cx0 - d, cy0 - d, cx0 + d, cy0 + d, col, lw);
                    line(hdc, cx0 - d, cy0 + d, cx0 + d, cy0 - d, col, lw);
                } else {
                    line(hdc, cx0 - d, cy0, cx0 + d, cy0, col, lw);
                }
            }
            BtnKind::Primary => {
                if b.id == BTN_SAVE && st.save_anim_until > now {
                    round_box_fa(hdc, &rc, st.px(9.0), C_GREEN(), None, Some(248));
                    let mut r = rc;
                    text_in(hdc, "✓ 已保存", &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn, C_WHITE);
                } else {
                    let fill = if pressed { C_ACCENT_DARKER() } else if hovered { C_ACCENT_DARK() } else { C_ACCENT() };
                    round_box_fa(hdc, &rc, st.px(9.0), fill, None, Some(248));
                    let mut r = rc;
                    text_in(hdc, tr(b.label), &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn, C_WHITE);
                }
            }
            BtnKind::Secondary => {
                // Fluent 弱填充风格次级按钮：默认柔和暖灰填充、无边框，悬停底色递进
                let fill = if pressed { C_PRESS_LIGHT() } else if hovered { C_SECONDARY_HOVER() } else { C_SECONDARY_BG() };
                round_box_g(hdc, &rc, st.px(8.0), fill, None, GlassKind::Auto);
                let mut r = rc;
                text_in(hdc, tr(b.label), &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn, if hovered { C_TITLE() } else { C_TEXT2() });
            }
            BtnKind::Danger => {
                if b.id == BTN_DELETE && st.del_armed_until > now {
                    // 两段确认中的实心红按钮 + 底部 3 秒倒计时进度条
                    let fill = if hovered || pressed { C_DANGER_SOLID_HOVER() } else { C_DANGER() };
                    round_box(hdc, &rc, st.px(9.0), fill, None);
                    let mut rt = RECT { left: rc.left, top: rc.top, right: rc.right, bottom: rc.bottom - st.px(6.0) };
                    text_in(hdc, "确认删除", &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn, C_WHITE);
                    let bx0 = rc.left + st.px(10.0);
                    let bw_total = (rc.right - rc.left) - st.px(20.0);
                    let pb_top = rc.bottom - st.px(7.0);
                    let ptr = RECT { left: bx0, top: pb_top, right: bx0 + bw_total, bottom: pb_top + st.px(3.0) };
                    round_box(hdc, &ptr, st.px(1.0), C_DANGER_SOLID_HOVER(), None);
                    let rem = ((st.del_armed_until - now) as f32 / 3000.0).clamp(0.0, 1.0);
                    let fw = (bw_total as f32 * rem).round() as i32;
                    if fw >= 2 {
                        let fr = RECT { left: bx0, top: pb_top, right: bx0 + fw, bottom: ptr.bottom };
                        round_box(hdc, &fr, st.px(1.0), C_WHITE, None);
                    }
                } else {
                    // 低调幽灵红按钮：默认无底色，悬停淡红底
                    let fill = if pressed { C_DANGER_PRESS() } else if hovered { C_DANGER_BG() } else { C_BG() };
                    if !(glass_ok && !hovered && !pressed) {
                        round_box_g(hdc, &rc, st.px(9.0), fill, if hovered { Some(C_DANGER_BORDER()) } else { None }, if hovered || pressed { GlassKind::Tinted } else { GlassKind::Auto });
                    }
                    let mut r = rc;
                    text_in(hdc, "删除备注", &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn, C_DANGER_TEXT());
                }
            }
            BtnKind::Link => {
                if hovered {
                    round_box_g(hdc, &rc, st.px(6.0), C_ACCENT_SOFT(), None, GlassKind::AccentSoft);
                }
                let (lbl, col) = if b.id == BTN_COPY_ED_PATH {
                    if st.path_copied_until > now { ("已复制", C_GREEN_TEXT()) } else { (tr(b.label), C_ACCENT_TEXT()) }
                } else {
                    (tr(b.label), C_ACCENT_TEXT())
                };
                let mut r = rc;
                text_in(hdc, lbl, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, col);
            }
        }
    }

    draw_window_border(hdc, w, h);
}