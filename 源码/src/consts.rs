//! 全局常量入口：Win32 API 常量、界面尺寸与标识、配置键与 GUID、v1.4 扩展常量。

mod config;
mod ui;
mod v14;
mod win32;

pub use config::*;
pub use ui::*;
pub use v14::*;
pub use win32::*;
