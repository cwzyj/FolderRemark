
// =========================================================================
// 2. @路径 双向关联与路径规范化（纯函数 + 环境变量展开）
// =========================================================================

/// 展开 %ENV_NAME% 形式环境变量（纯 Rust std::env，便于无 FFI 测试）
pub fn note_expand_env(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let name = &after[..end];
            if !name.is_empty() && name.len() <= 128 && !name.contains(' ') {
                if let Ok(val) = std::env::var(name) {
                    out.push_str(&val);
                    rest = &after[end + 1..];
                    continue;
                }
            }
            out.push('%');
            rest = &after[..1];
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

pub fn note_norm_path(raw: &str) -> String {
    let expanded = note_expand_env(raw.trim().trim_matches('"').trim());
    let mut s = expanded.trim().replace('/', "\\");
    // 连续反斜杠只在非 UNC 开头折叠
    if !s.starts_with("\\\\") {
        while s.contains("\\\\") {
            s = s.replace("\\\\", "\\");
        }
    }
    while s.ends_with('\\') && !(s.len() == 3 && s.as_bytes().get(1) == Some(&b':')) {
        s.pop();
    }
    if s.len() == 2 && s.ends_with(':') {
        s.push('\\');
    }
    s
}

pub fn note_path_key(p: &str) -> String {
    note_norm_path(p).to_lowercase()
}

pub fn note_paths_match(a: &str, b: &str) -> bool {
    if a == b { return true; }
    note_path_key(a) == note_path_key(b)
}

pub fn looks_like_win_path(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\')
        || (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/')
        || s.starts_with("\\\\")
        || s.starts_with("\\\\?\\")
        || (s.starts_with('%') && s.contains('\\'))
}

/// 解析备注中的 @路径（支持 @"带空格路径" 或直接 @D:\xxx）以及反向引用匹配
pub fn extract_links(note: &str) -> Vec<String> {
    let chars: Vec<(usize, char)> = note.char_indices().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].1 == '@' {
            let prev_ok = if i == 0 {
                true
            } else {
                let p = chars[i - 1].1;
                !p.is_alphanumeric()
            };
            if prev_ok {
                let mut raw = String::new();
                let mut j = i + 1;
                if j < chars.len() && chars[j].1 == '"' {
                    j += 1;
                    while j < chars.len() && chars[j].1 != '"' && raw.chars().count() < 400 {
                        raw.push(chars[j].1);
                        j += 1;
                    }
                    if j < chars.len() && chars[j].1 == '"' {
                        j += 1;
                    }
                } else {
                    while j < chars.len() && raw.chars().count() < 400 {
                        let c = chars[j].1;
                        if c.is_whitespace() || matches!(c, '"' | '<' | '>' | '|' | '（' | '(' | '）' | ')' | '【' | '】' | '[' | ']' | '「' | '」' | '，' | '、' | '：' | '！' | '？' | '；' | '。') {
                            break;
                        }
                        raw.push(c);
                        j += 1;
                    }
                    while raw.ends_with('.') || raw.ends_with(',') || raw.ends_with('，') || raw.ends_with('。') || raw.ends_with(';') || raw.ends_with('；') {
                        raw.pop();
                    }
                }
                if looks_like_win_path(&raw) {
                    let p = note_norm_path(&raw);
                    if !p.is_empty() && !out.iter().any(|x| note_paths_match(x, &p)) {
                        out.push(p);
                        if out.len() >= 16 {
                            break;
                        }
                    }
                }
                i = j.max(i + 1);
                continue;
            }
        }
        i += 1;
    }
    out
}

