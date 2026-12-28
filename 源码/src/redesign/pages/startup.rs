//! 系统与扩展页：资源管理器集成 + 开机自启 + 插件管理（导入、列表、详情抽屉、移除撤销 snack、空态）。
use crate::consts::{BTN_PLUGIN_BASE, BTN_PLUGIN_DETAIL_BASE, BTN_PLUGIN_FILE, BTN_PLUGIN_REMOVE_BASE, BTN_PLUGIN_UNDO, BTN_ROW_AUTOSTART, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_PATH_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, PAGE_BTN_EXTRA_BASE, SWITCH_H, SWITCH_W};
use crate::i18n::{tr, trf};
use crate::modcfg::mod_is_hidden;
use crate::state::State;
use crate::glass::GlassKind;
use crate::theme::{C_ACCENT_SOFT, C_ACCENT_TEXT, C_DANGER, C_DANGER_BG, C_DANGER_TEXT, C_FAINT, C_MUTED, C_PILL_BG, C_ROW_BG, C_ROW_BORDER, C_ROW_HOVER, C_SECONDARY_BORDER, C_SURFACE, C_TEXT2, C_TITLE, round_box_g, text_in};
use crate::ui_types::{row_title, Btn, BtnKind};
use crate::util::fmt_file_mtime;
use crate::win32::{HDC, RECT};
use crate::redesign::{geom, kit};
use super::system_integration::{self, IntPlan};

pub struct PluginRowPlan { pub idx: usize, pub y: i32, pub h: i32, pub extra: i32 }
pub struct Plan {
    pub int: IntPlan,
    pub auto_head_y: Option<i32>,
    pub auto_row: Option<(i32, i32)>, // (y, h)
    pub plugins_head_y: Option<i32>,
    pub list_y: i32,
    pub rows: Vec<PluginRowPlan>,
    pub undo_y: Option<(i32, i32)>,
    pub empty_y: Option<(i32, i32)>,
    pub meta_y: i32,
    pub end_y: i32,
}

pub fn build_plan(st: &State) -> Plan {
    let int = system_integration::build(st, 0);
    let mut y = int.end_y;
    let auto_vis = !mod_is_hidden("st_autostart");
    let mut auto_head_y = None;
    let mut auto_row = None;
    if auto_vis {
        if y > 0 { y += st.px(24.0); }
        auto_head_y = Some(y);
        y += st.px(30.0);
        let h = st.px(46.0);
        auto_row = Some((y, h));
        y += h;
    }
    let mut plugins_head_y = None;
    let mut list_y = y;
    let mut rows = Vec::new();
    let mut undo_y = None;
    let mut empty_y = None;
    let mut meta_y = y;
    if !mod_is_hidden("st_plugins") {
        if y > 0 { y += st.px(24.0); }
        plugins_head_y = Some(y);
        y += st.px(38.0);
        list_y = y;
        let now = st.now_ms();
        if st.plugins.is_empty() {
            let h = st.px(76.0);
            empty_y = Some((y, h));
            y += h;
        } else {
            let prh = st.px(56.0);
            for i in 0..st.plugins.len() {
                let extra = if st.plugin_detail_idx == Some(i) {
                    (st.plugin_detail_prog.clamp(0.0, 1.0) * st.px(64.0) as f32).round() as i32
                } else { 0 };
                rows.push(PluginRowPlan { idx: i, y, h: prh, extra });
                y += prh + extra + st.px(4.0);
            }
        }
        if let Some((_n, _p, _on, _until)) = st.plugin_undo.as_ref().filter(|u| u.3 > now) {
            y += st.px(6.0);
            let h = st.px(38.0);
            undo_y = Some((y, h));
            y += h;
        }
        y += st.px(10.0);
        meta_y = y;
        y += st.px(30.0);
    }
    let end_y = y + st.px(18.0);
    Plan { int, auto_head_y, auto_row, plugins_head_y, list_y, rows, undo_y, empty_y, meta_y, end_y }
}

/// 插件行右侧「详情 / 移除」按钮几何：按当前语言文案实测宽，布局与绘制共用，避免英文长词重叠。
fn row_acts(st: &State, cx: i32, cw: i32, y: i32, rh: i32) -> (RECT, RECT) {
    let sw_x = geom::row_right(st, cx, cw) - st.px(SWITCH_W);
    let dh = st.px(28.0);
    let dw = (geom::text_w(st, tr("详情"), 12.5) + st.px(20.0)).max(st.px(44.0));
    let rw = (geom::text_w(st, tr("移除"), 12.5) + st.px(20.0)).max(st.px(44.0));
    let detail_x = sw_x - st.px(10.0) - dw;
    let rm_x = detail_x - st.px(2.0) - rw;
    let ry = y + (rh - dh) / 2;
    (geom::rect(detail_x, ry, dw, dh), geom::rect(rm_x, ry, rw, dh))
}

pub fn layout(st: &mut State) {
    let plan = build_plan(st);
    let start = st.buttons.len();
    let top = geom::content_top(st);
    let cx = st.content_x();
    let cw = st.content_w();
    st.plugin_max_scroll = 0;
    st.plugin_scroll = 0;
    system_integration::layout(st, &plan.int, top);
    if let Some((ry, rh)) = plan.auto_row {
        st.buttons.push(Btn { x: cx, y: top + ry, w: cw, h: rh, id: BTN_ROW_AUTOSTART, label: "", kind: BtnKind::Row, visible: true });
        let lbl = row_title(BTN_ROW_AUTOSTART);
        st.buttons.push(geom::info_btn(st, BTN_ROW_AUTOSTART, lbl, geom::row_left(st, cx), top + ry, rh));
    }
    if let Some(hy) = plan.plugins_head_y {
        let bw = geom::pill_w(st, tr("导入插件 ▾"), 12.5, 14.0, 94.0);
        st.buttons.push(Btn {
            x: geom::row_right(st, cx, cw) - bw, y: top + hy, w: bw, h: st.px(30.0),
            id: BTN_PLUGIN_FILE, label: "导入插件 ▾", kind: BtnKind::Secondary, visible: true,
        });
    }
    for r in &plan.rows {
        let y = top + r.y;
        st.buttons.push(Btn { x: cx, y, w: cw, h: r.h, id: BTN_PLUGIN_BASE + r.idx as u32, label: "", kind: BtnKind::Row, visible: true });
        let (drc, rrc) = row_acts(st, cx, cw, y, r.h);
        st.buttons.push(Btn { x: drc.left, y: drc.top, w: drc.right - drc.left, h: drc.bottom - drc.top, id: BTN_PLUGIN_DETAIL_BASE + r.idx as u32, label: "详情", kind: BtnKind::Link, visible: true });
        st.buttons.push(Btn { x: rrc.left, y: rrc.top, w: rrc.right - rrc.left, h: rrc.bottom - rrc.top, id: BTN_PLUGIN_REMOVE_BASE + r.idx as u32, label: "移除", kind: BtnKind::Link, visible: true });
        if r.extra >= st.px(36.0) {
            let cpw = geom::pill_w(st, tr("复制路径"), 12.5, 14.0, 72.0);
            st.buttons.push(Btn {
                x: geom::row_right(st, cx, cw) - cpw, y: y + r.h + st.px(12.0), w: cpw, h: st.px(26.0),
                id: PAGE_BTN_EXTRA_BASE + r.idx as u32, label: "复制路径", kind: BtnKind::Link, visible: true,
            });
        }
    }
    if let Some((uy, uh)) = plan.undo_y {
        let uw = geom::pill_w(st, tr("撤销"), 12.5, 12.0, 56.0);
        st.buttons.push(Btn { x: geom::row_right(st, cx, cw) - uw, y: top + uy + (uh - st.px(26.0)) / 2, w: uw, h: st.px(26.0), id: BTN_PLUGIN_UNDO, label: "撤销", kind: BtnKind::Link, visible: true });
    }
    let end_abs = top + plan.end_y;
    geom::finish_scroll(st, start, geom::content_top(st), end_abs);
}

pub fn draw(st: &State, hdc: HDC) {
    let plan = build_plan(st);
    let top = geom::content_top(st) - st.page_scroll;
    let cx = st.content_x();
    let cw = st.content_w();
    let right = geom::row_right(st, cx, cw);

    system_integration::draw(st, hdc, &plan.int, top);
    if let Some((ry, rh)) = plan.auto_row {
        let y = top + ry;
        let hy = plan.auto_head_y.map(|h| top + h).unwrap_or(y - st.px(30.0));
        kit::draw_group_title(st, hdc, cx, hy + st.px(15.0), tr("启动"));
        let sw = st.px(SWITCH_W);
        let sh = st.px(SWITCH_H);
        if geom::hovered_id(st, BTN_ROW_AUTOSTART) { round_box_g(hdc, &geom::rect(cx, y, cw, rh), st.px(9.0), C_ROW_HOVER(), None, GlassKind::SubtleHover); }
        let lbl = row_title(BTN_ROW_AUTOSTART);
        kit::draw_row_label(st, hdc, geom::row_left(st, cx), y, rh, right - sw - st.px(12.0), lbl, 1.0);
        kit::draw_switch_state(st, hdc, BTN_ROW_AUTOSTART, right - sw, y + (rh - sh) / 2, st.autostart_on);
    }

    if let Some(hy) = plan.plugins_head_y {
        // 插件分组头：标题 + 数量 | 右侧导入按钮（按按钮实际 y 对齐防滚动偏差）
        let head_cy = st.buttons.iter().find(|b| b.id == BTN_PLUGIN_FILE).map(|b| b.y + b.h / 2).unwrap_or(top + hy + st.px(15.0));
        // 标题底对齐分组头：滚动时 head_cy 已被 finish_scroll 修正
        let base_y = head_cy - st.px(15.0);
        let title_r = kit::draw_group_title(st, hdc, cx, head_cy, tr("插件"));
        let imp_btn = st.buttons.iter().find(|b| b.id == BTN_PLUGIN_FILE && b.visible);
        let imp_left = imp_btn.map(|b| b.x).unwrap_or(cx + cw - st.px(120.0));
        let mut rc = RECT { left: title_r + st.px(10.0), top: head_cy - st.px(10.0), right: imp_left - st.px(10.0), bottom: head_cy + st.px(10.0) };
        let pcount = st.plugins.len().to_string();
        text_in(hdc, &trf("共 {} 个 · 开启后随 FolderRemark 自启", &[&pcount]), &mut rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
        if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_PLUGIN_FILE && b.visible) {
            let br = geom::rect(b.x, b.y, b.w, b.h);
            kit::draw_pill(st, hdc, br, tr("导入插件 ▾"), kit::PillStyle::Outline, geom::hovered_id(st, BTN_PLUGIN_FILE), false);
        }
        let _ = base_y;

        if let Some((ey, eh)) = plan.empty_y {
            let boxr = geom::rect(cx, top + ey, cw, eh);
            round_box_g(hdc, &boxr, st.px(13.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);
            let mut rt = boxr;
            rt.left += st.px(16.0);
            rt.right -= st.px(16.0);
            text_in(hdc, tr("还没有插件：点右上角「导入插件 ▾」选择 .exe / .py 文件或所在文件夹"), &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, C_MUTED());
        }

        for r in &plan.rows {
            let y = top + r.y;
            let Some(p) = st.plugins.get(r.idx) else { continue };
            let row_id = BTN_PLUGIN_BASE + r.idx as u32;
            let hovered = geom::hovered_id(st, row_id);
            if hovered { round_box_g(hdc, &geom::rect(cx, y, cw, r.h), st.px(11.0), C_ROW_HOVER(), None, GlassKind::PanelHover); }
            // 插件首字母 tile（关闭时灰）
            let ts = st.px(28.0);
            let tile = geom::rect(geom::row_left(st, cx), y + (r.h - ts) / 2, ts, ts);
            let initial = p.name.chars().find(|c| !c.is_whitespace()).unwrap_or('P').to_uppercase().next().unwrap_or('P');
            let mut init_s = String::new();
            init_s.push(initial);
            round_box_g(hdc, &tile, st.px(8.0), if p.on { C_ACCENT_SOFT() } else { C_PILL_BG() }, None, if p.on { GlassKind::AccentSoft } else { GlassKind::Subtle });
            let mut rt = tile;
            text_in(hdc, &init_s, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, if p.on { C_ACCENT_TEXT() } else { C_FAINT() });

            // 右侧操作区：开关 + 详情 + 移除
            let sw_w = st.px(SWITCH_W);
            let sw_h = st.px(SWITCH_H);
            let sw_x = right - sw_w;
            kit::draw_switch_state(st, hdc, row_id, sw_x, y + (r.h - sw_h) / 2, p.on);
            let (drc, rrc) = row_acts(st, cx, cw, y, r.h);
            let detail_id = BTN_PLUGIN_DETAIL_BASE + r.idx as u32;
            let remove_id = BTN_PLUGIN_REMOVE_BASE + r.idx as u32;
            let active_detail = st.plugin_detail_idx == Some(r.idx);
            let dhov = geom::hovered_id(st, detail_id);
            if dhov || active_detail { round_box_g(hdc, &drc, st.px(7.0), if active_detail { C_ACCENT_SOFT() } else { C_ROW_HOVER() }, None, if active_detail { GlassKind::AccentSoft } else { GlassKind::SubtleHover }); }
            let mut rdt = drc;
            text_in(hdc, tr("详情"), &mut rdt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, if active_detail { C_ACCENT_TEXT() } else { C_MUTED() });
            let rhov = geom::hovered_id(st, remove_id);
            if rhov { round_box_g(hdc, &rrc, st.px(7.0), C_DANGER_BG(), None, GlassKind::Tinted); }
            let mut rrm = rrc;
            text_in(hdc, tr("移除"), &mut rrm, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, if rhov { C_DANGER_TEXT() } else { C_MUTED() });

            // 名称 + 缺失徽标 + 路径
            let text_l = tile.right + st.px(10.0);
            let text_r = (rrc.left - st.px(10.0)).max(text_l + st.px(60.0));
            let name_w = geom::text_w(st, &p.name, 12.5);
            let mut rn = RECT { left: text_l, top: y + st.px(7.0), right: (text_l + name_w + st.px(4.0)).min(text_r), bottom: y + st.px(28.0) };
            text_in(hdc, &p.name, &mut rn, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, if p.on { C_TITLE() } else { C_MUTED() });
            if p.missing {
                let bw = geom::pill_w(st, tr("文件不存在"), 11.5, 7.0, 58.0);
                let br = geom::rect((text_l + name_w + st.px(8.0)).min(text_r - bw), y + st.px(9.0), bw, st.px(20.0));
                kit::draw_pill_text(st, hdc, br, tr("文件不存在"), C_DANGER_BG(), C_DANGER());
            }
            let mut rp = RECT { left: text_l, top: y + st.px(28.0), right: text_r, bottom: y + st.px(49.0) };
            text_in(hdc, &p.path, &mut rp, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());

            // 详情抽屉
            if r.extra > st.px(6.0) && active_detail {
                let dy = y + r.h + st.px(2.0);
                let dh_total = (r.extra - st.px(4.0)).max(st.px(8.0));
                let panel = geom::rect(cx + st.px(2.0), dy, cw - st.px(4.0), dh_total);
                round_box_g(hdc, &panel, st.px(10.0), C_ROW_BG(), Some(C_ROW_BORDER()), GlassKind::Recessed);
                if r.extra >= st.px(38.0) {
                    let cp_w = geom::pill_w(st, tr("复制路径"), 12.5, 14.0, 72.0);
                    let mut r1 = RECT { left: panel.left + st.px(12.0), top: dy + st.px(6.0), right: panel.right - st.px(14.0) - cp_w - st.px(8.0), bottom: dy + st.px(26.0) };
                    text_in(hdc, &trf("路径：{}", &[&p.path]), &mut r1, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_TEXT2());
                    let mtime = fmt_file_mtime(&p.path);
                    let mtime_txt = if mtime.is_empty() { tr("修改时间：文件当前不存在").to_string() } else { trf("修改时间：{}（仅登记引用，源文件未移动）", &[&mtime]) };
                    let mut r2 = RECT { left: panel.left + st.px(12.0), top: dy + st.px(27.0), right: panel.right - st.px(12.0), bottom: dy + st.px(50.0) };
                    text_in(hdc, &mtime_txt, &mut r2, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
                    if let Some(btn) = st.buttons.iter().find(|b| b.id == PAGE_BTN_EXTRA_BASE + r.idx as u32 && b.visible) {
                        let brc = geom::rect(btn.x, btn.y, btn.w, btn.h);
                        kit::draw_pill(st, hdc, brc, tr("复制路径"), kit::PillStyle::Outline, geom::hovered_id(st, btn.id), false);
                    }
                }
            }
        }

        if let Some((uy, uh)) = plan.undo_y {
            if let Some((name, _, _, _)) = st.plugin_undo.as_ref().filter(|u| u.3 > st.now_ms()) {
                let snack = geom::rect(cx, top + uy, cw, uh);
                round_box_g(hdc, &snack, st.px(11.0), C_ACCENT_SOFT(), Some(C_SECONDARY_BORDER()), GlassKind::AccentSoft);
                let mut rs = RECT { left: snack.left + st.px(14.0), top: snack.top, right: snack.right - st.px(72.0), bottom: snack.bottom };
                text_in(hdc, &trf("已移除「{}」（源文件未删除）", &[name]), &mut rs, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_small, C_TEXT2());
                if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_PLUGIN_UNDO && b.visible) {
                    let brc = geom::rect(b.x, b.y, b.w, b.h);
                    kit::draw_pill(st, hdc, brc, tr("撤销"), kit::PillStyle::Link, geom::hovered_id(st, BTN_PLUGIN_UNDO), false);
                }
            }
        }
        let mut rm = RECT { left: geom::row_left(st, cx), top: top + plan.meta_y, right, bottom: top + plan.meta_y + st.px(28.0) };
        text_in(hdc, tr("插件仅登记引用，不移动源文件；支持 .exe / .py 文件或所在文件夹。"), &mut rm, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
    }
}
