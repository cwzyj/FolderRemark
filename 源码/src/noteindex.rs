//! 备注索引与纯函数工具入口。
//! 子模块：tags 标签解析、paths 关联路径、stats 目录统计、stale 过时快照、
//! undo 撤销与历史、noteops 备注/历史操作、scan 全局索引扫描、pinyin 拼音与模糊匹配、search 搜索与统计。

mod noteops;
mod paths;
mod pinyin;
mod scan;
mod search;
mod stale;
mod stats;
mod tags;
mod undo;

pub use noteops::*;
pub use paths::*;
pub use pinyin::*;
pub use scan::*;
pub use search::*;
pub use stale::*;
pub use stats::*;
pub use tags::*;
pub use undo::*;
