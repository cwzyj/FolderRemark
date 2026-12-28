#[cfg(test)]
mod slim_hover_tests {
    use super::{edit_click_lparam, hover_edit_rect_pure, RECT};

    #[test]
    fn edit_rect_overlays_full_body_without_pin_or_extra_chrome() {
        for &(w, sc, body_h) in &[(300i32, 1.0f32, 20i32), (476, 2.0, 40), (238, 1.0, 18)] {
            let pad = (12.0 * sc) as i32;
            let body_top = (10.0 * sc) as i32;
            let er = hover_edit_rect_pure(w, sc, pad, body_top, body_h);
            assert!(er.right > er.left + 40);
            assert!(er.left == pad && er.right == w - pad, "edit spans full text width so original note is fully visible");
            assert!(er.top == body_top, "edit overlays original text top without shifting vertically");
            assert!(er.bottom >= body_top + body_h, "edit keeps full body height");
        }
    }

    #[test]
    fn click_inside_edit_maps_to_caret_position() {
        let er = RECT { left: 12, top: 10, right: 212, bottom: 34 };
        // 点击文字中段：lParam 低位 x=60（屏幕 x=72），高位 y=7（屏幕 y=17）
        assert_eq!(edit_click_lparam(er, 72, 17), Some((7 << 16) | 60));
        assert_eq!(edit_click_lparam(er, 12, 10), Some(0));
        // 点击输入框外：交给末尾光标
        assert_eq!(edit_click_lparam(er, 212, 17), None);
        assert_eq!(edit_click_lparam(er, 72, 9), None);
    }

    #[test]
    fn legacy_hover_action_bar_module_removed() {
        assert!(!crate::modcfg::G2_DEFAULT.contains(&"hc_actions"));
        assert!(!crate::modcfg::MOD_CATALOG.iter().any(|m| m.key == "hc_actions"));
    }
}


