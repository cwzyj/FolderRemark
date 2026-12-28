use crate::i18n::lang_is_en;

/// 一个可自定义显隐/顺序的功能模块描述。group: 0 主界面, 1 编辑小窗, 2 悬停卡片。
pub struct ModInfo {
    pub key: &'static str,
    pub group: u8,
    pub zh: &'static str,
    pub en: &'static str,
    pub desc_zh: &'static str,
    pub desc_en: &'static str,
}

impl ModInfo {
    pub fn name(&self) -> &'static str { if lang_is_en() { self.en } else { self.zh } }
    pub fn desc(&self) -> &'static str { if lang_is_en() { self.desc_en } else { self.desc_zh } }
}

pub static MOD_CATALOG: &[ModInfo] = &[
    ModInfo { key: "gen_explorer", group: 0, zh: "交互与快捷键 · 悬停显示备注卡片", en: "Interaction & Shortcuts · Hover note card", desc_zh: "鼠标悬停文件夹弹出备注卡片总开关", desc_en: "Master switch for folder hover cards" },
    ModInfo { key: "gen_delay", group: 0, zh: "交互与快捷键 · 悬停识别延迟", en: "Interaction & Shortcuts · Hover delay", desc_zh: "悬停多久弹出卡片的毫秒步进设置", desc_en: "Hover delay millisecond stepper" },
    ModInfo { key: "gen_menu", group: 0, zh: "系统与扩展 · 右键一级菜单「备注」", en: "System & Extensions · Top-level context menu", desc_zh: "文件夹与空白处右键一级菜单入口", desc_en: "Top-level context menu entry switch" },
    ModInfo { key: "gen_path", group: 0, zh: "系统与扩展 · 添加到用户 PATH", en: "System & Extensions · Add to PATH", desc_zh: "命令行批量读写备注开关与用法", desc_en: "Command-line PATH switch and usage" },
    ModInfo { key: "gen_close_save", group: 0, zh: "常规 · 保存后关闭窗口", en: "General · Close after save", desc_zh: "编辑保存后的自动关窗偏好", desc_en: "Auto-close editor after saving" },
    ModInfo { key: "gen_glass", group: 0, zh: "外观与卡片 · 毛玻璃半透明界面", en: "Appearance & Cards · Frosted glass UI", desc_zh: "主界面与编辑小窗使用模糊透明背景", desc_en: "Frosted blurred translucent window background" },
    ModInfo { key: "gen_update", group: 0, zh: "常规 · 检查更新按钮", en: "General · Update button", desc_zh: "常规页底部的检查更新入口", desc_en: "Check updates button at bottom" },
    ModInfo { key: "sc_save", group: 0, zh: "交互与快捷键 · 保存备注", en: "Interaction & Shortcuts · Save note", desc_zh: "保存备注热键录制行", desc_en: "Save note hotkey row" },
    ModInfo { key: "sc_cancel", group: 0, zh: "交互与快捷键 · 取消/关闭", en: "Interaction & Shortcuts · Cancel", desc_zh: "取消或关闭热键录制行", desc_en: "Cancel/close hotkey row" },
    ModInfo { key: "sc_delete", group: 0, zh: "交互与快捷键 · 删除备注", en: "Interaction & Shortcuts · Delete", desc_zh: "删除备注热键录制行", desc_en: "Delete note hotkey row" },
    ModInfo { key: "sc_quick", group: 0, zh: "交互与快捷键 · 快捷搜索热键", en: "Interaction & Shortcuts · Quick search key", desc_zh: "全局快捷搜索浮窗呼出热键", desc_en: "Global quick-search hotkey row" },
    ModInfo { key: "sc_active", group: 0, zh: "交互与快捷键 · 写当前文件夹备注", en: "Interaction & Shortcuts · Active folder note", desc_zh: "全局热键：给资源管理器当前悬停/选中的文件夹写备注", desc_en: "Global hotkey to note hovered/selected Explorer folder" },
    ModInfo { key: "st_autostart", group: 0, zh: "系统与扩展 · 开机自动启动", en: "System & Extensions · Launch at login", desc_zh: "登录后托盘常驻自启开关", desc_en: "Launch in tray at sign-in switch" },
    ModInfo { key: "st_plugins", group: 0, zh: "系统与扩展 · 插件管理区", en: "System & Extensions · Plugins section", desc_zh: "插件导入按钮与插件列表", desc_en: "Plugin import and plugin list" },
    ModInfo { key: "mcp_config", group: 0, zh: "AI 访问 · MCP 配置卡片", en: "AI · MCP config card", desc_zh: "JSON 配置预览与复制按钮", desc_en: "JSON preview and copy buttons" },
    ModInfo { key: "ed_history", group: 1, zh: "编辑 · 历史与最近复用快捷条", en: "Editor · History & recent chips", desc_zh: "点击填入历史版本或最近常用备注，确认后再保存", desc_en: "Fill input with history/recent notes to review before saving" },
    ModInfo { key: "ed_links", group: 1, zh: "编辑 · 双向关联与标签预览", en: "Editor · Links & tag preview", desc_zh: "@路径 关联识别与「+ 关联」插入按钮", desc_en: "@path link detection and insert button" },
    ModInfo { key: "ed_rollback", group: 1, zh: "编辑 · 回滚上次修改按钮", en: "Editor · Revert last button", desc_zh: "一键把该文件夹最近一次修改回滚到改前内容", desc_en: "One-click revert of last note change for this folder" },
    ModInfo { key: "ed_meter", group: 1, zh: "编辑 · 字数进度条", en: "Editor · Character meter bar", desc_zh: "底部 512 字阈值彩色进度条（字数文本始终保留）", desc_en: "Color progress bar under character count" },
    ModInfo { key: "hc_tags", group: 2, zh: "卡片 · 彩色标签胶囊行", en: "Card · Color tag pills", desc_zh: "解析备注中的 #标签 并绘制彩色胶囊", desc_en: "Parse #tags in notes and draw colored pills" },
    ModInfo { key: "hc_stats", group: 2, zh: "卡片 · 实时目录统计行", en: "Card · Live folder stats", desc_zh: "文件数/子目录数/总体积（不计入备注 512 字）", desc_en: "Files, subfolders and size (not counted in 512 chars)" },
    ModInfo { key: "hc_stale", group: 2, zh: "卡片 · 过时提醒横幅", en: "Card · Stale note banner", desc_zh: "写入后目录文件数大幅变化时标黄轻提示（点击可更新基准）", desc_en: "Amber hint when folder contents changed a lot (click to reset baseline)" },
];

pub static G0_DEFAULT: &[&str] = &[
    "gen_close_save", "gen_update",
    "gen_glass",
    "gen_explorer", "gen_delay", "sc_save", "sc_cancel", "sc_delete", "sc_quick", "sc_active",
    "st_autostart", "gen_menu", "gen_path", "st_plugins",
    "mcp_config",
];
pub static G1_DEFAULT: &[&str] = &["ed_history", "ed_links", "ed_rollback", "ed_meter"];
pub static G2_DEFAULT: &[&str] = &["hc_tags", "hc_stats", "hc_stale"];

// ---------- 纯函数（可独立单测） ----------

pub fn parse_csv_keys(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in s.split(',') {
        let t = p.trim();
        if !t.is_empty() && !out.iter().any(|x| x == t) {
            out.push(t.to_string());
        }
    }
    out
}

pub fn format_csv_keys(items: &[String]) -> String {
    items.join(",")
}

/// 按保存的顺序排列默认 key；未在 order 中出现的新模块自动排在默认位置之后（升级新增模块不丢失）
pub fn ordered_keys_from(defaults: &[&str], order_csv: &str) -> Vec<String> {
    let ord = parse_csv_keys(order_csv);
    let mut out: Vec<String> = Vec::new();
    for k in &ord {
        if defaults.contains(&k.as_str()) && !out.iter().any(|x| x == k) {
            out.push(k.clone());
        }
    }
    for &d in defaults {
        if !out.iter().any(|x| x == d) {
            out.push(d.to_string());
        }
    }
    out
}

/// 在组内把 key 移动 delta 个位置（-1 上移，+1 下移），其它组的相对顺序保持不变
pub fn move_key_in_group(group_members_ordered: &[String], key: &str, delta: i32) -> Vec<String> {
    let mut v = group_members_ordered.to_vec();
    if let Some(pos) = v.iter().position(|k| k == key) {
        let np = (pos as i32 + delta).clamp(0, v.len() as i32 - 1) as usize;
        if np != pos {
            let item = v.remove(pos);
            v.insert(np, item);
        }
    }
    v
}

pub fn hidden_list_with(hidden_csv: &str, key: &str, hide: bool) -> Vec<String> {
    let mut v = parse_csv_keys(hidden_csv);
    let has = v.iter().any(|k| k == key);
    if hide && !has {
        v.push(key.to_string());
    } else if !hide && has {
        v.retain(|k| k != key);
    }
    v
}

