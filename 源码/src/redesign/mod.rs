//! 新版主界面模块入口（Config 模式）：统一侧栏/页头/页脚 + 六页弹性布局。
//! 旧 pages/ 目录已删除；编辑小窗与辅助窗口仍沿用 editor/、draw_ui/ 等独立模块。
pub mod geom;
pub mod kit;
pub mod seg;
pub mod shell;
pub mod pages;
pub mod layout;
pub mod row_fx;
pub mod settings_index;
pub mod search_ui;
pub mod import_ui;

pub use layout::{layout_main, draw_main};
pub use geom::on_wheel;
pub use pages::overview::{ov_metrics, sync_overview_search_box};