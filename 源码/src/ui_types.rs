use crate::consts::BTN_INFO_BASE;

pub(crate) mod page_rules;
pub(crate) mod row_rules;

pub use page_rules::{page_from_code, page_index, page_label, page_subtitle};
pub use row_rules::{row_desc, row_has_info, row_title};

/// 按钮视觉/行为分类；判别值保持稳定（uiaudit 输出依赖），新增种类只能追加到末尾。
/// `Slider` = 步进器下方量程滑轨的透明命中热区，不单独绘制（由 `draw_stepper_seg` 一并画）。
#[derive(Clone, Copy, PartialEq)]
pub enum BtnKind { Primary, Secondary, Danger, Row, Nav, Chrome, Link, Custom, Info, Slider }

#[derive(Clone)]
pub struct Btn {
    pub x: i32, pub y: i32, pub w: i32, pub h: i32,
    pub id: u32, pub label: &'static str, pub kind: BtnKind, pub visible: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Config, Editor }

/// 枚举判别值保持稳定编码（用于导航按钮 ID 偏移），侧栏顺序以 PAGES 数组为准（由 `page_index` 公式映射）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page { General = 0, Shortcuts = 1, Startup = 2, Mcp = 3, Overview = 4, Appearance = 5 }


pub fn info_id_for_row(row_id: u32) -> u32 { BTN_INFO_BASE + row_id }

pub fn info_row_id(info_btn_id: u32) -> Option<u32> {
    if info_btn_id > BTN_INFO_BASE && info_btn_id < BTN_INFO_BASE + 300 {
        Some(info_btn_id - BTN_INFO_BASE)
    } else { None }
}
