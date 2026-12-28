use crate::config::{cfg_dword_get, cfg_dword_set};
use crate::i18n::EN_PAIRS;
use std::sync::atomic::{AtomicU32, Ordering};

/// 界面语言：0 = 简体中文（默认），1 = English。持久化在 HKCU\Software\FolderRemark\Language。
pub static LANG_MODE: AtomicU32 = AtomicU32::new(0);

pub fn init_language() {
    let v = cfg_dword_get("Language").unwrap_or(0);
    LANG_MODE.store(if v == 1 { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn lang_is_en() -> bool {
    LANG_MODE.load(Ordering::Relaxed) == 1
}

pub fn set_language(en: bool) {
    LANG_MODE.store(if en { 1 } else { 0 }, Ordering::Relaxed);
    cfg_dword_set("Language", if en { 1 } else { 0 });
}

/// 纯查表函数：lang=0 返回中文原文，lang=1 查英文表（未收录回退中文）。独立纯函数便于无竞态单测。
pub fn tr_for(lang: u32, zh: &str) -> &str {
    if lang != 1 {
        return zh;
    }
    match EN_PAIRS.binary_search_by(|&(k, _)| k.cmp(zh)) {
        Ok(i) => EN_PAIRS[i].1,
        Err(_) => zh,
    }
}

/// 供 &'static str 按钮标签、导航标题、副标题直接使用（返回类型不变，零分配）
pub fn tr(zh: &'static str) -> &'static str {
    tr_for(LANG_MODE.load(Ordering::Relaxed), zh)
}

/// 供动态 String 文案（如 row_meta 描述）使用
pub fn trl(zh: &str) -> String {
    tr_for(LANG_MODE.load(Ordering::Relaxed), zh).to_string()
}

/// 带 `{}` 占位符的模板翻译：按顺序把 args 填入译后模板，英文与中文语序不同也能保持完整句子。
pub fn trf(template: &'static str, args: &[&str]) -> String {
    let mut out = tr(template).to_string();
    for a in args {
        if let Some(pos) = out.find("{}") {
            out.replace_range(pos..pos + 2, a);
        }
    }
    out
}

