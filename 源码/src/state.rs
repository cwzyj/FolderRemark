//! 界面状态入口：状态类型定义（types）与按页面生成按钮布局（layout）。

mod layout;
mod scale;
mod types;

pub use layout::{dark_mode_switch_rect_for, dark_mode_toggle_center_for, glass_toggle_center_for};
pub use scale::create_ui_fonts;
pub use types::*;
