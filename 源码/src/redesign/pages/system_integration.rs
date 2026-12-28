//! 系统与扩展页 · 资源管理器集成组：右键一级菜单、添加到用户 PATH（含用法抽屉与复制）。
//! 从常规页拆出，页面内只作为独立分组挂载。
use crate::consts::{BTN_PATH_COPY, BTN_PATH_USAGE, BTN_ROW_MENU, BTN_ROW_PATH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, SWITCH_H, SWITCH_W};
use crate::glass::GlassKind;
use crate::i18n::tr;
use crate::modcfg::mod_visible_ordered;
use crate::redesign::{geom, kit};
use crate::state::State;
use crate::theme::{C_ACCENT_DARK, C_ACCENT_TEXT, C_CODE_KEY, C_GREEN_TEXT, C_MUTED, C_ROW_BG, C_ROW_BORDER, C_ROW_HOVER, C_SUCCESS_BG, C_SUCCESS_BORDER, draw_chevron, round_box_g, text_in};
use crate::ui_types::{row_has_info, row_title, Btn, BtnKind};
use crate::win32::{HDC, RECT};

#[derive(Clone, Copy, PartialEq)]
pub enum Ctl { Switch, Path }

pub struct IntRow { pub key: &'static str, pub id: u32, pub y: i32, pub h: i32, pub ctl: Ctl }
pub struct IntPlan {
    pub head_y: i32,
    pub rows: Vec<IntRow>,
    pub drawer_h: i32,
    pub drawer_row: Option<(i32, i32)>,
    pub end_y: i32,
}

pub fn build(st: &State, start_y: i32) -> IntPlan {
    let mut y = start_y;
    let head_y = y;
    let ordered = mod_visible_ordered(&["gen_menu", "gen_path"]);
    let mut rows = Vec::new();
    let mut drawer_h = 0i32;
    let mut drawer_row = None;
    if !ordered.is_empty() { y += st.px(30.0); }
    for key in ordered {
        let (key, id, ctl): (&'static str, u32, Ctl) = match key.as_str() {
            "gen_menu" => ("gen_menu", BTN_ROW_MENU, Ctl::Switch),
            "gen_path" => ("gen_path", BTN_ROW_PATH, Ctl::Path),
            _ => continue,
        };
        let h = st.px(46.0);
        rows.push(IntRow { key, id, y, h, ctl });
        y += h;
        if ctl == Ctl::Path {
            drawer_h = (st.path_drawer_prog.clamp(0.0, 1.0) * st.px(74.0) as f32).round() as i32;
            if st.path_drawer_open || st.path_drawer_prog > 0.01 {
                drawer_row = Some((y + st.px(2.0), y + drawer_h));
                y += drawer_h;
            }
        }
    }
    IntPlan { head_y, rows, drawer_h: drawer_h.min(st.px(74.0)), drawer_row, end_y: y }
}

fn row_label(_st: &State, key: &str) -> &'static str {
    match key {
        "gen_menu" => row_title(BTN_ROW_MENU),
        "gen_path" => row_title(BTN_ROW_PATH),
        _ => "",
    }
}

fn switch_x(st: &State) -> i32 { geom::row_right(st, st.content_x(), st.content_w()) - st.px(SWITCH_W) }
fn usage_x(st: &State) -> i32 { geom::row_right(st, st.content_x(), st.content_w()) - st.px(48.0) }
fn cy(y: i32, h: i32) -> i32 { y + h / 2 }

pub fn layout(st: &mut State, plan: &IntPlan, top: i32) {
    let cx = st.content_x();
    let cw = st.content_w();
    for r in &plan.rows {
        let y = top + r.y;
        st.buttons.push(Btn { x: cx, y, w: cw, h: r.h, id: r.id, label: "", kind: BtnKind::Row, visible: true });
        if r.ctl == Ctl::Path {
            let ux = usage_x(st);
            st.buttons.push(Btn { x: ux, y: y + (r.h - st.px(28.0)) / 2, w: st.px(48.0), h: st.px(28.0), id: BTN_PATH_USAGE, label: "用法", kind: BtnKind::Link, visible: true });
            if let Some((dt, db)) = plan.drawer_row {
                let bh = (db - dt - st.px(6.0)).max(st.px(20.0));
                let bw = st.px(58.0);
                st.buttons.push(Btn {
                    x: geom::row_right(st, cx, cw) - bw, y: top + dt + (bh - st.px(26.0)) / 2, w: bw, h: st.px(26.0),
                    id: BTN_PATH_COPY, label: "复制", kind: BtnKind::Secondary, visible: st.path_drawer_prog > 0.55,
                });
            }
        }
        if row_has_info(r.id) {
            let lbl = row_label(st, r.key);
            let (band_top, band_h) = geom::row_label_band(st, y, r.h, false);
            st.buttons.push(geom::info_btn(st, r.id, lbl, geom::row_left(st, cx), band_top, band_h));
        }
    }
}

pub fn draw(st: &State, hdc: HDC, plan: &IntPlan, top: i32) {
    if plan.rows.is_empty() { return; }
    let cx = st.content_x();
    let cw = st.content_w();
    let sx = switch_x(st);
    let ux = usage_x(st);
    kit::draw_group_title(st, hdc, cx, top + plan.head_y + st.px(15.0), tr("资源管理器集成"));
    for (i, r) in plan.rows.iter().enumerate() {
        let y = top + r.y;
        if geom::hovered_id(st, r.id) {
            round_box_g(hdc, &geom::rect(cx, y, cw, r.h), st.px(9.0), C_ROW_HOVER(), None, GlassKind::SubtleHover);
        }
        let lbl = row_label(st, r.key);
        let (band_top, band_h) = geom::row_label_band(st, y, r.h, false);
        let label_r = geom::row_right(st, cx, cw) - st.px(128.0);
        kit::draw_row_label(st, hdc, geom::row_left(st, cx), band_top, band_h, label_r, lbl, 1.0);
        match r.ctl {
            Ctl::Switch => {
                let h = st.px(SWITCH_H);
                kit::draw_switch_state(st, hdc, r.id, sx, cy(y, r.h) - h / 2, st.menu_on);
            }
            Ctl::Path => {
                let w = st.px(SWITCH_W);
                let h = st.px(SWITCH_H);
                let swx = ux - st.px(10.0) - w;
                kit::draw_switch_state(st, hdc, r.id, swx, cy(y, r.h) - h / 2, st.path_on);
                let ur = geom::rect(ux, y + (r.h - st.px(28.0)) / 2, st.px(48.0), st.px(28.0));
                let uh = geom::hovered_id(st, BTN_PATH_USAGE);
                kit::draw_pill(st, hdc, ur, tr("用法"), kit::PillStyle::Link, uh, false);
                draw_chevron(hdc, ur.right - st.px(8.0), cy(y, r.h), 1, if uh { C_ACCENT_DARK() } else { C_ACCENT_TEXT() }, st.scale);
                draw_drawer(st, hdc, top, cx, cw, r, plan);
            }
        }
        if i + 1 < plan.rows.len() {
            let sep_y = y + r.h + if r.ctl == Ctl::Path { plan.drawer_h } else { 0 };
            kit::draw_divider(st, hdc, geom::row_left(st, cx), geom::row_right(st, cx, cw), sep_y);
        }
    }
}

fn draw_drawer(st: &State, hdc: HDC, top: i32, cx: i32, cw: i32, _r: &IntRow, plan: &IntPlan) {
    let prog = st.path_drawer_prog.clamp(0.0, 1.0);
    if prog <= 0.02 { return; }
    let Some((dt, db)) = plan.drawer_row else { return };
    let dy = top + dt;
    let dh = ((db - dt).max(st.px(20.0)) - st.px(6.0)).min((st.px(74.0) as f32 * prog).round() as i32);
    if dh <= st.px(8.0) { return; }
    let box_rc = geom::rect(cx, dy, cw, dh);
    round_box_g(hdc, &box_rc, st.px(11.0), C_ROW_BG(), Some(C_ROW_BORDER()), GlassKind::Recessed);
    if prog < 0.72 { return; }
    let cmd = "FolderRemark --set \"D:\\资料\" \"季度归档\"";
    let cp_w = st.px(58.0);
    let mut rc1 = RECT { left: cx + st.px(14.0), top: dy + st.px(8.0), right: cx + cw - st.px(14.0) - cp_w - st.px(8.0), bottom: dy + st.px(30.0) };
    text_in(hdc, cmd, &mut rc1, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_mono, C_CODE_KEY());
    let mut rc2 = RECT { left: cx + st.px(14.0), top: dy + st.px(32.0), right: cx + cw - st.px(14.0), bottom: dy + dh - st.px(4.0) };
    text_in(hdc, tr("也可右键菜单「备注」图形化编辑（新开的终端生效）"), &mut rc2, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
    if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_PATH_COPY && b.visible) {
        let rc = geom::rect(b.x, b.y, b.w, b.h);
        let copied = st.path_copied_until > st.now_ms();
        let hovered = geom::hovered_id(st, BTN_PATH_COPY);
        if copied {
            round_box_g(hdc, &rc, st.px(9.0), C_SUCCESS_BG(), Some(C_SUCCESS_BORDER()), GlassKind::Tinted);
            let mut rt = rc;
            text_in(hdc, tr("已复制"), &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, C_GREEN_TEXT());
        } else {
            kit::draw_pill(st, hdc, rc, tr("复制"), kit::PillStyle::Outline, hovered, false);
        }
    }
}
