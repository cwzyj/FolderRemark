//! 外观与卡片页 · tab1「主界面模块」/ tab2「卡片与小窗」：模块显隐与排序列表 + 底部固定动作栏。
//! tab2 右侧内嵌「效果示例」实时预览（全宽度双列，预览宽随窗口在 240..288 逻辑 px 间平滑伸缩）。
use crate::appearance_ops::ap_keys_for_tab;
use crate::consts::{BTN_AP_MOD_DOWN, BTN_AP_MOD_RESET, BTN_AP_MOD_UP, BTN_AP_MODPILL_BASE, BTN_AP_MODROW_BASE, BTN_AP_MODVIS_BASE, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER};
use crate::i18n::{tr, trl};
use crate::modcfg::{MOD_CATALOG, mod_is_hidden, ModInfo};
use crate::state::State;
use crate::glass::GlassKind;
use crate::theme::{C_ACCENT, C_ACCENT_SOFT, C_ACCENT_TEXT, C_BG, C_FAINT, C_GREEN_TEXT, C_MUTED, C_ROW_BG, C_ROW_BORDER, C_ROW_HOVER, C_SUCCESS_BG, C_SURFACE, C_TITLE, gp_clip_reset, gp_clip_set, lerp_color, line, round_box_g, text_in};
use crate::ui_types::{Btn, BtnKind};
use crate::win32::{HDC, IntersectClipRect, RECT, RestoreDC, SaveDC};
use crate::redesign::{geom, kit};
use super::appearance_mod_preview::draw_mod_preview;

pub const MODBAR_H: f32 = 42.0;
// tab2 右列预览：list-detail 模式，预览列随窗口在 272..400 逻辑 px 间收放，高度贴合内容区（不压动作栏）
const TAB2_PANEL_MIN_W: f32 = 272.0;
const TAB2_PANEL_MAX_W: f32 = 400.0;
const TAB2_PANEL_RATIO: f32 = 0.56;
const TAB2_PANEL_GAP: f32 = 18.0;
const TAB2_PANEL_TOP: f32 = 12.0;
const TAB2_PANEL_MIN_H: f32 = 264.0;
const TAB2_PANEL_MAX_H: f32 = 440.0;

enum Item { Sub { label: String, y: i32 }, Row { key: String, idx: usize, y: i32, h: i32 } }
pub struct Plan {
    pub list_y: i32,
    items: Vec<Item>,
    pub end_y: i32,
    pub keys: Vec<String>,
    pub sel_idx: usize,
    pub hidden_n: usize,
    pub left_w: i32,
    panel: Option<(i32, i32, i32, i32)>,
    panel_sticky: bool,
}

fn mod_meta(key: &str) -> Option<&'static ModInfo> { MOD_CATALOG.iter().find(|m| m.key == key) }

/// tab2 列表专用短名：分组标题已说明是「编辑小窗 / 悬停卡片」，行内不再带前缀和长说明小字。
fn short_label(key: &str) -> &'static str {
    match key {
        "ed_history" => tr("历史与常用"),
        "ed_links" => tr("关联与标签"),
        "ed_rollback" => tr("回滚上次修改"),
        "ed_meter" => tr("字数进度条"),
        "hc_tags" => tr("彩色标签行"),
        "hc_stats" => tr("目录统计行"),
        "hc_stale" => tr("过时提醒"),
        _ => tr("模块"),
    }
}

pub fn build_plan(st: &State) -> Plan {
    let cx = st.content_x();
    let cw = st.content_w();
    let keys = ap_keys_for_tab(st.ap_tab);
    let sel_idx = keys.iter().position(|k| k == &st.ap_sel_key).unwrap_or(0);
    let hidden_n = keys.iter().filter(|k| mod_is_hidden(k)).count();
    // tab2 全宽度范围都保持双列：右侧预览宽度随窗口平滑伸缩（272..400 逻辑像素），拖动窗口时左列连续变化不跳列。
    let panel_w = (((cw as f32) * TAB2_PANEL_RATIO).round() as i32).clamp(st.px(TAB2_PANEL_MIN_W), st.px(TAB2_PANEL_MAX_W));
    let gap = st.px(TAB2_PANEL_GAP);
    let left_w = if st.ap_tab == 2 { (cw - panel_w - gap).max(st.px(160.0)) } else { cw };
    let mut y = if st.ap_tab == 2 { st.px(26.0) } else { st.px(44.0) };
    let list_y = y;
    let mut items = Vec::new();
    let mut last_group: Option<u8> = None;
    let subhead = if st.ap_tab == 2 { Some(("编辑小窗", "悬停卡片")) } else { None };
    let row_h_logical = if st.ap_tab == 2 { 39.0 } else { 46.0 };
    let row_gap_logical = if st.ap_tab == 2 { 4.0 } else { 6.0 };
    let sub_h_logical = if st.ap_tab == 2 { 21.0 } else { 24.0 };
    let group_gap_logical = if st.ap_tab == 2 { 5.0 } else { 8.0 };
    for (idx, key) in keys.iter().enumerate() {
        if let Some(m) = mod_meta(key) {
            if let Some((g1, g2)) = subhead {
                if last_group != Some(m.group) {
                    if last_group.is_some() { y += st.px(group_gap_logical); }
                    items.push(Item::Sub { label: if m.group == 1 { g1.to_string() } else { g2.to_string() }, y });
                    y += st.px(sub_h_logical);
                    last_group = Some(m.group);
                }
            }
        }
        let h = st.px(row_h_logical);
        items.push(Item::Row { key: key.clone(), idx, y, h });
        y += h + st.px(row_gap_logical);
    }
    let list_bottom = if st.ap_tab == 2 { y - st.px(row_gap_logical) } else { y };
    let (panel, panel_sticky, end_y) = if st.ap_tab == 2 {
        // 预览列高度按内容区（页签栏下方到动作栏上沿）动态适配，避免固定 344 留下上下空档或压到动作栏
        let base_abs = super::appearance::base_top(st) + st.px(2.0);
        let px_x = cx + cw - panel_w;
        let px_y = st.px(TAB2_PANEL_TOP);
        let avail = (modbar_rect(st).top - st.px(8.0) - (base_abs + px_y)).max(st.px(200.0));
        let ph = avail.clamp(st.px(TAB2_PANEL_MIN_H), st.px(TAB2_PANEL_MAX_H));
        (Some((px_x, px_y, panel_w, ph)), true, list_bottom.max(px_y + ph))
    } else {
        (None, false, y + st.px(14.0))
    };
    Plan { list_y, items, end_y, keys, sel_idx, hidden_n, left_w, panel, panel_sticky }
}

pub fn modbar_rect(st: &State) -> RECT {
    let h = st.px(MODBAR_H);
    let y = geom::content_bottom(st) - h;
    geom::rect(st.content_x(), y, st.content_w(), h)
}

struct Act { id: u32, label: String, x: i32, y: i32, w: i32, h: i32, disabled: bool }

fn actions(st: &State, plan: &Plan) -> (Vec<Act>, i32) {
    let bar = modbar_rect(st);
    let sel_key = plan.keys.get(plan.sel_idx).cloned().unwrap_or_default();
    let sel_meta = mod_meta(&sel_key);
    let hidden = mod_is_hidden(&sel_key);
    let up_dis = match sel_meta { Some(m) => { let same: Vec<String> = plan.keys.iter().filter(|k| mod_meta(k).map(|x| x.group == m.group).unwrap_or(false)).cloned().collect(); same.first().map(|k| k == &sel_key).unwrap_or(true) } None => true };
    let down_dis = match sel_meta { Some(m) => { let same: Vec<String> = plan.keys.iter().filter(|k| mod_meta(k).map(|x| x.group == m.group).unwrap_or(false)).cloned().collect(); same.last().map(|k| k == &sel_key).unwrap_or(true) } None => true };
    let defs: [(u32, String, bool); 4] = [
        (BTN_AP_MOD_UP, tr("上移").to_string(), up_dis),
        (BTN_AP_MOD_DOWN, tr("下移").to_string(), down_dis),
        (BTN_AP_MODVIS_BASE, if hidden { tr("显示") } else { tr("隐藏") }.to_string(), false),
        (BTN_AP_MOD_RESET, tr("恢复全部默认").to_string(), false),
    ];
    let h = st.px(28.0);
    let gap = st.px(6.0);
    let sep = st.px(11.0);
    let widths: Vec<i32> = defs.iter().map(|(_, l, _)| geom::pill_w(st, l, 12.5, 12.0, 48.0)).collect();
    let total: i32 = widths.iter().sum::<i32>() + gap * 3 + sep;
    // tab2 左侧是列表列：动作条贴左对齐，和列表保持同一左锚点；tab1 保持贴右。
    let mut ax = if st.ap_tab == 2 { bar.left + st.px(8.0) } else { bar.right - st.px(8.0) - total };
    let ay = bar.top + (bar.bottom - bar.top - h) / 2;
    let mut out = Vec::new();
    for (i, (id, label, dis)) in defs.into_iter().enumerate() {
        if i == 3 { ax += sep; }
        out.push(Act { id, label, x: ax, y: ay, w: widths[i], h, disabled: dis });
        ax += widths[i] + gap;
    }
    (out, total)
}

pub fn layout(st: &mut State, base_top: i32) {
    st.ap_scroll = 0;
    let plan = build_plan(st);
    let start = st.buttons.len();
    let cx = st.content_x();
    let lw = plan.left_w;
    let bar = modbar_rect(st);
    let view_bottom = bar.top - st.px(8.0);
    // 窄窗时略收窄右端状态胶囊，给左侧短名留出完整显示宽度，避免出现「回滚上次…」省略
    let pill_w = if st.ap_tab == 2 && lw < st.px(215.0) { st.px(52.0) } else { st.px(60.0) };
    let pill_h = st.px(24.0);
    for it in &plan.items {
        if let Item::Row { idx, y, h, .. } = it {
            let ay = base_top + *y;
            st.buttons.push(Btn { x: cx, y: ay, w: lw, h: *h, id: BTN_AP_MODROW_BASE + *idx as u32, label: "模块行", kind: BtnKind::Custom, visible: true });
            st.buttons.push(Btn { x: cx + lw - st.px(12.0) - pill_w, y: ay + (*h - pill_h) / 2, w: pill_w, h: pill_h, id: BTN_AP_MODPILL_BASE + *idx as u32, label: "可见", kind: BtnKind::Custom, visible: true });
        }
    }
    geom::finish_scroll_to(st, start, base_top, base_top + plan.end_y, view_bottom);
    // 底部固定动作栏（不随列表滚动）
    let (acts, _) = actions(st, &plan);
    for a in acts {
        st.buttons.push(Btn { x: a.x, y: a.y, w: a.w, h: a.h, id: a.id, label: "", kind: BtnKind::Secondary, visible: true });
    }
}

fn draw_action(st: &State, hdc: HDC, a: &Act) {
    let rc = geom::rect(a.x, a.y, a.w, a.h);
    let hov = !a.disabled && geom::hovered_id(st, a.id);
    if a.disabled {
        round_box_g(hdc, &rc, st.px(9.0), lerp_color(C_SURFACE(), C_BG(), 0.4), Some(C_ROW_BORDER()), GlassKind::Subtle);
        let mut rt = rc;
        text_in(hdc, &a.label, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, lerp_color(C_MUTED(), C_FAINT(), 0.65));
    } else {
        kit::draw_pill(st, hdc, rc, &a.label, kit::PillStyle::Outline, hov, false);
    }
}

#[allow(clippy::too_many_arguments)] // 绘制/布局统一签名，参数均为几何或样式标量
fn draw_pill_btn(st: &State, hdc: HDC, x: i32, y: i32, w: i32, h: i32, idx: usize, hidden: bool) {
    let pr = geom::rect(x, y, w, h);
    let phov = geom::hovered_id(st, BTN_AP_MODPILL_BASE + idx as u32);
    if hidden {
        kit::draw_pill_text(st, hdc, pr, tr("已隐藏"), if phov { C_ROW_BORDER() } else { C_ROW_BG() }, C_MUTED());
    } else {
        kit::draw_pill_text(st, hdc, pr, tr("显示中"), C_SUCCESS_BG(), C_GREEN_TEXT());
    }
}

#[allow(clippy::too_many_arguments)] // 绘制/布局统一签名，参数均为几何或样式标量
fn draw_row(st: &State, hdc: HDC, x: i32, y: i32, w: i32, key: &str, idx: usize, h: i32, sel: bool) {
    let hidden = mod_is_hidden(key);
    let hovered = geom::hovered_id(st, BTN_AP_MODROW_BASE + idx as u32);
    let row_rc = geom::rect(x, y, w, h);
    if sel {
        round_box_g(hdc, &row_rc, st.px(10.0), C_ACCENT_SOFT(), Some(lerp_color(C_ACCENT_SOFT(), C_ACCENT(), 0.45)), GlassKind::Selected);
    } else if hovered {
        round_box_g(hdc, &row_rc, st.px(10.0), C_ROW_HOVER(), Some(C_ROW_BORDER()), GlassKind::PanelHover);
    } else {
        round_box_g(hdc, &row_rc, st.px(10.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);
    }
    let num = format!("{:02}", idx + 1);
    let mut rnum = RECT { left: x + st.px(14.0), top: y, right: x + st.px(40.0), bottom: y + h };
    text_in(hdc, &num, &mut rnum, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_mono, if sel { C_ACCENT_TEXT() } else { C_FAINT() });
    let pill_w = if st.ap_tab == 2 && w < st.px(215.0) { st.px(52.0) } else { st.px(60.0) };
    let text_r = x + w - st.px(12.0) - pill_w - st.px(8.0);
    if st.ap_tab == 2 {
        // 卡片与小窗：单行短名，去掉行内说明小字；左内边距略收，窄窗也能完整显示短名
        let mut rn = RECT { left: x + st.px(38.0), top: y, right: text_r, bottom: y + h };
        text_in(hdc, short_label(key), &mut rn, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_label, if hidden { C_MUTED() } else { C_TITLE() });
    } else {
        let meta = mod_meta(key);
        let name = meta.map(|m| m.name()).unwrap_or(key);
        let desc = meta.map(|m| m.desc()).unwrap_or("");
        let mut rn = RECT { left: x + st.px(44.0), top: y + st.px(5.0), right: text_r, bottom: y + st.px(24.0) };
        text_in(hdc, name, &mut rn, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn_sm, if hidden { C_MUTED() } else { C_TITLE() });
        let mut rde = RECT { left: x + st.px(44.0), top: y + st.px(23.0), right: text_r, bottom: y + st.px(42.0) };
        text_in(hdc, desc, &mut rde, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
    }
    draw_pill_btn(st, hdc, x + w - st.px(12.0) - pill_w, y + (h - st.px(24.0)) / 2, pill_w, st.px(24.0), idx, hidden);
}

pub fn draw(st: &State, hdc: HDC, base_top: i32) {
    let plan = build_plan(st);
    let top = base_top - st.page_scroll;
    let cx = st.content_x();
    let cw = st.content_w();
    let lw = plan.left_w;
    let bar = modbar_rect(st);
    let clip_rc = geom::rect(cx, base_top, cw, (bar.top - st.px(4.0) - base_top).max(0));
    gp_clip_set(&clip_rc);
    let saved = unsafe {
        let s = SaveDC(hdc);
        IntersectClipRect(hdc, cx, base_top, cx + cw, bar.top - st.px(4.0));
        s
    };

    // 页头：tab1 保持标题 + 一行说明 + 右侧统计；tab2 只留标题 + 一行已启用计数（去噪）
    kit::draw_group_title(st, hdc, cx, top + st.px(13.0), if st.ap_tab == 1 { tr("主界面模块") } else { tr("卡片与小窗") });
    if st.ap_tab == 1 {
        let desc = tr("控制备注总览、常规、外观与卡片、交互与快捷键、系统与扩展、AI 访问各页设置的显隐与顺序。");
        let mut rd = RECT { left: cx + st.px(2.0), top: top + st.px(25.0), right: cx + lw - st.px(2.0), bottom: top + st.px(42.0) };
        text_in(hdc, desc, &mut rd, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
        let stat = format!("{} {} · {} {} · {} {}", tr("显示"), plan.keys.len() - plan.hidden_n, tr("隐藏"), plan.hidden_n, tr("共"), plan.keys.len());
        let sw = geom::text_w(st, &stat, 11.5) + st.px(8.0);
        if (sw as f32) < lw as f32 * 0.55 {
            let mut rs = RECT { left: cx + lw - sw, top, right: cx + lw - st.px(2.0), bottom: top + st.px(26.0) };
            text_in(hdc, &stat, &mut rs, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
        }
    } else {
        let stat = format!("{} {} / {}", tr("已启用"), plan.keys.len() - plan.hidden_n, plan.keys.len());
        kit::draw_group_meta(st, hdc, cx + lw - st.px(2.0), top + st.px(13.0), &stat);
    }

    // 列表
    for it in &plan.items {
        match it {
            Item::Sub { label, y } => {
                let sy = top + *y;
                let mut rt = RECT { left: cx + st.px(6.0), top: sy, right: cx + lw, bottom: sy + st.px(20.0) };
                text_in(hdc, &trl(label), &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, C_FAINT());
            }
            Item::Row { key, idx, y, h } => {
                draw_row(st, hdc, cx, top + *y, lw, key, *idx, *h, *idx == plan.sel_idx);
            }
        }
    }

    // tab2 实时预览（始终双列、吸顶；内容区放得下时固定在页签下方）
    if let Some((px_x, px_y, px_w, px_h)) = plan.panel {
        let desired = top + px_y;
        let sticky_y = base_top + st.px(TAB2_PANEL_TOP);
        let fits = px_h + sticky_y + st.px(8.0) <= geom::content_bottom(st);
        let py = if plan.panel_sticky && fits { desired.max(sticky_y) } else { desired };
        draw_mod_preview(st, hdc, geom::rect(px_x, py, px_w, px_h));
    }

    // 底部固定动作栏（列表已裁剪在 bar 上方，滚动时不会透出到动作栏后面）
    if saved != 0 { unsafe { RestoreDC(hdc, saved); } }
    gp_clip_reset();
    round_box_g(hdc, &bar, st.px(12.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);
    let (acts, _) = actions(st, &plan);
    if st.ap_tab == 1 {
        let info = if plan.keys.is_empty() { format!("{} · {}", tr("主界面"), tr("无模块")) } else {
            format!("{} · {} {} / {}", tr("主界面"), tr("选中第"), plan.sel_idx + 1, plan.keys.len())
        };
        let first_act_x = acts.first().map(|a| a.x).unwrap_or(bar.right);
        let mut ri = RECT { left: bar.left + st.px(14.0), top: bar.top, right: (first_act_x - st.px(10.0)).max(bar.left + st.px(90.0)), bottom: bar.bottom };
        text_in(hdc, &info, &mut ri, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
    }
    for a in &acts { draw_action(st, hdc, a); }
    // 分隔线（隐藏/显示 与 恢复全部默认 之间）
    if let (Some(v), Some(r)) = (acts.get(2), acts.get(3)) {
        let sx = (v.x + v.w + r.x) / 2;
        line(hdc, sx, bar.top + st.px(10.0), sx, bar.bottom - st.px(10.0), C_ROW_BORDER(), 1);
    }
}