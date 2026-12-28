//! 内置核心性能基准（FolderRemark --bench 运行，Release 优化编译下对比旧算法与优化后实现）
//! 纯内存计算 + 只读目录枚举 + 内存 GDI 位图绘制，不写用户备注、不改注册表设置。
use crate::noteindex::NoteItem;

// ================= 原版实现逐字保留（作为同二进制、同优化级别的 A/B 对照） =================

pub fn legacy_extract_tags(note: &str) -> Vec<String> {
    let chars: Vec<(usize, char)> = note.char_indices().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].1 == '#' {
            let prev_ok = if i == 0 {
                true
            } else {
                let p = chars[i - 1].1;
                p.is_whitespace() || (p.is_ascii_punctuation() && p != '/' && p != '\\') || (!p.is_ascii() && p != '，' && p != '。')
            };
            if prev_ok {
                let mut j = i + 1;
                let mut tag = String::new();
                while j < chars.len() {
                    let c = chars[j].1;
                    if c.is_alphanumeric() || c == '_' || c == '-' {
                        if tag.chars().count() < 20 {
                            tag.push(c);
                        }
                        j += 1;
                    } else {
                        break;
                    }
                }
                if !tag.is_empty() && !tag.chars().all(|c| c.is_ascii_digit()) && !out.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    out.push(tag);
                    if out.len() >= 12 { break; }
                }
                i = j.max(i + 1);
                continue;
            }
        }
        i += 1;
    }
    out
}

pub fn legacy_filter_note_items(items: &[NoteItem], query: &str, tag: &str, limit: usize) -> Vec<NoteItem> {
    let q = query.trim().to_lowercase();
    let t = tag.trim().trim_start_matches('#').to_lowercase();
    let mut out = Vec::new();
    for it in items {
        if !t.is_empty() {
            let has = legacy_extract_tags(&it.note).iter().any(|x| x.to_lowercase() == t);
            if !has { continue; }
        }
        if !q.is_empty() {
            let in_note = it.note.to_lowercase().contains(&q);
            let in_path = it.path.to_lowercase().contains(&q);
            if !in_note && !in_path { continue; }
        }
        out.push(it.clone());
        if out.len() >= limit { break; }
    }
    out
}


pub fn make_bench_dataset(n: usize) -> Vec<NoteItem> {
    let mut out = Vec::with_capacity(n);
    let themes = ["季度复盘", "设计规范", "项目归档", "Rust 框架", "会议纪要", "客户合同", "灵感收集", "发布清单"];
    let tags = ["#设计", "#重要", "#Rust", "#待办", "#参考", "#归档", "#2026", "#备忘"];
    for i in 0..n {
        let t = themes[i % themes.len()];
        let tg = tags[(i * 7) % tags.len()];
        let tg2 = tags[(i * 3 + 1) % tags.len()];
        let note = format!("{} 第{}批：Windows 文件夹备注与 UI 重构方案 {}{} #标签-{} 详见 https://example.com/doc#sec 与 C# 工具链配合", t, i % 97, tg, tg2, i % 13);
        let path = format!("D:\\资料库\\{}\\子项目_{:05}\\Archive_{}", t, i, i % 41);
        out.push(NoteItem { path, note });
    }
    out
}
