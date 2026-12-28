//! 独立浮窗（悬停卡/快捷搜索/钉住卡）几何边界测试。
use crate::uiaudit::popups::scan_popup_bounds;

#[test]
fn popup_bounds_scan_has_no_overflow() {
    let (cases, issues) = scan_popup_bounds();
    assert!(cases >= 300, "cases={cases}");
    assert!(issues.is_empty(), "浮层越界 {} 组，前三条：{:?}", issues.len(), issues.iter().take(3).collect::<Vec<_>>());
}