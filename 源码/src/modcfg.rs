//! 模块显隐/顺序与卡片外观配置入口：目录清单（catalog）、持久化与卡片参数（state）、免打扰与配色缓存（runtime）。

mod card_cache;
mod catalog;
mod runtime;
mod state;

pub use card_cache::*;
pub use catalog::*;
pub use runtime::*;
pub use state::*;
