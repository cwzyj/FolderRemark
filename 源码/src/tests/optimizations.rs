use crate::backup::{classify, ImportAction};
use crate::ease::{out_cubic, out_quint};
use crate::overview_health::is_slow_path;
use crate::redesign::row_fx::RowFx;
use crate::redesign::settings_index::search;

#[test]
fn ease_endpoints_and_monotonic() {
    assert!(out_cubic(0.0).abs() < 1e-6);
    assert!((out_cubic(1.0) - 1.0).abs() < 1e-6);
    assert!(out_quint(0.0).abs() < 1e-6);
    assert!((out_quint(1.0) - 1.0).abs() < 1e-6);
    let mut prev = 0.0;
    for i in 0..=20 {
        let t = i as f32 / 20.0;
        let v = out_cubic(t);
        assert!(v >= prev - 1e-5);
        prev = v;
    }
    assert!(out_cubic(-1.0).abs() < 1e-6);
    assert!((out_quint(2.0) - 1.0).abs() < 1e-6);
}

#[test]
fn row_fx_first_observe_is_immediate_and_reset_clears() {
    let mut fx = RowFx::new();
    let (sel, hov) = fx.observe(7, true, false, 1_000);
    assert!((sel - 1.0).abs() < 1e-4);
    assert!(hov.abs() < 1e-4);
    let (sel2, hov2) = fx.observe(7, false, true, 2_000);
    assert!((0.0..=1.0).contains(&sel2));
    assert!((0.0..=1.0).contains(&hov2));
    fx.reset();
    assert!(!fx.active(2_000));
}

#[test]
fn settings_search_matches_chinese_english_pinyin_and_alias() {
    assert!(search("毛玻璃").iter().any(|h| h.title.contains("毛玻璃")));
    assert!(search("glass").iter().any(|h| h.title.contains("毛玻璃")));
    assert!(search("mbl").iter().any(|h| h.title.contains("毛玻璃")));
    assert!(search("kjss").iter().any(|h| h.title.contains("快捷搜索")));
    assert!(search("导入 备份").iter().any(|h| h.title == "导入备份"));
    assert!(search("  ").is_empty());
    assert!(search("zzzzzz-not-exist").is_empty());
    assert!(search("a").len() <= 7);
}

#[test]
fn import_plan_classify_covers_all_actions() {
    assert_eq!(classify(false, "", "x"), ImportAction::Missing);
    assert_eq!(classify(true, "", "x"), ImportAction::Create);
    assert_eq!(classify(true, "  ", "x"), ImportAction::Create);
    assert_eq!(classify(true, "x", "x"), ImportAction::Unchanged);
    assert_eq!(classify(true, "old", "new"), ImportAction::Overwrite);
}

#[test]
fn health_slow_path_detects_unc_only() {
    assert!(is_slow_path(r"\\server\share"));
    assert!(is_slow_path("//server/share"));
    assert!(!is_slow_path(r"C:\Windows"));
}