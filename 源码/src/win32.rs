//! Win32 FFI 入口：核心 API 声明、结构体与常量、通用对话框/控制台辅助、COM、GDI+、后期补充接口。

mod com;
mod ffi_core;
mod gdiplus;
mod helpers;
mod late;
mod structs;

pub use com::*;
pub use ffi_core::*;
pub use gdiplus::*;
pub use helpers::*;
pub use late::*;
pub use structs::*;
