//! 右键备注卡片预览：按真实 `FolderRemarkEditorWnd`（mode == Mode::Editor）的窗口结构还原：
//! 标题栏（文件夹名 + 最小化/关闭）、路径行 + 复制、聚焦输入卡片（备注正文 + 字数 + 进度条）、
//! 历史/常用胶囊 + 回滚上次、关联行 + + 关联、底部 删除备注 / 取消 / 保存。
//! 所有模块显隐直接读 `mod_is_hidden`（ed_history / ed_links / ed_rollback / ed_meter），与真实编辑小窗一致。
use crate::consts::{C_WHITE, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_PATH_ELLIPSIS, DT_RIGHT, DT_SINGLELINE, DT_TOP, DT_VCENTER, DT_WORDBREAK, MAX_NOTE_CHARS};
use crate::editor::ed_hist_chip_label;
use crate::i18n::tr;
use crate::ini::sanitize_note;
use crate::modcfg::mod_is_hidden;
use crate::state::State;
use crate::theme::{cached_font, C_ACCENT, C_ACCENT_TEXT, C_BG, C_DANGER_TEXT, C_FOCUS_HALO, C_INPUT_BG, C_MUTED, C_PILL_BG, C_ROW_BG, C_ROW_BORDER, C_SECONDARY_BG, C_SURFACE, C_SWITCH_OFF, C_TEXT, C_TEXT2, C_TITLE, cref, lerp_color, line, round_box, round_box_ring, text_in, text_width_px};
use crate::win32::{HDC, HFONT, RECT};
use crate::redesign::geom;

fn sp(v: f32, s: f32) -> i32 { ((v * s).round() as i32).max(0) }

fn draw_caption_button(st: &State, hdc: HDC, cx: i32, cy: i32, close: bool, col: u32) {
    let d = ((4.2 * st.scale).round() as i32).max(3);
    let lw = ((1.2 * st.scale).round() as i32).max(1);
    if close {
        line(hdc, cx - d, cy - d, cx + d, cy + d, col, lw);
        line(hdc, cx - d, cy + d, cx + d, cy - d, col, lw);
    } else {
        line(hdc, cx - d, cy, cx + d, cy, col, lw);
    }
}

fn draw_text_link(hdc: HDC, r: RECT, label: &str, font: HFONT, color: u32, align: u32) {
    if font.is_null() || r.right <= r.left { return; }
    let mut rc = r;
    text_in(hdc, label, &mut rc, align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, font, color);
}

/// 在 `stage` 舞台中居中绘制右键备注卡片预览（不画舞台底色）。
pub fn draw_editor_card_art(st: &State, hdc: HDC, stage: RECT) {
    if stage.right <= stage.left || stage.bottom <= stage.top { return; }
    let stage_bg = lerp_color(C_SURFACE(), C_ROW_BG(), 0.70);
    let avail_w = (stage.right - stage.left - st.px(24.0)).max(st.px(180.0));
    let avail_h = (stage.bottom - stage.top - st.px(20.0)).max(st.px(120.0));
    let ratio = 420.0 / 272.0;
    let card_w = avail_w.min(((avail_h as f32) * ratio).round() as i32).max(st.px(180.0));
    // 窄卡片时略增高度（不低于 186 逻辑 px），保证输入区能完整显示两行备注与历史/关联行
    let card_h = (((card_w as f32) / ratio).round() as i32).max(st.px(186.0).min(avail_h));
    let card = geom::rect(stage.left + (stage.right - stage.left - card_w) / 2, stage.top + (stage.bottom - stage.top - card_h) / 2, card_w, card_h);
    let s = card_w as f32 / 420.0;

    // 窗口投影 + 窗体外壳（真实编辑小窗底色 C_BG，圆角 12）
    let shadow = geom::rect(card.left + st.px(1.0), card.top + st.px(4.0), card_w, card_h);
    round_box(hdc, &shadow, st.px(12.0), lerp_color(stage_bg, cref(0x000000), 0.12), None);
    round_box(hdc, &card, st.px(12.0), C_BG(), Some(C_ROW_BORDER()));

    let pad_x = sp(14.0, s).max(st.px(9.0));
    let cx = card.left + pad_x;
    let cw = (card_w - pad_x * 2).max(st.px(100.0));
    let right = cx + cw;

    // 字体：随卡片宽度缩放，同时保持最小可读字号
    let fs_title = ((16.0 * s * 1.25).round() as i32).max(st.px(12.5));
    let fs_path = ((12.5 * s * 1.20).round() as i32).max(st.px(9.5));
    let fs_body = ((14.0 * s * 1.15).round() as i32).max(st.px(10.5));
    let fs_small = ((11.5 * s * 1.20).round() as i32).max(st.px(9.5));
    let fs_btn = ((14.0 * s * 1.05).round() as i32).max(st.px(10.0));
    let f_title = cached_font(fs_title, 700, "Microsoft YaHei UI");
    let f_path = cached_font(fs_path, 400, "Microsoft YaHei UI");
    let f_body = cached_font(fs_body, 400, "Microsoft YaHei UI");
    let f_small = cached_font(fs_small, 400, "Microsoft YaHei UI");
    let f_btn = cached_font(fs_btn, 600, "Microsoft YaHei UI");

    // 标题栏：文件夹名 + 最小化 / 关闭
    let title_top = card.top + sp(4.0, s).max(st.px(2.0));
    let title_h = sp(26.0, s).max(st.px(18.0));
    let cap_sz = sp(24.0, s).max(st.px(18.0));
    let close_x = right - cap_sz;
    let min_x = close_x - cap_sz - st.px(1.0);
    let cap_cy = title_top + title_h / 2;
    draw_caption_button(st, hdc, min_x + cap_sz / 2, cap_cy, false, C_MUTED());
    draw_caption_button(st, hdc, close_x + cap_sz / 2, cap_cy, true, C_MUTED());
    let mut rt = RECT { left: cx, top: title_top, right: min_x - st.px(4.0), bottom: title_top + title_h };
    text_in(hdc, tr("设计素材库"), &mut rt, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_title, C_TITLE());

    // 路径行 + 复制链接
    let path_top = title_top + title_h + sp(1.0, s).max(st.px(1.0));
    let path_h = sp(19.0, s).max(st.px(14.0));
    let copy_w = (text_width_px(hdc, f_small, tr("复制")) + st.px(8.0)).max(st.px(26.0)).min(cw / 4);
    let mut rp = RECT { left: cx, top: path_top, right: right - copy_w - st.px(6.0), bottom: path_top + path_h };
    let path_txt = format!("D:\\{}", tr("设计素材库"));
    text_in(hdc, &path_txt, &mut rp, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_PATH_ELLIPSIS | DT_NOPREFIX, f_path, C_MUTED());
    let mut rcopy = RECT { left: right - copy_w, top: path_top, right, bottom: path_top + path_h };
    text_in(hdc, tr("复制"), &mut rcopy, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_small, C_ACCENT_TEXT());

    // 自底向上锚定辅助行与按钮（与真实 state.rs Mode::Editor 布局公式一致）
    let btn_h = sp(28.0, s).max(st.px(20.0));
    let btn_y = card.bottom - sp(10.0, s).max(st.px(7.0)) - btn_h;
    let links_vis = !mod_is_hidden("ed_links");
    let hist_vis = !mod_is_hidden("ed_history");
    let rb_vis = !mod_is_hidden("ed_rollback");
    let meter_vis = !mod_is_hidden("ed_meter");
    let hist_row_vis = hist_vis || rb_vis;
    let links_top = btn_y - sp(32.0, s).max(st.px(23.0));
    let hist_top = if links_vis { links_top - sp(27.0, s).max(st.px(20.0)) } else { links_top };
    let aux_above = if hist_row_vis { hist_top } else if links_vis { links_top } else { btn_y - sp(10.0, s).max(st.px(6.0)) };
    let card_top = path_top + path_h + sp(6.0, s).max(st.px(4.0));
    let card_bottom = (aux_above - sp(6.0, s).max(st.px(4.0))).max(card_top + sp(58.0, s).max(st.px(44.0)));

    // 输入卡片（真实编辑小窗打开即聚焦：柔光蓝晕 + 2px 主色描边）
    let input = geom::rect(cx, card_top, cw, card_bottom - card_top);
    let halo_w = sp(3.0, s).max(st.px(2.0));
    let halo = geom::rect(input.left - halo_w, input.top - halo_w, input.right - input.left + halo_w * 2, input.bottom - input.top + halo_w * 2);
    round_box(hdc, &halo, sp(12.0, s).max(st.px(8.0)), C_FOCUS_HALO(), None);
    round_box_ring(hdc, &input, sp(10.0, s).max(st.px(8.0)), C_INPUT_BG(), C_ACCENT(), st.px(2.0).max(1));

    // 备注正文（示例正文 + @归档项目 关联，真实输入框文字为纯文本）
    let note_body = format!("{}\n@{}", tr("周五前整理完素材，发给设计组。"), tr("归档项目"));
    let in_pad_x = st.px(10.0).min(cw / 8);
    let meta_h = sp(21.0, s).max(st.px(16.0));
    let text_top = input.top + sp(8.0, s).max(st.px(5.0));
    let text_bottom = (input.bottom - meta_h).max(text_top + st.px(12.0));
    let mut rb = RECT { left: input.left + in_pad_x, top: text_top, right: input.right - in_pad_x, bottom: text_bottom };
    text_in(hdc, &note_body, &mut rb, DT_LEFT | DT_TOP | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX, f_body, C_TEXT());

    // 字数文本（始终保留） + 进度条（ed_meter 控制显隐）
    let cnt_w = st.px(52.0).min(cw / 4).max(st.px(38.0));
    let cnt_right = input.right - in_pad_x;
    let meta_top = input.bottom - meta_h;
    let mut rcc = RECT { left: cnt_right - cnt_w, top: meta_top, right: cnt_right, bottom: meta_top + sp(14.0, s).max(st.px(12.0)) };
    let note_len = sanitize_note(&note_body).chars().count();
    text_in(hdc, &format!("{} / {}", note_len, MAX_NOTE_CHARS), &mut rcc, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, f_small, C_MUTED());
    if meter_vis {
        let bar_h = sp(2.0, s).max(2);
        let pb_top = meta_top + sp(15.0, s).max(st.px(13.0));
        let pb = geom::rect(cnt_right - cnt_w, pb_top, cnt_w, bar_h);
        round_box(hdc, &pb, bar_h / 2, C_SWITCH_OFF(), None);
        let ratio_fill = (note_len as f32 / MAX_NOTE_CHARS as f32).clamp(0.0, 1.0);
        let mut fw = (cnt_w as f32 * ratio_fill).round() as i32;
        if note_len > 0 { fw = fw.max(sp(4.0, s).max(3)); }
        if fw >= 2 {
            let fr = geom::rect(pb.left, pb.top, fw.min(cnt_w), bar_h);
            round_box(hdc, &fr, bar_h / 2, C_ACCENT(), None);
        }
    }

    // 历史/常用胶囊 + 回滚上次
    let row_h = sp(22.0, s).max(st.px(18.0));
    if hist_row_vis {
        let rb_w = if rb_vis { text_width_px(hdc, f_small, tr("回滚上次")).max(st.px(32.0)) } else { 0 };
        let rb_w = rb_w + if rb_vis { st.px(8.0) } else { 0 };
        if rb_vis {
            let rr = RECT { left: (right - rb_w - st.px(2.0)).max(cx), top: hist_top, right, bottom: hist_top + row_h };
            draw_text_link(hdc, rr, tr("回滚上次"), f_small, C_ACCENT_TEXT(), DT_RIGHT);
        }
        if hist_vis {
            let lbl = tr("历史/常用");
            let lbl_w = text_width_px(hdc, f_small, lbl) + sp(7.0, s).max(st.px(6.0));
            let mut rl = RECT { left: cx, top: hist_top, right: cx + lbl_w, bottom: hist_top + row_h };
            text_in(hdc, lbl, &mut rl, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_small, C_MUTED());
            let chip_right = right - if rb_vis { rb_w + st.px(6.0) } else { 0 };
            let mut hx = cx + lbl_w + st.px(1.0);
            for raw in [tr("季度归档"), tr("客户提案")] {
                let chip_lbl = ed_hist_chip_label(raw);
                let tw = text_width_px(hdc, f_small, &chip_lbl);
                let chip_w = (tw + st.px(18.0)).max(st.px(46.0));
                if hx + chip_w > chip_right { break; }
                let chip_h = (row_h - st.px(2.0)).max(st.px(14.0));
                let cr = geom::rect(hx, hist_top + (row_h - chip_h) / 2, chip_w, chip_h);
                round_box(hdc, &cr, chip_h / 2, C_PILL_BG(), Some(C_ROW_BORDER()));
                let mut rtxt = RECT { left: cr.left + st.px(5.0), top: cr.top, right: cr.right - st.px(5.0), bottom: cr.bottom };
                text_in(hdc, &chip_lbl, &mut rtxt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, f_small, C_ACCENT_TEXT());
                hx += chip_w + st.px(4.0);
            }
        }
    }

    // 关联行 + + 关联
    if links_vis {
        let lbl = tr("关联");
        let lbl_w = text_width_px(hdc, f_small, lbl) + sp(6.0, s).max(st.px(4.0));
        let mut rl = RECT { left: cx, top: links_top, right: cx + lbl_w, bottom: links_top + row_h };
        text_in(hdc, lbl, &mut rl, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_small, C_MUTED());
        let plus = tr("+ 关联");
        let plus_tw = text_width_px(hdc, f_small, plus);
        let plus_w = (plus_tw + st.px(14.0)).max(sp(56.0, s)).min(cw / 3);
        let plus_rc = geom::rect(right - plus_w, links_top + (row_h - st.px(20.0).max(row_h - 2)) / 2, plus_w, st.px(20.0).max(row_h - 2));
        round_box(hdc, &plus_rc, st.px(8.0), C_SECONDARY_BG(), None);
        let mut rplus = plus_rc;
        text_in(hdc, plus, &mut rplus, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_small, C_TEXT2());
        let link_lbl = tr("归档项目");
        let link_w = text_width_px(hdc, f_small, link_lbl);
        let lx = cx + lbl_w + st.px(2.0);
        if lx + link_w <= plus_rc.left - st.px(6.0) {
            let mut rlink = RECT { left: lx, top: links_top, right: plus_rc.left - st.px(6.0), bottom: links_top + row_h };
            text_in(hdc, link_lbl, &mut rlink, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_small, C_ACCENT_TEXT());
        }
    }

    // 底部按钮：删除备注（幽灵红字）/ 取消（次级填充）/ 保存（主色填充）
    let tw_del = text_width_px(hdc, f_btn, tr("删除备注"));
    let tw_cancel = text_width_px(hdc, f_btn, tr("取消"));
    let tw_save = text_width_px(hdc, f_btn, tr("保存"));
    let gap = sp(6.0, s).max(st.px(4.0));
    let pad_btn = sp(12.0, s).max(st.px(6.0));
    let bw_save = (tw_save + pad_btn * 2).max(sp(72.0, s)).min(cw / 3);
    let bw_cancel = (tw_cancel + pad_btn * 2).max(sp(60.0, s)).min(cw / 3);
    let bw_del = (tw_del + pad_btn * 2).max(sp(86.0, s)).min(cw / 2);
    let x_save = right - bw_save;
    let x_cancel = x_save - gap - bw_cancel;
    let save_rc = geom::rect(x_save, btn_y, bw_save, btn_h);
    let cancel_rc = geom::rect(x_cancel, btn_y, bw_cancel, btn_h);
    let del_rc = geom::rect(cx, btn_y, bw_del, btn_h);
    let radius = sp(9.0, s).max(st.px(7.0));
    let mut rdel = del_rc;
    text_in(hdc, tr("删除备注"), &mut rdel, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_btn, C_DANGER_TEXT());
    round_box(hdc, &cancel_rc, radius, C_SECONDARY_BG(), None);
    let mut rcancel = cancel_rc;
    text_in(hdc, tr("取消"), &mut rcancel, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_btn, C_TEXT2());
    round_box(hdc, &save_rc, radius, C_ACCENT(), None);
    let mut rsave = save_rc;
    text_in(hdc, tr("保存"), &mut rsave, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, f_btn, C_WHITE);

    }