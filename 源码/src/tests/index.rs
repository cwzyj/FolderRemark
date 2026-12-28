use crate::modcfg::{card_cfg_clamped, format_csv_keys, hidden_list_with, move_key_in_group, ordered_keys_from};
use crate::noteindex::{decode_undo_log, encode_undo_log, extract_links, extract_tags, filter_note_items, format_bytes_compact, index_stats_summary, is_stale_counts, note_backlinks_for, note_expand_env, note_history_versions, note_norm_path, note_paths_match, undo_indices_newest_first, NoteItem, recent_frequent_notes, SRC_MANUAL, SRC_MCP, tag_color_for, tag_color_idx, TAG_PALETTE, UndoEntry};
use crate::pinboard::{decode_pins_bin, encode_pins_bin};
use crate::theme::{C_ACCENT, C_BG, C_SURFACE, C_TEXT, cref, DARK_MODE, is_dark_mode, lerp_color, THEME_PERMILLE};
use crate::util::fmt_epoch_utc8;

#[test]
fn undo_indices_run_newest_before_oldest() {
    assert_eq!(undo_indices_newest_first(&[0, 2, 1, 2]), vec![2, 1, 0]);
}

#[test]
fn fmt_epoch_utc8_and_lerp_color() {
    assert_eq!(fmt_epoch_utc8(1704067200), "2024-01-01 08:00");
    assert_eq!(fmt_epoch_utc8(0), "1970-01-01 08:00");
    assert_eq!(lerp_color(0x00112233, 0x00AABBCC, 0.0), 0x00112233);
    assert_eq!(lerp_color(0x00112233, 0x00AABBCC, 1.0), 0x00AABBCC);
}

#[test]
fn palette_light_and_dark_values() {
    let prev_dark = is_dark_mode();
    let prev_perm = THEME_PERMILLE.load(std::sync::atomic::Ordering::Relaxed);
    THEME_PERMILLE.store(1000, std::sync::atomic::Ordering::Relaxed);
    DARK_MODE.store(false, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(C_BG(), cref(0xF7F7F4));
    assert_eq!(C_SURFACE(), cref(0xFFFFFF));
    assert_eq!(C_ACCENT(), cref(0x5E6AD2));
    DARK_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(C_BG(), cref(0x17171A));
    assert_eq!(C_SURFACE(), cref(0x202024));
    assert_eq!(C_TEXT(), cref(0xE6E6E2));
    DARK_MODE.store(prev_dark, std::sync::atomic::Ordering::Relaxed);
    THEME_PERMILLE.store(prev_perm, std::sync::atomic::Ordering::Relaxed);
}

#[test]
fn spring_real_dt_substeps_frame_rate_independent() {
    let integrate = |deltas: &[f32]| -> f32 {
        let (mut p, mut v) = (0.0f32, 0.0f32);
        for &dt_ms in deltas {
            let dt = dt_ms / 1000.0;
            let n = ((dt_ms / 5.0).ceil() as usize).max(1);
            let h = dt / n as f32;
            for _ in 0..n {
                v += ((1.0 - p) * 484.0 - v * 24.2) * h;
                p += v * h;
            }
        }
        p
    };
    let uniform = integrate(&[16.0; 25]); // 400ms 均匀 60fps
    let mut irregular: Vec<f32> = Vec::new();
    let pat = [7.0f32, 29.0, 11.0, 24.0, 5.0, 19.0, 33.0];
    while irregular.iter().sum::<f32>() < 400.0 - 33.0 {
        for &x in &pat { irregular.push(x); }
    }
    irregular.push(400.0 - irregular.iter().sum::<f32>());
    let jittered = integrate(&irregular);
    assert!((uniform - 1.0).abs() < 0.03, "uniform settled={}", uniform);
    assert!((uniform - jittered).abs() < 0.01, "frame-rate independent: uniform={} jittered={}", uniform, jittered);
}

#[test]
fn tags_rules_and_limits() {
    let t = extract_tags("方案 #设计 #重要 #设计 #123 # https://example.com/#anchor C#语言 #标签-1");
    assert_eq!(t, vec!["设计".to_string(), "重要".to_string(), "标签-1".to_string()]);
    // 中文紧贴 # 视为标签，纯数字编号不算标签
    assert_eq!(extract_tags("备注#收藏 #001"), vec!["收藏".to_string()]);
    // 最多 12 个、单标签最长 20 字
    let many = (1..=20).map(|i| format!("#tag{}", i)).collect::<Vec<_>>().join(" ");
    assert_eq!(extract_tags(&many).len(), 12);
    let long = format!("#{}", "字".repeat(30));
    assert_eq!(extract_tags(&long)[0].chars().count(), 20);
}

#[test]
fn tag_color_stable_and_in_palette() {
    for name in ["项目", "素材", "work", "Urgent", "会议"] {
        let idx = tag_color_idx(name);
        assert!(idx < 8);
        assert_eq!(idx, tag_color_idx(&name.to_uppercase()));
        let (lbg, lfg) = tag_color_for(name, false);
        let (dbg, dfg) = tag_color_for(name, true);
        assert_ne!(lbg, 0); assert_ne!(dbg, 0);
        assert_ne!(lfg, lbg); assert_ne!(dfg, dbg);
        assert!(TAG_PALETTE.contains(&(lbg, lfg, dbg, dfg)));
    }
}

#[test]
fn links_extract_quotes_and_punctuation() {
    let ls = extract_links("关联 @D:\\Games\\MyFolder，还有 @\"C:\\Program Files\\Test App\\sub\" 以及 user@mail.com 和 @D:\\Dir\\");
    assert!(ls.iter().any(|p| p == "D:\\Games\\MyFolder"), "links: {:?}", ls);
    assert!(ls.iter().any(|p| p.starts_with("C:\\Program Files\\Test App\\sub")), "links: {:?}", ls);
    assert_eq!(ls.len(), 3, "email 与非盘符不应误识别：{:?}", ls);
}

#[test]
fn note_paths_and_env_norm() {
    assert!(note_paths_match("D:/Games/Test/", "d:\\games\\test"));
    assert!(note_norm_path("\"D:\\A\\B\"").starts_with("D:\\A\\B"));
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let ex = note_expand_env("%SystemRoot%\\Fonts");
    assert!(ex.eq_ignore_ascii_case(&format!("{}\\Fonts", sys)), "expand env failed: {}", ex);
}

#[test]
fn stale_threshold_boundaries() {
    assert!(!is_stale_counts(20, 27)); // 差 7 不提醒
    assert!(is_stale_counts(20, 28));  // 差 8 且 >= 3 成变化
    assert!(!is_stale_counts(4, 11));  // 基数很小且差 7
    assert!(is_stale_counts(4, 12));   // 小基数按 max(12) 门槛
    assert!(!is_stale_counts(50, 56)); // 差 6
    assert!(is_stale_counts(50, 68));  // 差 18，18*3=54 >= 50
}

#[test]
fn bytes_compact_format() {
    assert_eq!(format_bytes_compact(512), "512 B");
    assert!(format_bytes_compact(2 * 1024).ends_with("KB"));
    assert!(format_bytes_compact(3 * 1024 * 1024).contains("MB"));
    assert!(format_bytes_compact(2 * 1024 * 1024 * 1024).contains("GB"));
}

#[test]
fn undo_log_binary_roundtrip_and_garbage() {
    let list = vec![
        UndoEntry { ts: 1700000001, batch: 7, src: SRC_MANUAL, dir: "D:\\中文目录".into(), old_note: "旧备注".into(), new_note: "新 #标签 备注".into() },
        UndoEntry { ts: 1700000002, batch: 8, src: SRC_MCP, dir: "E:\\Other".into(), old_note: "".into(), new_note: "被清空前的备注".into() },
    ];
    let bin = encode_undo_log(&list);
    let dec = decode_undo_log(&bin);
    assert_eq!(dec, list);
    assert!(decode_undo_log(b"BADMAGIC__GARBAGE_BYTES").is_empty());
    assert!(decode_undo_log(&[]).is_empty());
}

#[test]
fn history_versions_and_recent_frequent() {
    let entries = vec![
        UndoEntry { ts: 100, batch: 1, src: SRC_MANUAL, dir: "D:\\A".into(), old_note: "v1".into(), new_note: "v2".into() },
        UndoEntry { ts: 200, batch: 2, src: SRC_MANUAL, dir: "D:\\A".into(), old_note: "v2".into(), new_note: "v3".into() },
        UndoEntry { ts: 300, batch: 3, src: SRC_MCP, dir: "D:\\B".into(), old_note: "keep".into(), new_note: "keep2".into() },
        UndoEntry { ts: 400, batch: 4, src: SRC_MCP, dir: "D:\\C".into(), old_note: "v1".into(), new_note: "v4".into() },
    ];
    let hv = note_history_versions(&entries, "D:\\A", 5);
    assert!(hv.iter().any(|s| s == "v1"), "history should contain prior version v1: {:?}", hv);
    let freq = recent_frequent_notes(&entries, 10);
    assert!(freq.iter().any(|(s, c)| s == "keep2" && *c >= 1));
}

#[test]
fn filter_and_backlinks_pure() {
    let items = vec![
        NoteItem { path: "D:\\A".into(), note: "项目进度 #项目 @D:\\B".into() },
        NoteItem { path: "D:\\B".into(), note: "设计稿 #设计".into() },
        NoteItem { path: "D:\\C".into(), note: "项目复盘 #项目".into() },
    ];
    assert_eq!(filter_note_items(&items, "项目", "", 10).len(), 2);
    assert_eq!(filter_note_items(&items, "项目", "设计", 10).len(), 0);
    assert_eq!(filter_note_items(&items, "", "#设计", 10).len(), 1);
    assert_eq!(filter_note_items(&items, "a", "", 1).len(), 1); // limit 生效
    let bl = note_backlinks_for("D:\\B", &items);
    assert_eq!(bl, vec!["D:\\A".to_string()]);
}

#[test]
fn index_stats_summary_pure() {
    let items = vec![
        NoteItem { path: "D:\\1".into(), note: "#A #B".into() },
        NoteItem { path: "D:\\2".into(), note: "#a".into() },
    ];
    let (total, tag_freq, tag_distinct, tops, _max) = index_stats_summary(&items);
    assert_eq!(total, 2);
    assert_eq!(tag_freq, 3);
    assert_eq!(tag_distinct, 2);
    assert_eq!(tops[0].1, 2); // 合并大小写后 #a 出现 2 次排第一
}

#[test]
fn modcfg_order_move_hidden_pure() {
    let defs = ["a", "b", "c"];
    let o = ordered_keys_from(&defs, "c,a,unknown,a");
    assert_eq!(o, vec!["c".to_string(), "a".to_string(), "b".to_string()]); // 未知丢弃、重复去重、缺失补后
    let m = move_key_in_group(&o, "c", 1);
    assert_eq!(m, vec!["a".to_string(), "c".to_string(), "b".to_string()]);
    let edge = move_key_in_group(&o, "c", -99);
    assert_eq!(edge[0], "c");
    let h = hidden_list_with("x,y", "x", true);
    assert_eq!(h.len(), 2); // 幂等
    let h2 = hidden_list_with(&format_csv_keys(&h), "x", false);
    assert_eq!(h2, vec!["y".to_string()]);
}

#[test]
fn card_cfg_clamp_ranges() {
    let c = card_cfg_clamped(5, 9999, 1, 99);
    assert_eq!(c.font_px, 11);
    assert_eq!(c.max_w, 680);
    assert_eq!(c.max_lines, 3);
    assert_eq!(c.theme, 0);
    let c2 = card_cfg_clamped(16, 420, 8, 2);
    assert_eq!((c2.font_px, c2.max_w, c2.max_lines, c2.theme), (16, 420, 8, 2));
}

#[test]
fn pins_bin_roundtrip_and_corrupt() {
    let v = vec![("D:\\中文路径\\A".to_string(), 120, -40, 380, 260), ("E:\\B".to_string(), 50, 60, 300, 200)];
    let bin = encode_pins_bin(&v);
    assert_eq!(decode_pins_bin(&bin), v);
    assert!(decode_pins_bin(b"NOPE0123456789").is_empty());
    assert!(decode_pins_bin(&bin[..3]).is_empty());
}
