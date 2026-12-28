//! i18n 查表/占位符、MCP 参数与 JSON 辅助函数的纯逻辑测试。
use crate::i18n::{tr_for, trf, EN_PAIRS};
use crate::mcp::{mcp_note_arg, mcp_path_arg, mcp_text_result, minify_json, JVal};
use crate::update::{parse_version, parse_version_file, version_newer};

#[test]
fn en_pairs_sorted_unique_and_binary_search() {
    assert!(!EN_PAIRS.is_empty());
    for w in EN_PAIRS.windows(2) {
        assert!(w[0].0 < w[1].0, "EN_PAIRS 未按 key 严格升序：{:?} >= {:?}", w[0].0, w[1].0);
        assert_ne!(w[0].0, w[1].0);
    }
    assert_eq!(tr_for(0, "备注总览"), "备注总览");
    assert_eq!(tr_for(1, "备注总览"), "Notes");
    assert_eq!(tr_for(1, "未收录的临时文案"), "未收录的临时文案");
    for &(k, v) in EN_PAIRS {
        assert_eq!(tr_for(1, k), v);
    }
}

#[test]
fn trf_fills_placeholders_in_order() {
    // 默认语言中文下模板原样返回，占位符按参数顺序填充
    assert_eq!(trf("已保存 {} 条，跳过 {} 条", &["3", "1"]), "已保存 3 条，跳过 1 条");
    assert_eq!(trf("没有占位符", &["x"]), "没有占位符");
}

#[test]
fn minify_json_only_strips_outside_strings() {
    let raw = "{\n  \"a\": \"x y\",\n\t\"b\": \"q \\\" z\",\r\n  \"c\": [1, 2]\n}";
    let got = minify_json(raw);
    assert_eq!(got, r#"{"a":"x y","b":"q \" z","c":[1,2]}"#);
}

#[test]
fn mcp_text_result_escapes_text_and_error_flag() {
    let ok = mcp_text_result("7", "第一行\n\"引用\"", false);
    assert!(ok.contains(r#""id":7"#));
    assert!(ok.contains(r#"第一行\n\"引用\""#));
    assert!(ok.contains(r#""isError":false"#));
    assert!(!ok.contains('\n'));
    let err = mcp_text_result("\"u1\"", "失败", true);
    assert!(err.contains(r#""id":"u1""#));
    assert!(err.contains(r#""isError":true"#));
}

#[test]
fn mcp_path_and_note_args_validate() {
    let obj = |k: &str, v: JVal| JVal::Obj(vec![(k.to_string(), v)]);
    assert_eq!(mcp_path_arg(&obj("path", JVal::Str("  \"D:\\work\\\"  ".into()))).unwrap(), "D:\\work");
    assert_eq!(mcp_path_arg(&obj("path", JVal::Str("C:".into()))).unwrap(), "C:\\");
    assert!(mcp_path_arg(&obj("path", JVal::Str("   ".into()))).is_err());
    assert!(mcp_path_arg(&JVal::Obj(vec![])).is_err());
    assert_eq!(mcp_note_arg(&obj("note", JVal::Str("  待办\n 事项  ".into()))).unwrap(), "待办 事项");
    assert!(mcp_note_arg(&obj("note", JVal::Str(" \n ".into()))).is_err());
    assert!(mcp_note_arg(&obj("note", JVal::Num("1".into()))).is_err());
}

#[test]
fn update_helpers_handle_edge_cases() {
    assert_eq!(parse_version("V3.2.1-beta"), Some((3, 2, 1)));
    assert_eq!(parse_version("v1.2.3.4"), Some((1, 2, 3)));
    assert_eq!(parse_version("1..2"), Some((1, 2, 0))); // 空段被过滤，与旧实现一致
    assert_eq!(parse_version(""), None);
    assert!(!version_newer("bad", "1.0"));
    assert!(!version_newer("1.0", "bad"));
    assert!(!version_newer("1.0.0.1", "1.0")); // 第四段忽略，仅比较前三段
    assert!(version_newer("1.0.1", "1.0"));
    assert_eq!(parse_version_file("\n# c\n\n1.2.3\n4.0"), Some("1.2.3".to_string()));
    assert_eq!(parse_version_file("not-a-version\n"), None);
}