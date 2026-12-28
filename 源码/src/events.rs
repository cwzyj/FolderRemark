//! 事件层入口：16ms 动画/倒计时驱动（timer）与按钮分发（button），按钮按职责再拆为编辑器、总览、外观三组处理器。

mod appearance;
mod button;
mod editor;
mod overview;
mod timer;

pub use button::on_button;
pub use timer::on_timer_tick;
