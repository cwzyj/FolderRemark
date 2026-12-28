use crate::bench;
use crate::consts::{BTN_INFO_BASE, BTN_ROW_AUTOSTART, BTN_ROW_CLOSESAVE, BTN_ROW_EXPLORER, BTN_ROW_HOVERDELAY, BTN_ROW_MENU, BTN_ROW_PATH, BTN_ROW_SC_SAVE, DRAG_H_EDITOR, ED_MIN_H, ED_MIN_W, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, SWITCH_W, WIN_EDITOR_H, WIN_EDITOR_W};
use crate::redesign::geom::ROW_PAD_X;
use crate::state::glass_toggle_center_for;
use crate::win32::RECT;
use crate::hover::pick_active_tab_candidate;
use crate::modcfg::{blend_rgb, card_border_effective, card_cfg_clamped_full, card_highlight_effective, card_layer_alpha, hidden_mask_from_csv, MOD_CATALOG, parse_csv_keys};
use crate::noteindex::{contains_ci, extract_tags, filter_index_arc, filter_note_items, filter_note_items_smart, format_epoch_md_hm, fuzzy_score_parts, note_history_timeline, note_is_shell_empty, NoteItem, notes_duplicate_or_similar, pinyin_initials, UndoEntry};
use crate::ui_types::{info_id_for_row, info_row_id, row_has_info};
use crate::wnd::resize_border_hit;

#[test]
fn glass_toggle_center_uses_row_card_padding() {
    // 行卡片右内边距为 12 逻辑 px：行宽 400 时开关中心 = 410 - 12 - 开关宽/2；
    // 旧的 ±2px 公式会多偏右 10px，导致换肤圆心脱离真实开关。
    let row = RECT { left: 10, top: 20, right: 410, bottom: 62 };
    let (cx, cy) = glass_toggle_center_for(row, 1.0);
    let expect_left = 410.0 - ROW_PAD_X - SWITCH_W;
    assert_eq!(cx, expect_left + SWITCH_W * 0.5);
    assert_eq!(cx, 410.0 - ROW_PAD_X - SWITCH_W * 0.5);
    assert_eq!(cy, 41.0);
    // 1.5 倍缩放：内边距按物理像素四舍五入 18px，开关宽取同口径 px(SWITCH_W)，圆心与开关矩形中心一致
    let row2 = RECT { left: 20, top: 0, right: 620, bottom: 63 };
    let (cx2, _) = glass_toggle_center_for(row2, 1.5);
    let sw2 = (SWITCH_W * 1.5).round();
    assert_eq!(cx2, 620.0 - 18.0 - sw2 + sw2 * 0.5);
}

#[test]
fn resize_border_hit_all_zones() {
    let (w, h, b, c) = (420, 272, 9, 13);
    assert_eq!(resize_border_hit(0, 0, w, h, b, c), HTTOPLEFT);
    assert_eq!(resize_border_hit(8, 8, w, h, b, c), HTTOPLEFT);
    assert_eq!(resize_border_hit(w - 5, 4, w, h, b, c), HTTOPRIGHT);
    assert_eq!(resize_border_hit(3, h - 3, w, h, b, c), HTBOTTOMLEFT);
    assert_eq!(resize_border_hit(w - 1, h - 1, w, h, b, c), HTBOTTOMRIGHT);
    assert_eq!(resize_border_hit(2, h / 2, w, h, b, c), HTLEFT);
    assert_eq!(resize_border_hit(w - 2, h / 2, w, h, b, c), HTRIGHT);
    assert_eq!(resize_border_hit(w / 2, 2, w, h, b, c), HTTOP);
    assert_eq!(resize_border_hit(w / 2, h - 2, w, h, b, c), HTBOTTOM);
    assert_eq!(resize_border_hit(w / 2, h / 2, w, h, b, c), HTCLIENT);
    assert_eq!(resize_border_hit(-1, 10, w, h, b, c), -1);
    assert_eq!(resize_border_hit(10, h, w, h, b, c), -1);
}

#[test]
fn compact_editor_sizes_and_caption_band() {
    // 默认紧凑尺寸小于旧版 460×360，最小尺寸保证辅助行与输入框底条不重叠
    assert!(WIN_EDITOR_W < 460.0 && WIN_EDITOR_H < 360.0);
    assert!(ED_MIN_W >= 360.0 && ED_MIN_H >= 230.0 && ED_MIN_W <= WIN_EDITOR_W && ED_MIN_H <= WIN_EDITOR_H);
    // 编辑窗标题拖动带高度不超过路径复制按钮顶部（y=32），避免点「复制」变成拖窗口
    assert!(DRAG_H_EDITOR <= 32.0);
}

#[test]
fn streaming_tags_and_contains_ci_match_legacy_exactly() {
    let fixed = [
        "方案 #设计 #重要 #设计 #123 # https://example.com/#anchor C#语言 #标签-1",
        "备注#收藏 #001",
        "##双井 ## 井号 #a#b #中文标签 #   #123456 #壹2345",
        "#这是一个非常非常非常非常非常非常非常非常非常非常非常长的标签名字超过二十字限制",
        "foo#bar #ok \\#esc /#path ，#逗号后 。#句号后 @#at (#括号 #) 后",
        "#UPPER #upper #Upper #Rust #rust",
        "",
    ];
    for s in fixed {
        assert_eq!(extract_tags(s), bench::legacy_extract_tags(s), "fixed case failed: {}", s);
    }
    // 3,000 组确定性伪随机组合（LCG，不引第三方 crate）
    let alphabet = ['#', 'a', 'A', '中', '文', '1', '2', '_', '-', ' ', '，', '。', '/', '\\', '(', ')', '!', 'é', 'İ'];
    let mut seed: u64 = 0x9E3779B97F4A7C15;
    for _ in 0..3000 {
        let mut s = String::new();
        let len = (seed % 48) as usize;
        for _ in 0..len {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            s.push(alphabet[(seed >> 32) as usize % alphabet.len()]);
        }
        assert_eq!(extract_tags(&s), bench::legacy_extract_tags(&s), "random case failed: {:?}", s);
        // 大小写无关子串搜索等价性
        let q = s.chars().take(4).collect::<String>().to_lowercase();
        let qc: Vec<char> = q.chars().collect();
        assert_eq!(contains_ci(&s, &q, &qc), s.to_lowercase().contains(&q), "contains_ci failed: s={:?} q={:?}", s, q);
    }
    let items = bench::make_bench_dataset(600);
    for q in ["rust", "RUST", "设计", "项目_0012", "example.com", "sec", "sEc", "2026", "", "不在备注里的词xyz"] {
        assert_eq!(filter_note_items(&items, q, "", 100), bench::legacy_filter_note_items(&items, q, "", 100), "filter mismatch q={}", q);
        assert_eq!(filter_note_items(&items, q, "设计", 100), bench::legacy_filter_note_items(&items, q, "设计", 100));
        assert_eq!(filter_note_items(&items, q, "#标签-1", 100), bench::legacy_filter_note_items(&items, q, "#标签-1", 100));
    }
}

#[test]
fn hidden_mask_from_csv_matches_catalog_lookup() {
    let csv = format!("{}, {}, st_plugins", MOD_CATALOG[0].key, MOD_CATALOG[5].key);
    let mask = hidden_mask_from_csv(&csv);
    for (i, m) in MOD_CATALOG.iter().enumerate() {
        let expected = parse_csv_keys(&csv).iter().any(|k| k == m.key);
        assert_eq!((mask & (1u32 << i)) != 0, expected);
    }
}

#[test]
fn filter_index_arc_matches_pure_filter() {
    let items = std::sync::Arc::new(bench::make_bench_dataset(5000));
    for (q, tg) in [("rust", ""), ("设计", "设计"), ("2026", ""), ("方案", "归档"), ("", "标签-2"), ("XYZ不在", "")] {
        assert_eq!(filter_index_arc(&items, q, tg, 600), filter_note_items(&items, q, tg, 600), "arc filter mismatch {} {}", q, tg);
    }
}
#[test]
fn cone_geometry_and_near_edge_corners() {
    use crate::hover_cone::{near_edge_corners, point_in_triangle};
    // origin 在卡片左侧（卡片在右下弹出）：近侧边缘是卡片左边
    let card = (500, 100, 800, 400);
    let (b, c) = near_edge_corners(card, (120, 200));
    assert_eq!((b, c), ((500, 100), (500, 400)));
    assert!(point_in_triangle((300, 250), (120, 200), b, c));
    // 卡片左上角右侧但在三角形外 -> 不在
    assert!(!point_in_triangle((495, 95), (120, 200), b, c));
    // origin 在卡片右侧 -> 近侧边为右边
    assert_eq!(near_edge_corners(card, (900, 200)), ((800, 100), (800, 400)));
    // origin 在卡片正上方 -> 上边
    assert_eq!(near_edge_corners(card, (600, 50)), ((500, 100), (800, 100)));
    // origin 在卡片正下方 -> 下边
    assert_eq!(near_edge_corners(card, (600, 450)), ((500, 400), (800, 400)));
    // 退化三角形（三点共线）不在内部，防止无限抑制
    assert!(!point_in_triangle((10, 10), (0, 0), (10, 10), (20, 20)));
}

#[test]
fn cone_diagonal_both_near_edges() {
    use crate::hover_cone::{near_edge_corners, point_in_triangle, ConeDecision, ConeState};
    let card = (600, 400, 900, 700);
    // 用户指出的场景：卡片在鼠标右下角，上边和左边同样近 -> 两远端角 (900,400) 与 (600,700)
    let o_lr = (500, 250);
    assert_eq!(near_edge_corners(card, o_lr), ((900, 400), (600, 700)));
    let (b, c) = near_edge_corners(card, o_lr);
    // 旧窄锥在 x=625 处已截断导致 (625,400) 出锥；新锥必须覆盖整条通往面板中心/近角的斜线路径
    assert!(point_in_triangle((625, 400), o_lr, b, c));
    for k in 1..=8 {
        let p = (o_lr.0 + (750 - o_lr.0) * k / 10, o_lr.1 + (550 - o_lr.1) * k / 10);
        assert!(point_in_triangle(p, o_lr, b, c), "lower-right path step {} {:?} not in cone", k, p);
        assert!(point_in_triangle(p, o_lr, b, c));
    }
    // 近角本身也在锥内
    assert!(point_in_triangle((600, 400), o_lr, b, c));
    // 明显偏离方向的沿途其他菜单项位置仍在锥外 -> 立即切换
    assert!(!point_in_triangle((960, 320), o_lr, b, c));
    assert!(!point_in_triangle((520, 760), o_lr, b, c));
    let mut cs = ConeState::new(o_lr, 100);
    assert_eq!(cs.update((625, 400), card, 140), ConeDecision::KeepAndSuppress);

    // 其余三个斜角方向对称覆盖
    let o_ll = (1000, 250);
    assert_eq!(near_edge_corners(card, o_ll), ((600, 400), (900, 700)));
    assert!(point_in_triangle((865, 440), o_ll, near_edge_corners(card, o_ll).0, near_edge_corners(card, o_ll).1));

    let o_ul = (500, 850);
    assert_eq!(near_edge_corners(card, o_ul), ((900, 700), (600, 400)));
    assert!(point_in_triangle((640, 665), o_ul, near_edge_corners(card, o_ul).0, near_edge_corners(card, o_ul).1));

    let o_ur = (1000, 850);
    assert_eq!(near_edge_corners(card, o_ur), ((600, 700), (900, 400)));
    assert!(point_in_triangle((860, 665), o_ur, near_edge_corners(card, o_ur).0, near_edge_corners(card, o_ur).1));
}

#[test]
fn cone_cached_corners_and_aabb_reject() {
    use crate::hover_cone::{near_edge_corners, ConeDecision, ConeState};
    let card = (600, 400, 900, 700);
    let o = (500, 250);
    let mut cs = ConeState::new(o, 100);
    assert_eq!(cs.update((560, 310), card, 120), ConeDecision::KeepAndSuppress);
    assert_eq!(cs.corners(), near_edge_corners(card, o));
    assert_eq!(cs.update((1200, 1200), card, 130), ConeDecision::SwitchNow);
    // 卡片矩形变化后缓存顶点随之重算
    let card2 = (700, 420, 1000, 720);
    let mut cs2 = ConeState::new(o, 0);
    assert_eq!(cs2.update((570, 330), card2, 10), ConeDecision::KeepAndSuppress);
    assert_eq!(cs2.corners(), near_edge_corners(card2, o));
}

#[test]
fn cone_state_machine_suppress_dwell_and_exit() {
    use crate::hover_cone::{ConeDecision, ConeState};
    let card = (500, 100, 800, 400);
    // 起点：鼠标在源条目处 (150, 250)，面板左侧近侧两角 (500,100) / (500,400)
    let mut cone = ConeState::new((150, 250), 1000);
    // 斜向移动，处于三角形内部 -> 保持并抑制切换
    assert_eq!(cone.update((320, 250), card, 1020), ConeDecision::KeepAndSuppress);
    assert_eq!(cone.update((420, 240), card, 1050), ConeDecision::KeepAndSuppress);
    // 保持持续移动（每 <300ms 移动超过 3px）-> 不会触发 300ms 停留切换
    for i in 0..8 {
        let t = 1100 + i * 80;
        let x = 420 - (i as i32 % 2) * 6;
        assert_eq!(cone.update((x, 240), card, t), ConeDecision::KeepAndSuppress);
    }
    // 三角形内部静止 300ms 后切换
    let mut cone2 = ConeState::new((150, 250), 0);
    assert_eq!(cone2.update((320, 250), card, 10), ConeDecision::KeepAndSuppress);
    assert_eq!(cone2.update((321, 250), card, 200), ConeDecision::KeepAndSuppress); // 抖动 <=3px 不重置
    assert_eq!(cone2.update((321, 250), card, 309), ConeDecision::KeepAndSuppress); // 距上次大移动 299ms
    assert_eq!(cone2.update((321, 250), card, 310), ConeDecision::DwellSwitch); // 满 300ms 立即切换
    assert!(!cone2.active);

    // 移出三角形 -> 立即切换（即使刚激活不到 1ms）
    let mut cone3 = ConeState::new((150, 250), 0);
    assert_eq!(cone3.update((500, 420), card, 5), ConeDecision::SwitchNow); // y 超过近侧下角连线
    assert!(!cone3.active);
    assert_eq!(cone3.update((450, 250), card, 6), ConeDecision::Inactive); // 切换后不再重复触发
}

#[test]
fn multi_tab_active_candidate_matches_title_prefix() {
    let base = std::env::temp_dir();
    let a = base.join(format!("fr_cand_a_{}", std::process::id()));
    let b = base.join(format!("fr_cand_b_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&a);
    let _ = std::fs::create_dir_all(&b);
    let cands = vec![
        (a.to_string_lossy().into_owned(), "工具".to_string()),
        (b.to_string_lossy().into_owned(), "FR_Test".to_string()),
    ];
    let title = "FR_Test 和 2 个其他选项卡 - 文件资源管理器";
    let picked = pick_active_tab_candidate(&cands, title);
    assert_eq!(picked.as_deref(), Some(b.to_string_lossy().as_ref()));
    let only = vec![cands[0].clone()];
    assert_eq!(pick_active_tab_candidate(&only, "任意标题").as_deref(), Some(a.to_string_lossy().as_ref()));
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn smart_search_pinyin_and_typo_fuzzy() {
    let items = vec![
        NoteItem { path: "D:\\工作\\设计素材".to_string(), note: "项目设计素材 #设计".to_string() },
        NoteItem { path: "D:\\工作\\测试资料".to_string(), note: "回归测试记录 #测试".to_string() },
    ];
    // 拼音首字母：sj 命中「设计」，且直接首字母命中应排在模糊子序列之前
    let r = filter_note_items_smart(&items, "sj", "", 10);
    assert!(!r.is_empty());
    assert!(r[0].note.contains("设计"));
    // 中文子串
    let r2 = filter_note_items_smart(&items, "测试", "", 10);
    assert_eq!(r2.len(), 1);
    assert!(r2[0].note.contains("测试"));
    // 拼音首字母子序列模糊
    assert!(fuzzy_score_parts("设计素材", "d:\\工作\\设计素材", &pinyin_initials("设计素材"), &pinyin_initials("D:\\工作\\设计素材"), "sjsc").is_some());
    assert!(fuzzy_score_parts("设计素材", "d:\\工作\\设计素材", &pinyin_initials("设计素材"), &pinyin_initials("D:\\工作\\设计素材"), "zzzz").is_none());
}

#[test]
fn history_timeline_and_health_helpers() {
    let dir = "D:\\工作\\演示目录";
    let entries = vec![
        UndoEntry { ts: 200, batch: 2, src: 1, dir: dir.to_string(), old_note: "中间版本".to_string(), new_note: "当前版本 #设计".to_string() },
        UndoEntry { ts: 100, batch: 1, src: 1, dir: dir.to_string(), old_note: "最初版本".to_string(), new_note: "中间版本".to_string() },
    ];
    let tl = note_history_timeline(&entries, dir, "当前版本 #设计", 30);
    assert_eq!(tl.len(), 3);
    assert!(tl[0].is_current);
    assert_eq!(tl[1].note, "中间版本");
    assert_eq!(tl[2].note, "最初版本");
    assert_eq!(format_epoch_md_hm(0), "当前");
    assert!(note_is_shell_empty("#设计 @D:\\工作\\设计素材"));
    assert!(!note_is_shell_empty("这里真的有内容 #设计"));
    assert!(notes_duplicate_or_similar("项目设计素材整理 #设计", "项目设计素材整理 #素材"));
}

#[test]
fn card_glass_clamp_and_blend_helpers() {
    let c = card_cfg_clamped_full(99, 999, 99, 9, 200, 150);
    assert_eq!((c.font_px, c.max_w, c.max_lines, c.theme, c.opacity, c.border), (24, 680, 24, 0, 100, 100));
    let c2 = card_cfg_clamped_full(5, 10, 1, 1, 10, 0);
    assert_eq!((c2.font_px, c2.max_w, c2.max_lines, c2.theme, c2.opacity, c2.border), (11, 260, 3, 1, 80, 0));
    assert_eq!(card_layer_alpha(100), 255);
    assert!(card_layer_alpha(80) >= 204);
    assert_eq!(blend_rgb(0x000000, 0xFFFFFF, 0.5), 0x808080);
    let b0 = card_border_effective(0xFFFFFF, 0xC9D1DD, 0x2563EB, 0);
    let b100 = card_border_effective(0xFFFFFF, 0xC9D1DD, 0x2563EB, 100);
    assert_ne!(b0, b100);
    assert_ne!(card_highlight_effective(0x202020, false), 0x202020);
}

#[test]
fn row_info_hotspot_matches_row_rule_table() {
    assert!(row_has_info(BTN_ROW_EXPLORER));
    assert!(row_has_info(BTN_ROW_HOVERDELAY));
    assert!(row_has_info(BTN_ROW_MENU));
    assert!(row_has_info(BTN_ROW_CLOSESAVE));
    assert!(row_has_info(BTN_ROW_PATH));
    assert!(row_has_info(BTN_ROW_AUTOSTART));
    assert!(!row_has_info(BTN_ROW_SC_SAVE));
    let iid = info_id_for_row(BTN_ROW_MENU);
    assert_eq!(info_row_id(iid), Some(BTN_ROW_MENU));
    assert_eq!(info_row_id(BTN_ROW_MENU), None);
    assert_eq!(info_row_id(BTN_INFO_BASE), None);
}

