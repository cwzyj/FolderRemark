#![windows_subsystem = "windows"]
// ArkeNoteHint — Rust 原生版 Arke 文件夹备注伴侣（零第三方 crate，rustc 直接构建）
// 源码已按职责拆分到 parts/：片段通过 include! 在同一模块内展开，共享全部私有函数/状态，行为与单文件完全一致。
// 只读/只改相关片段即可；文件地图与开发命令见根目录 开发速查.md。

include!("parts/01_base.rs");          // 常量、Win32 raw-dylib FFI、基础类型
include!("parts/02_scale_place.rs");   // 按显示器 DPI/工作区的缩放与悬停卡统一定位公式
include!("parts/03_cone_ui_queue.rs"); // 预测锥几何、编辑共享状态、UI 消息队列
include!("parts/04_arke_state.rs");    // Arke 窗口状态快照（JSON 解析/轮询）
include!("parts/05_notes_paths.rs");   // desktop.ini 备注读取、目录/侧栏路径解析与缓存
include!("parts/06_card_paint.rs");    // 悬停卡尺寸测量、字体缓存、GDI 双缓冲绘制
include!("parts/07_cone_paint.rs");    // 预测锥半透明图层绘制
include!("parts/08_card_show.rs");     // 统一落位、显示/隐藏、Toast、编辑框尺寸
include!("parts/09_edit_save_wnd.rs"); // 内嵌编辑、保存队列、窗口过程
include!("parts/10_uia_hover_helpers.rs"); // UIA COM 辅助与悬停项结构
include!("parts/11_hover_worker.rs");  // 悬停/预测锥/编辑主循环
include!("parts/12_main_tests.rs");    // 入口与单元测试
