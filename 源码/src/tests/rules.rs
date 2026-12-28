//! 内核公式规则表一致性测试：保证枚举判别值、规则表下标、规格参数与 UI 实际条件严格对齐。
use std::collections::HashSet;
use crate::consts::{PAGES, BTN_ROW_PATH, BTN_ROW_AUTOSTART, BTN_ROW_SC_SAVE};
use crate::glass::material::MAT_KINDS;
use crate::stepper::StepperKind;
use crate::theme::text_cache::font_desc_key;
use crate::ui_types::{
    page_from_code, page_index, page_label, page_subtitle, row_has_info, page_rules::PAGE_RULES,
    row_rules::ROW_RULES,
};
use crate::ui_types::Page;

#[test]
fn page_rule_table_bijection_and_nav_formula() {
    assert_eq!(PAGE_RULES.len(), PAGES.len());
    let all_pages = [Page::General, Page::Shortcuts, Page::Startup, Page::Mcp, Page::Overview, Page::Appearance];
    for p in all_pages {
        let r = &PAGE_RULES[p as usize];
        assert!(page_from_code(p as u32) == Some(p));
        assert!(PAGES[r.nav_pos] == p);
        assert!(page_index(p) == r.nav_pos);
        assert_eq!(page_index(p), PAGES.iter().position(|&x| x == p).unwrap_or(999));
        assert!(!page_label(p).is_empty() && !page_subtitle(p).is_empty());
    }
    assert!(page_from_code(99).is_none());
}

#[test]
fn row_rule_table_unique_and_info_rule_matches_live_desc_rows() {
    let mut ids = HashSet::new();
    for r in &ROW_RULES {
        assert!(ids.insert(r.id), "duplicate row rule id {}", r.id);
        assert_eq!(row_has_info(r.id), r.has_info);
    }
    assert!(row_has_info(BTN_ROW_PATH));
    assert!(row_has_info(BTN_ROW_AUTOSTART));
    assert!(!row_has_info(BTN_ROW_SC_SAVE));
    assert!(!row_has_info(u32::MAX));
}

#[test]
fn stepper_specs_table_index_formula_alignment() {
    for kind in StepperKind::ALL {
        let k = kind as usize;
        let s = &crate::stepper::spec::SPECS[k];
        let ids = kind.ids();
        assert_eq!((ids.minus, ids.val, ids.plus, ids.track), (s.ids.minus, s.ids.val, s.ids.plus, s.ids.track));
        assert_eq!(kind.range(), (s.lo, s.hi));
        assert_eq!(kind.step(), s.step);
        assert!(s.lo <= s.hi && s.step > 0);
    }
}

#[test]
fn material_kind_table_discriminant_index_formula() {
    assert_eq!(MAT_KINDS.len(), 17);
    for (i, &k) in MAT_KINDS.iter().enumerate() {
        assert_eq!(k as usize, i, "GlassKind discriminant mismatch at {i}");
    }
}

#[test]
fn font_desc_key_no_bit_overlap_collisions() {
    // 回归测试：旧键 weight<<24 高位溢进 px<<32，导致 (14,400) 与 (15,144) 等组合共用字宽缓存键
    let mut keys = HashSet::new();
    for face in ["Microsoft YaHei UI", "Consolas"] {
        for px in 10..=28 {
            for weight in [400, 500, 600, 700] {
                let k = font_desc_key(px, weight, face);
                assert!(keys.insert(k), "font_desc_key collision for {face} {px} {weight}");
            }
        }
    }
}

#[test]
fn full_bg_direct_fill_overwrites_every_pixel_with_exact_edges() {
    // 整窗背景直写必须完整覆盖旧像素（无需 clear），且四条边界（含顶行/左列/左上角）与内部同值满覆盖，
    // 避免玻璃画布边界半 alpha 透出系统背景形成亮边/毛边。
    let mut buf = [0xDEAD_BEEFu32; 16];
    crate::glass::set_target(buf.as_mut_ptr(), 4, 4);
    assert!(crate::glass::fill_bg_opaque(0xFFF7F7F4));
    for p in buf { assert_eq!(p, 0xFFF7F7F4); }
    buf.fill(0xDEAD_BEEF);
    assert!(crate::glass::fill_bg_glass(0x80F7F7F4));
    for p in buf { assert_eq!(p, 0x807C7C7A); }
    crate::glass::set_target(std::ptr::null_mut(), 0, 0);
}