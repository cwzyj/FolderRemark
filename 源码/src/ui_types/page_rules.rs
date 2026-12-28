//! 页面元数据公式规则表：以 `Page` 判别值为下标直接索引，避免 match 分支与线性查找。
use crate::consts::PAGES;
use crate::i18n::tr;
use super::Page;

pub struct PageRule {
    pub page: Page,
    pub label: &'static str,
    pub subtitle: &'static str,
    pub nav_pos: usize,
}

const fn nav_pos_of(p: Page) -> usize {
    let mut i = 0;
    while i < PAGES.len() {
        if PAGES[i] as usize == p as usize { return i; }
        i += 1;
    }
    0
}

pub const PAGE_RULES: [PageRule; 6] = [
    PageRule { page: Page::General, label: "常规", subtitle: "基础行为、界面语言与更新", nav_pos: nav_pos_of(Page::General) },
    PageRule { page: Page::Shortcuts, label: "交互与快捷键", subtitle: "悬停触发、快捷搜索与全局快捷键", nav_pos: nav_pos_of(Page::Shortcuts) },
    PageRule { page: Page::Startup, label: "系统与扩展", subtitle: "开机启动、资源管理器集成与插件扩展", nav_pos: nav_pos_of(Page::Startup) },
    PageRule { page: Page::Mcp, label: "AI 访问", subtitle: "让 AI 客户端直接读写文件夹备注", nav_pos: nav_pos_of(Page::Mcp) },
    PageRule { page: Page::Overview, label: "备注总览", subtitle: "搜索备注、标签与关联，撤销或备份", nav_pos: nav_pos_of(Page::Overview) },
    PageRule { page: Page::Appearance, label: "外观与卡片", subtitle: "毛玻璃外观、悬停卡片与模块显隐", nav_pos: nav_pos_of(Page::Appearance) },
];

#[inline]
pub fn page_from_code(code: u32) -> Option<Page> {
    PAGE_RULES.get(code as usize).map(|r| r.page)
}

#[inline]
pub fn page_index(p: Page) -> usize { PAGE_RULES[p as usize].nav_pos }

#[inline]
pub fn page_label(p: Page) -> &'static str { tr(PAGE_RULES[p as usize].label) }

#[inline]
pub fn page_subtitle(p: Page) -> &'static str { tr(PAGE_RULES[p as usize].subtitle) }