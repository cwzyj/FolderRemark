//! desktop.ini 读写入口：UTF-16/InfoTip 编解码纯函数（format）与文件写入/属性/通知操作（ops）。
mod format;
mod ops;

pub use format::*;
pub use ops::*;