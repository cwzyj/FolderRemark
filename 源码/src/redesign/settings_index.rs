//! 设置搜索索引：静态表驱动（标题 / 分组 / 中英文别名 / 拼音首字母）+ 目标页面与高亮控件 ID。
//! 纯函数，不触碰窗口与状态，便于单测。

use crate::consts::{
    BTN_AP_CB_VAL, BTN_AP_CF_VAL, BTN_AP_CL_VAL, BTN_AP_CO_VAL, BTN_AP_CTHEME_BASE, BTN_AP_CW_VAL,
    BTN_AP_DBLCTRL, BTN_AP_GHOST, BTN_AP_HOVER_PREVIEW, BTN_AP_LANG_BASE, BTN_AP_TAB_BASE,
    BTN_CHECK_UPDATE, BTN_COPY_AI_PROMPT, BTN_COPY_MCP, BTN_GLASS_OPACITY_VAL, BTN_HOVER_TRACK,
    BTN_OV_HEALTH_FILTER, BTN_OV_IMPORT, BTN_OV_SCAN, BTN_OV_TAB_NOTES,
    BTN_OV_TAB_UNDO, BTN_PLUGIN_DIR, BTN_PLUGIN_FILE, BTN_ROW_AUTOSTART, BTN_ROW_CLOSESAVE,
    BTN_ROW_EXPLORER, BTN_ROW_GLASS, BTN_ROW_MENU, BTN_ROW_PATH, BTN_ROW_SC_ACTIVE,
    BTN_ROW_SC_CANCEL, BTN_ROW_SC_DELETE, BTN_ROW_SC_QUICK, BTN_ROW_SC_SAVE, BTN_SC_RESET,
};
use crate::overview_actions::BTN_OV_EXPORT_MENU;
use crate::noteindex::pinyin_initials;
use crate::ui_types::Page;

pub struct Hit {
    pub page: Page,
    pub ap_tab: Option<u8>,
    pub title: &'static str,
    pub group: &'static str,
    pub keys: &'static str,
    pub target: u32,
}

const HITS: &[Hit] = &[
    // 常规：基础行为 / 界面语言 / 关于与更新
    Hit { page: Page::General, ap_tab: None, title: "保存备注后关闭窗口", group: "常规 · 编辑与窗口", keys: "close after save 保存后关闭 小窗", target: BTN_ROW_CLOSESAVE },
    Hit { page: Page::General, ap_tab: None, title: "界面语言", group: "常规 · 界面", keys: "language chinese english i18n 语言 中文 英文", target: BTN_AP_LANG_BASE },
    Hit { page: Page::General, ap_tab: None, title: "检查更新", group: "常规 · 关于与更新", keys: "update version upgrade 更新 版本 升级", target: BTN_CHECK_UPDATE },
    // 外观与卡片：界面外观 / 悬停卡片 / 模块
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "毛玻璃半透明界面", group: "外观与卡片 · 界面外观", keys: "glass acrylic transparent blur 毛玻璃 透明 半透明 亚克力", target: BTN_ROW_GLASS },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "背景不透明度", group: "外观与卡片 · 界面外观", keys: "glass opacity 不透明度 透明度 背景", target: BTN_GLASS_OPACITY_VAL },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "卡片字号", group: "外观与卡片 · 悬停卡片", keys: "card font size 字号 字体 大小 正文字号", target: BTN_AP_CF_VAL },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "卡片最大宽度", group: "外观与卡片 · 悬停卡片", keys: "card max width 宽度 宽度上限 卡片", target: BTN_AP_CW_VAL },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "卡片最大行数", group: "外观与卡片 · 悬停卡片", keys: "card max lines 行数 最多行数 卡片", target: BTN_AP_CL_VAL },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "卡片主题色", group: "外观与卡片 · 悬停卡片", keys: "card theme color 主题 配色主题 配色 颜色", target: BTN_AP_CTHEME_BASE },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "卡片不透明度", group: "外观与卡片 · 悬停卡片", keys: "card opacity 不透明度 卡片", target: BTN_AP_CO_VAL },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "卡片边框", group: "外观与卡片 · 悬停卡片", keys: "card border 边框强度 边框 卡片 描边", target: BTN_AP_CB_VAL },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "无备注轻提示", group: "外观与卡片 · 悬停卡片", keys: "ghost hint placeholder empty 空备注 轻提示 提示", target: BTN_AP_GHOST },
    Hit { page: Page::Appearance, ap_tab: Some(0), title: "预览悬停卡片", group: "外观与卡片 · 悬停卡片", keys: "preview card hover 预览 悬停卡片 示例", target: BTN_AP_HOVER_PREVIEW },
    Hit { page: Page::Appearance, ap_tab: Some(1), title: "主界面模块显示与排序", group: "外观与卡片 · 模块", keys: "modules layout main ui sidebar 模块 显示 隐藏 排序 主界面", target: BTN_AP_TAB_BASE + 1 },
    Hit { page: Page::Appearance, ap_tab: Some(2), title: "卡片与小窗模块显示与排序", group: "外观与卡片 · 模块", keys: "modules card editor popup 模块 卡片 小窗 显示 隐藏 排序", target: BTN_AP_TAB_BASE + 2 },
    // 交互与快捷键：悬停与快捷搜索 / 全局快捷键
    Hit { page: Page::Shortcuts, ap_tab: None, title: "资源管理器悬停显示备注", group: "交互与快捷键 · 悬停与快捷搜索", keys: "explorer hover note card xuanting card 悬停卡片 悬停显示", target: BTN_ROW_EXPLORER },
    Hit { page: Page::Shortcuts, ap_tab: None, title: "悬停识别延迟", group: "交互与快捷键 · 悬停与快捷搜索", keys: "hover delay latency 延迟 识别 yanshi yanshi shibie", target: BTN_HOVER_TRACK },
    Hit { page: Page::Shortcuts, ap_tab: None, title: "双击 Ctrl 呼出快捷搜索", group: "交互与快捷键 · 悬停与快捷搜索", keys: "double ctrl quick search shortcut 双击 快捷搜索", target: BTN_AP_DBLCTRL },
    Hit { page: Page::Shortcuts, ap_tab: None, title: "保存备注快捷键", group: "交互与快捷键 · 全局快捷键", keys: "shortcut hotkey save 保存 快捷键", target: BTN_ROW_SC_SAVE },
    Hit { page: Page::Shortcuts, ap_tab: None, title: "取消编辑快捷键", group: "交互与快捷键 · 全局快捷键", keys: "shortcut hotkey cancel 取消 快捷键", target: BTN_ROW_SC_CANCEL },
    Hit { page: Page::Shortcuts, ap_tab: None, title: "删除备注快捷键", group: "交互与快捷键 · 全局快捷键", keys: "shortcut hotkey delete 删除 快捷键", target: BTN_ROW_SC_DELETE },
    Hit { page: Page::Shortcuts, ap_tab: None, title: "快捷搜索快捷键", group: "交互与快捷键 · 全局快捷键", keys: "shortcut hotkey quick search 快捷搜索 快捷键", target: BTN_ROW_SC_QUICK },
    Hit { page: Page::Shortcuts, ap_tab: None, title: "活动文件夹快捷键", group: "交互与快捷键 · 全局快捷键", keys: "shortcut hotkey active folder 活动文件夹 快捷键", target: BTN_ROW_SC_ACTIVE },
    Hit { page: Page::Shortcuts, ap_tab: None, title: "恢复默认快捷键", group: "交互与快捷键 · 全局快捷键", keys: "reset default shortcut 恢复默认 重置 快捷键", target: BTN_SC_RESET },
    // 系统与扩展：资源管理器集成 / 启动 / 插件
    Hit { page: Page::Startup, ap_tab: None, title: "右键一级菜单显示「备注」", group: "系统与扩展 · 资源管理器集成", keys: "context menu explorer shell 右键 一级菜单 资源管理器菜单", target: BTN_ROW_MENU },
    Hit { page: Page::Startup, ap_tab: None, title: "添加到用户 PATH 环境变量", group: "系统与扩展 · 资源管理器集成", keys: "path env environment cli terminal 环境变量 命令行", target: BTN_ROW_PATH },
    Hit { page: Page::Startup, ap_tab: None, title: "开机自启动", group: "系统与扩展 · 启动", keys: "autostart startup boot 开机 自启动 自启", target: BTN_ROW_AUTOSTART },
    Hit { page: Page::Startup, ap_tab: None, title: "导入插件", group: "系统与扩展 · 插件", keys: "plugin import add 插件 导入 扩展", target: BTN_PLUGIN_FILE },
    Hit { page: Page::Startup, ap_tab: None, title: "插件管理 / 启用 / 移除", group: "系统与扩展 · 插件", keys: "plugins manage enable remove 插件 管理 启用 移除 扩展", target: BTN_PLUGIN_FILE },
    Hit { page: Page::Startup, ap_tab: None, title: "插件目录", group: "系统与扩展 · 插件", keys: "plugin folder dir path 插件目录 文件夹", target: BTN_PLUGIN_DIR },
    // AI 访问
    Hit { page: Page::Mcp, ap_tab: None, title: "MCP 配置（复制 JSON）", group: "AI 访问", keys: "mcp json config ai claude cursor 配置 模型上下文", target: BTN_COPY_MCP },
    Hit { page: Page::Mcp, ap_tab: None, title: "复制 AI 提示词", group: "AI 访问", keys: "ai prompt copy 提示词 复制 助手", target: BTN_COPY_AI_PROMPT },
    // 备注总览
    Hit { page: Page::Overview, ap_tab: None, title: "备注总览", group: "备注总览", keys: "overview notes list search 总览 备注列表 搜索", target: BTN_OV_TAB_NOTES },
    Hit { page: Page::Overview, ap_tab: None, title: "撤销中心", group: "备注总览", keys: "undo rollback history 撤销 回滚 历史", target: BTN_OV_TAB_UNDO },
    Hit { page: Page::Overview, ap_tab: None, title: "备注体检", group: "备注总览", keys: "health stale dead link duplicate 体检 过时 失效链接 重复", target: BTN_OV_HEALTH_FILTER },
    Hit { page: Page::Overview, ap_tab: None, title: "刷新扫描", group: "备注总览", keys: "scan refresh index 扫描 刷新 索引", target: BTN_OV_SCAN },
    Hit { page: Page::Overview, ap_tab: None, title: "导入备份", group: "备注总览", keys: "import backup restore 导入 备份 恢复", target: BTN_OV_IMPORT },
    Hit { page: Page::Overview, ap_tab: None, title: "导出备份", group: "备注总览", keys: "export backup json csv markdown 导出 备份", target: BTN_OV_EXPORT_MENU },
];

fn haystack(h: &Hit) -> String {
    let base = format!("{} {} {}", h.title, h.group, h.keys).to_lowercase();
    let py = pinyin_initials(&base);
    format!("{} {}", base, py)
}

/// 按空白分词匹配（中文/英文/拼音首字母/别名），标题直接命中的排在前面，最多 7 条。
pub fn search(q: &str) -> Vec<&'static Hit> {
    let query = q.trim().to_lowercase();
    if query.is_empty() { return Vec::new(); }
    let tokens: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<(u8, usize, &'static Hit)> = Vec::new();
    for (i, h) in HITS.iter().enumerate() {
        let hs = haystack(h);
        if !tokens.iter().all(|t| hs.contains(t)) { continue; }
        let title_lc = h.title.to_lowercase();
        let score = if title_lc.starts_with(&query) { 0 } else if title_lc.contains(&query) { 1 } else { 2 };
        found.push((score, i, h));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    found.into_iter().take(7).map(|(_, _, h)| h).collect()
}