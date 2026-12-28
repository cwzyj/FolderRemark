//! 快捷备注搜索浮窗（双击 Ctrl / Alt+Space）：入口缓存、状态与绘制、键盘导航、窗口生命周期。

mod anim;
mod entries;
mod nav;
mod state;
mod window;

pub use anim::*;
pub use entries::*;
pub use nav::*;
pub use state::*;
pub use window::*;
