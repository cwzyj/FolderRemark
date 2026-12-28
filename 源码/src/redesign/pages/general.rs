//! 常规设置页：只保留基础行为、界面语言与关于更新；悬停/快捷键/外观/系统集成各归其页。
use crate::consts::{APP_VERSION, BTN_AP_LANG_BASE, BTN_CHECK_UPDATE, BTN_ROW_CLOSESAVE, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, SWITCH_H, SWITCH_W};
use crate::glass::GlassKind;
use crate::i18n::{lang_is_en, tr};
use crate::modcfg::{mod_is_hidden, mod_visible_ordered};
use crate::redesign::{geom, kit, seg};
use crate::state::State;
use crate::theme::{C_FAINT, C_ROW_HOVER, C_TITLE, round_box_g, text_in};
use crate::ui_types::{row_has_info, row_title, Btn, BtnKind};
use crate::win32::{HDC, RECT};

#[derive(Clone, Copy, PartialEq)]
enum Ctl { Switch, Lang }

struct RowPlan { key: &'static str, id: u32, y: i32, h: i32, ctl: Ctl }
struct GroupPlan { title: &'static str, head_y: i32, rows: Vec<RowPlan> }
pub struct Plan {
    groups: Vec<GroupPlan>,
    pub lang_seg: seg::Plan,
    pub about_head_y: i32,
    pub version_y: i32,
    pub version_visible: bool,
    pub end_y: i32,
}

const GROUP_DEFS: [(&str, &[&str]); 2] = [
    ("编辑与窗口", &["gen_close_save"]),
    ("界面", &["gen_language"]),
];

fn lang_items() -> Vec<(u32, String)> {
    vec![(BTN_AP_LANG_BASE, "中文".to_string()), (BTN_AP_LANG_BASE + 1, "English".to_string())]
}

fn row_spec(key: &str) -> Option<(&'static str, u32, Ctl, i32)> {
    match key {
        "gen_close_save" => Some(("gen_close_save", BTN_ROW_CLOSESAVE, Ctl::Switch, 46)),
        "gen_language" => Some(("gen_language", 0, Ctl::Lang, 46)),
        _ => None,
    }
}

pub fn build_plan(st: &State) -> Plan {
    let mut y = 0i32;
    let mut groups = Vec::new();
    let mut lang_seg: Option<seg::Plan> = None;
    for (gi, (title, keys)) in GROUP_DEFS.iter().enumerate() {
        let keys = mod_visible_ordered(keys);
        let mut rows = Vec::new();
        let head_y = y;
        if !keys.is_empty() { y += st.px(30.0); }
        for key in keys {
            let Some((key, id, ctl, lh)) = row_spec(&key) else { continue };
            let h = st.px(lh as f32);
            if ctl == Ctl::Lang {
                lang_seg = Some(seg::plan(st, geom::row_right(st, st.content_x(), st.content_w()), y, h, &lang_items()));
            }
            rows.push(RowPlan { key, id, y, h, ctl });
            y += h;
        }
        if !rows.is_empty() {
            groups.push(GroupPlan { title, head_y, rows });
            if gi + 1 < GROUP_DEFS.len() { y += st.px(24.0); }
        }
    }
    let fallback_row = y;
    let lang_seg = lang_seg.unwrap_or_else(|| seg::plan(st, geom::row_right(st, st.content_x(), st.content_w()), fallback_row, st.px(46.0), &lang_items()));
    y += st.px(6.0);
    let about_head_y = y;
    y += st.px(30.0);
    let version_y = y;
    y += st.px(38.0);
    let version_visible = !mod_is_hidden("gen_update");
    let end_y = if version_visible { y + st.px(12.0) } else { about_head_y + st.px(12.0) };
    Plan { groups, lang_seg, about_head_y, version_y, version_visible, end_y }
}

fn row_label(_st: &State, key: &str) -> &'static str {
    match key {
        "gen_close_save" => row_title(BTN_ROW_CLOSESAVE),
        "gen_language" => tr("界面语言"),
        _ => "",
    }
}

fn switch_x(st: &State) -> i32 { geom::row_right(st, st.content_x(), st.content_w()) - st.px(SWITCH_W) }

pub fn layout(st: &mut State) {
    let plan = build_plan(st);
    let start = st.buttons.len();
    let top = geom::content_top(st);
    let cx = st.content_x();
    let cw = st.content_w();
    for g in &plan.groups {
        for r in &g.rows {
            let y = top + r.y;
            match r.ctl {
                Ctl::Switch => {
                    st.buttons.push(Btn { x: cx, y, w: cw, h: r.h, id: r.id, label: "", kind: BtnKind::Row, visible: true });
                }
                Ctl::Lang => seg::layout(st, &plan.lang_seg, top),
            }
            if r.ctl == Ctl::Switch && row_has_info(r.id) {
                let lbl = row_label(st, r.key);
                let (band_top, band_h) = geom::row_label_band(st, y, r.h, false);
                st.buttons.push(geom::info_btn(st, r.id, lbl, geom::row_left(st, cx), band_top, band_h));
            }
        }
    }
    if plan.version_visible {
        let bw = geom::pill_w(st, tr("检查更新"), 12.5, 14.0, 66.0);
        st.buttons.push(Btn {
            x: geom::row_right(st, cx, cw) - bw, y: top + plan.version_y + st.px(2.0), w: bw, h: st.px(30.0),
            id: BTN_CHECK_UPDATE, label: "检查更新", kind: BtnKind::Secondary, visible: true,
        });
    }
    let end_abs = top + plan.end_y;
    geom::finish_scroll(st, start, geom::content_top(st), end_abs);
}

pub fn draw(st: &State, hdc: HDC) {
    let plan = build_plan(st);
    let top = geom::content_top(st) - st.page_scroll;
    let cx = st.content_x();
    let cw = st.content_w();
    let sx = switch_x(st);

    for g in &plan.groups {
        kit::draw_group_title(st, hdc, cx, top + g.head_y + st.px(15.0), tr(g.title));
        for (i, r) in g.rows.iter().enumerate() {
            let y = top + r.y;
            let lbl = row_label(st, r.key);
            match r.ctl {
                Ctl::Switch => {
                    if geom::hovered_id(st, r.id) {
                        round_box_g(hdc, &geom::rect(cx, y, cw, r.h), st.px(9.0), C_ROW_HOVER(), None, GlassKind::SubtleHover);
                    }
                    let (band_top, band_h) = geom::row_label_band(st, y, r.h, false);
                    kit::draw_row_label(st, hdc, geom::row_left(st, cx), band_top, band_h, sx - st.px(12.0), lbl, 1.0);
                    let on = match r.id { BTN_ROW_CLOSESAVE => st.close_after_save, _ => false };
                    let h = st.px(SWITCH_H);
                    kit::draw_switch_state(st, hdc, r.id, sx, y + r.h / 2 - h / 2, on);
                }
                Ctl::Lang => {
                    let right = plan.lang_seg.track.left - st.px(12.0);
                    let (band_top, band_h) = geom::row_label_band(st, y, r.h, false);
                    kit::draw_row_label(st, hdc, geom::row_left(st, cx), band_top, band_h, right, lbl, 1.0);
                    seg::draw(st, hdc, &plan.lang_seg, top, lang_is_en() as i32);
                }
            }
            if i + 1 < g.rows.len() {
                kit::draw_divider(st, hdc, geom::row_left(st, cx), geom::row_right(st, cx, cw), y + r.h);
            }
        }
    }

    // 关于与更新
    if plan.version_visible {
        kit::draw_group_title(st, hdc, cx, top + plan.about_head_y + st.px(15.0), tr("关于与更新"));
        let vy = top + plan.version_y;
        let upd_left = st.buttons.iter().find(|b| b.id == BTN_CHECK_UPDATE && b.visible)
            .map(|b| b.x).unwrap_or(cx + cw - st.px(100.0));
        let text_right = upd_left - st.px(10.0);
let ver: &str = version_full_label();
        let mut r1 = RECT { left: geom::row_left(st, cx), top: vy, right: text_right, bottom: vy + st.px(34.0) };
        text_in(hdc, ver, &mut r1, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, C_TITLE());
        let tw = geom::text_w(st, ver, 12.5);
        let mut r2 = RECT { left: geom::row_left(st, cx) + tw + st.px(8.0), top: vy, right: text_right, bottom: vy + st.px(34.0) };
        text_in(hdc, tr("本地定制版 · 设置与备注仅保存在本机"), &mut r2, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
        if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_CHECK_UPDATE && b.visible) {
            let rc = geom::rect(b.x, b.y, b.w, b.h);
            let hovered = geom::hovered_id(st, BTN_CHECK_UPDATE);
            let lbl = if st.update_busy { tr("检查中…") } else if !st.update_latest.is_empty() { tr("已是最新") } else { tr("检查更新") };
            kit::draw_pill(st, hdc, rc, lbl, kit::PillStyle::Outline, hovered, st.pressed.and_then(|i| st.buttons.get(i)).map(|p| p.id) == Some(BTN_CHECK_UPDATE));
        }
    }
}

fn version_full_label() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| format!("FolderRemark v{}", APP_VERSION)).as_str()
}
