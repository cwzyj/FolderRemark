//! Windows 外壳集成入口：文件夹右键菜单注册、用户 PATH/开机自启/资源管理器提示设置、系统文件对话框。

mod context_menu;
mod dialogs;
mod system;

pub use context_menu::*;
pub use dialogs::*;
pub use system::*;
