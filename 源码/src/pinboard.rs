//! 钉住备注便签窗口模块入口：状态/位置存储、绘制与命中、窗口创建与刷新。

mod draw;
mod store;
mod window;

pub use draw::*;
pub use store::*;
pub use window::*;
