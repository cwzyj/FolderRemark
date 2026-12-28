#![allow(clippy::missing_safety_doc)] // FFI/Windows 指针入口，调用前提由调用约定与函数注释约束
// 悬停卡模块入口：源码按职责拆分到 hover/ 子目录，通过 include! 在同一模块内展开（零行为变化）。
// 只改相关片段即可，不必通读整个模块；文件地图见根目录 开发速查.md。
include!("hover/01a_paths.rs");
include!("hover/01b_paths.rs");            // 路径解析（已知目录/快捷访问/导航树/当前列表）
include!("hover/02a_note_cache.rs");  // desktop.ini 变更戳与悬停备注缓存（无分配同步刷新）
include!("hover/02_note_state_edit.rs");  // 卡片状态、内嵌编辑辅助
include!("hover/03_show_card.rs");        // 悬停卡测量、固定公式落位与显示
include!("hover/04a_card_menu_only.rs");
include!("hover/04b_card_paint.rs");
include!("hover/04b_pump.rs");        // 卡片窗口过程与消息泵
include!("hover/05_uia_items.rs");        // 资源管理器根窗口/UIA 悬停项识别、预览请求
include!("hover/06_worker.rs");
include!("hover/06_worker_edit.rs");
include!("hover/06_worker_helpers.rs");           // 悬停跟随、预测锥、编辑切换主循环
include!("hover/07_tests.rs");            // 悬停卡模块单元测试
