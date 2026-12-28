//! 主题、颜色与绘图基础层入口。
//! 按职责拆为配色状态（colors）、文字排版（text）、GDI/GDI+ 对象缓存（gdi）与形状/控件绘制（shapes）。

mod colors;
mod font_cache;
mod graphics;
mod gdi;
mod shapes;
mod text;
pub(crate) mod scratch_canvas;
mod text_patch;
pub(crate) mod text_cache;

pub use colors::*;
pub use font_cache::{cached_font, destroy_font, make_font, measure_text_height};
pub use gdi::*;
pub use graphics::*;
pub use shapes::*;
pub use text::*;
