//! AI 访问页：MCP hero（标题 + 复制配置 / 复制 AI 提示词）+ JSON 配置面板 + 11 个工具双列网格。
use crate::consts::{BTN_COPY_AI_PROMPT, BTN_COPY_MCP, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER};
use crate::i18n::tr;
use crate::modcfg::mod_is_hidden;
use crate::state::State;
use crate::glass::GlassKind;
use crate::theme::{C_ACCENT_SOFT, C_ACCENT_TEXT, C_FAINT, C_GREEN_TEXT, C_MUTED, C_ROW_BORDER, C_SUCCESS_BG, C_SUCCESS_BORDER, C_SURFACE, C_TEXT2, C_TITLE, line, round_box_g, text_in, text_width_px};
use crate::ui_types::{Btn, BtnKind};
use crate::win32::{HDC, RECT};
use crate::redesign::{geom, kit};

const TOOLS: [(&str, &str); 11] = [
    ("note_query", "Q"), ("note_list", "L"), ("note_add", "A"), ("note_update", "U"),
    ("note_set", "S"), ("note_delete", "D"), ("folder_inspect", "I"), ("note_search", "F"),
    ("note_batch_set", "B"), ("note_stats", "T"), ("note_undo", "Z"),
];

fn tool_desc(i: usize) -> String {
    let s: &'static str = match i {
        0 => tr("查询指定文件夹备注"), 1 => tr("列出子文件夹备注"), 2 => tr("新增备注（已有则跳过）"),
        3 => tr("修改已有备注"), 4 => tr("新增或覆盖备注"), 5 => tr("删除备注（可撤销）"),
        6 => tr("目录体检/统计/关联/过时"), 7 => tr("关键词与 #标签 搜索"), 8 => tr("整批校验后批量写入"),
        9 => tr("标签分布与备注统计"), _ => tr("按批次或单目录回滚"),
    };
    s.to_string()
}

pub struct Plan { pub hero_h: i32, pub cfg_vis: bool, pub panel_y: i32, pub panel_h: i32, pub caption_y: i32, pub tools_hdr_y: i32, pub grid_y: i32, pub chip_h: i32, pub end_y: i32 }

pub fn build_plan(st: &State) -> Plan {
    let cfg_vis = !mod_is_hidden("mcp_config");
    let hero_h = st.px(46.0);
    let mut y = hero_h + st.px(10.0);
    let (panel_y, panel_h, caption_y) = if cfg_vis {
        let py = y;
        let ph = st.px(126.0);
        y += ph;
        let cy = y + st.px(8.0);
        y = cy + st.px(22.0);
        (py, ph, cy)
    } else { (y, 0, y) };
    y += st.px(14.0);
    let tools_hdr_y = y;
    let grid_y = y + st.px(30.0);
    let chip_h = st.px(46.0);
    let rows = TOOLS.len().div_ceil(2);
    let end_y = grid_y + rows as i32 * chip_h + (rows as i32 - 1).max(0) * st.px(8.0) + st.px(22.0);
    Plan { hero_h, cfg_vis, panel_y, panel_h, caption_y, tools_hdr_y, grid_y, chip_h, end_y }
}

pub fn layout(st: &mut State) {
    let plan = build_plan(st);
    let start = st.buttons.len();
    let top = geom::content_top(st);
    let cx = st.content_x();
    let cw = st.content_w();
    let right = cx + cw - st.px(2.0);
    let h = st.px(30.0);
    let ai_w = geom::pill_w(st, tr("复制 AI 提示词"), 12.5, 14.0, 116.0);
    let ai_x = right - ai_w;
    st.buttons.push(Btn { x: ai_x, y: top + st.px(7.0), w: ai_w, h, id: BTN_COPY_AI_PROMPT, label: "复制 AI 提示词", kind: BtnKind::Primary, visible: true });
    if plan.cfg_vis {
        let cfg_w = geom::pill_w(st, tr("复制配置"), 12.5, 14.0, 82.0);
        st.buttons.push(Btn { x: ai_x - st.px(8.0) - cfg_w, y: top + st.px(7.0), w: cfg_w, h, id: BTN_COPY_MCP, label: "复制配置", kind: BtnKind::Secondary, visible: true });
    }
    let end_abs = top + plan.end_y;
    geom::finish_scroll(st, start, geom::content_top(st), end_abs);
}

/// 极简 JSON 高亮：字符串后紧跟冒号为 key（强调蓝），否则为字符串值（绿色），其余用正文色。
fn draw_json_line(st: &State, hdc: HDC, x: i32, y: i32, w: i32, line: &str) {
    let lh = st.px(17.0);
    let f = st.font_mono;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut sx = x;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'"' { j += if bytes[j] == b'\\' { 2 } else { 1 }; }
            let end = (j + 1).min(bytes.len());
            let seg = &line[i..end];
            let mut k = end;
            while k < bytes.len() && bytes[k] == b' ' { k += 1; }
            let is_key = k < bytes.len() && bytes[k] == b':';
            let col = if is_key { C_ACCENT_TEXT() } else { C_GREEN_TEXT() };
            let sw = text_width_px(hdc, f, seg);
            if sx < x + w {
                let mut rr = RECT { left: sx, top: y, right: (sx + sw + st.px(2.0)).min(x + w), bottom: y + lh };
                text_in(hdc, seg, &mut rr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, f, col);
            }
            sx += sw;
            i = end;
            continue;
        }
        let start_i = i;
        while i < bytes.len() && bytes[i] != b'"' { i += 1; }
        let seg = &line[start_i..i];
        let sw = text_width_px(hdc, f, seg);
        if sx < x + w {
            let mut rr = RECT { left: sx, top: y, right: (sx + sw + st.px(2.0)).min(x + w), bottom: y + lh };
            text_in(hdc, seg, &mut rr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f, C_TEXT2());
        }
        sx += sw;
    }
}

pub fn draw(st: &State, hdc: HDC) {
    let plan = build_plan(st);
    let top = geom::content_top(st) - st.page_scroll;
    let cx = st.content_x();
    let cw = st.content_w();
    let right = cx + cw - st.px(2.0);
    let now = st.now_ms();

    // Hero
    let ai_btn = st.buttons.iter().find(|b| b.id == BTN_COPY_AI_PROMPT).map(|b| Btn { ..*b }).filter(|_| true);
    let btn_left = st.buttons.iter().find(|b| b.id == BTN_COPY_AI_PROMPT).map(|b| b.x).unwrap_or(right - st.px(126.0));
    let tile_s = st.px(38.0);
    let tile = geom::rect(cx, top + st.px(4.0), tile_s, tile_s);
    round_box_g(hdc, &tile, st.px(10.0), C_ACCENT_SOFT(), None, GlassKind::AccentSoft);
    let mut rt = tile;
    text_in(hdc, "AI", &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn, C_ACCENT_TEXT());
    let text_l = tile.right + st.px(11.0);
    let text_r = (btn_left - st.px(12.0)).max(text_l + st.px(40.0));
    let mut r1 = RECT { left: text_l, top: top + st.px(2.0), right: text_r, bottom: top + st.px(26.0) };
    text_in(hdc, tr("MCP 连接器"), &mut r1, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_btn, C_TITLE());
    let mut r2 = RECT { left: text_l, top: top + st.px(23.0), right: text_r, bottom: top + st.px(44.0) };
    text_in(hdc, tr("AI 读写备注 · 只写 desktop.ini，不动文件"), &mut r2, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());

    if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_COPY_AI_PROMPT && b.visible) {
        let rc = geom::rect(b.x, b.y, b.w, b.h);
        let hovered = geom::hovered_id(st, BTN_COPY_AI_PROMPT);
        if st.ai_prompt_copied_until > now {
            round_box_g(hdc, &rc, st.px(9.0), C_SUCCESS_BG(), Some(C_SUCCESS_BORDER()), GlassKind::Tinted);
            let mut r = rc;
            text_in(hdc, "✓ 已复制", &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, C_GREEN_TEXT());
        } else {
            kit::draw_pill(st, hdc, rc, tr("复制 AI 提示词"), kit::PillStyle::Primary, hovered, false);
        }
    }
    if plan.cfg_vis {
        if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_COPY_MCP && b.visible) {
            let rc = geom::rect(b.x, b.y, b.w, b.h);
            let hovered = geom::hovered_id(st, BTN_COPY_MCP);
            if st.mcp_copied_until > now {
                round_box_g(hdc, &rc, st.px(9.0), C_SUCCESS_BG(), Some(C_SUCCESS_BORDER()), GlassKind::Tinted);
                let mut r = rc;
                text_in(hdc, "✓ 已复制", &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, C_GREEN_TEXT());
            } else {
                kit::draw_pill(st, hdc, rc, tr("复制配置"), kit::PillStyle::Outline, hovered, false);
            }
        }
    }
    let _ = ai_btn;

    if plan.cfg_vis {
        let panel = geom::rect(cx, top + plan.panel_y, cw, plan.panel_h);
        round_box_g(hdc, &panel, st.px(13.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);
        let mut rh = RECT { left: panel.left + st.px(14.0), top: panel.top + st.px(5.0), right: panel.left + st.px(120.0), bottom: panel.top + st.px(29.0) };
        text_in(hdc, "mcp.json", &mut rh, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_mono_b, C_MUTED());
        let mut rr = RECT { left: panel.left + st.px(120.0), top: panel.top + st.px(5.0), right: panel.right - st.px(14.0), bottom: panel.top + st.px(29.0) };
        text_in(hdc, tr("自动填入本机程序路径"), &mut rr, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
        line(hdc, panel.left, panel.top + st.px(30.0), panel.right, panel.top + st.px(30.0), C_ROW_BORDER(), 1);
        let exe_escaped = st.exe.replace('\\', "\\\\");
        let cmd_line = format!("    \"command\": \"{}\",", exe_escaped);
        let lines = [
            "\"mcpServers\": {".to_string(),
            "  \"folder-remark\": {".to_string(),
            cmd_line,
            "    \"args\": [\"--mcp\"]".to_string(),
            "  }".to_string(),
            "}".to_string(),
        ];
        let lh = st.px(15.6);
        let mut ty = panel.top + st.px(35.0);
        let code_left = panel.left + st.px(14.0);
        let code_right = panel.right - st.px(12.0);
        for ln in &lines {
            if ty + lh > panel.bottom - st.px(2.0) { break; }
            draw_json_line(st, hdc, code_left, ty, (code_right - code_left).max(st.px(20.0)), ln);
            ty += lh;
        }
        let mut cap = RECT { left: cx + st.px(2.0), top: top + plan.caption_y, right: cx + cw, bottom: top + plan.caption_y + st.px(22.0) };
        text_in(hdc, tr("复制后粘贴到 AI 客户端的 MCP 设置即可接入；也可用命令行参数 --mcp 启动。"), &mut cap, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_FAINT());
    }

    // 工具区
    let hy = top + plan.tools_hdr_y + st.px(11.0);
    let title_r = kit::draw_group_title(st, hdc, cx, hy, tr("内置 MCP 工具 11 个"));
    let hint = tr("写入全部记入撤销历史");
    let hint_w = geom::text_w(st, hint, 11.5);
    if hint_w + st.px(20.0) < cw - (title_r - cx) {
        let mut rh = RECT { left: cx + cw - hint_w - st.px(2.0), top: hy - st.px(10.0), right: cx + cw - st.px(2.0), bottom: hy + st.px(10.0) };
        text_in(hdc, hint, &mut rh, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_tiny, C_FAINT());
    }
    let gap = st.px(10.0);
    let chip_w = (cw - gap) / 2;
    let gy = st.px(8.0);
    for (i, &(name, tag)) in TOOLS.iter().enumerate() {
        let col = (i % 2) as i32;
        let row = (i / 2) as i32;
        let l = cx + col * (chip_w + gap);
        let t = top + plan.grid_y + row * (plan.chip_h + gy);
        let rc = geom::rect(l, t, chip_w, plan.chip_h);
        round_box_g(hdc, &rc, st.px(11.0), C_SURFACE(), Some(C_ROW_BORDER()), GlassKind::Panel);
        let ts = st.px(26.0);
        let tile_rc = geom::rect(rc.left + st.px(10.0), t + (plan.chip_h - ts) / 2, ts, ts);
        round_box_g(hdc, &tile_rc, st.px(7.0), C_ACCENT_SOFT(), None, GlassKind::AccentSoft);
        let mut rt = tile_rc;
        text_in(hdc, tag, &mut rt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, st.font_btn_sm, C_ACCENT_TEXT());
        let by = t + st.px(8.0);
        let mut rn = RECT { left: tile_rc.right + st.px(10.0), top: by, right: rc.right - st.px(8.0), bottom: by + st.px(17.0) };
        text_in(hdc, name, &mut rn, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_mono_b, C_TITLE());
        let mut rd = RECT { left: tile_rc.right + st.px(10.0), top: by + st.px(16.0), right: rc.right - st.px(8.0), bottom: by + st.px(33.0) };
        text_in(hdc, &tool_desc(i), &mut rd, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, st.font_tiny, C_MUTED());
    }
}