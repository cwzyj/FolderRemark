//! 离屏 UI 审计入口：离屏画布与 BMP 渲染（render），多页面布局检查（audit）。

mod audit;
pub mod popups;
mod render;

pub use audit::*;
pub use render::*;
