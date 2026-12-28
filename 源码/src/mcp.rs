//! MCP（stdio）服务模块：JSON 解析、工具 schema、工具执行与主循环。

mod args;
mod json;
mod schema;
mod server;
mod tools;

pub use args::*;
pub use json::*;
pub use schema::*;
pub use server::*;
pub use tools::*;
