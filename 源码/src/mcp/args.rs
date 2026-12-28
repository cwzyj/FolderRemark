use crate::consts::MAX_NOTE_CHARS;
use crate::ini::sanitize_note;
use crate::mcp::{json_escape, JVal};

/// 去掉 JSON 文本里字符串外的空白/换行，保证每条消息是单行（stdio 传输要求）
pub fn minify_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_str = false;
    let mut esc = false;
    for c in s.chars() {
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
        } else {
            match c {
                '"' => {
                    in_str = true;
                    out.push(c);
                }
                ' ' | '\n' | '\r' | '\t' => {}
                _ => out.push(c),
            }
        }
    }
    out
}

pub fn mcp_text_result(id: &str, text: &str, is_err: bool) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{},"result":{{"content":[{{"type":"text","text":"{}"}}],"isError":{}}}}}"#,
        id,
        json_escape(text),
        if is_err { "true" } else { "false" }
    )
}

pub fn mcp_path_arg(args: &JVal) -> Result<String, String> {
    let raw = args.get("path").and_then(|v| v.as_str()).ok_or_else(|| "缺少参数 path（文件夹完整路径）".to_string())?;
    let p = raw.trim().trim_matches('"').trim_end_matches('\\').to_string();
    if p.is_empty() {
        return Err("参数 path 不能为空".to_string());
    }
    let p = if p.len() == 2 && p.ends_with(':') { format!("{}\\", p) } else { p };
    Ok(p)
}

pub fn mcp_note_arg(args: &JVal) -> Result<String, String> {
    let raw = args.get("note").and_then(|v| v.as_str()).ok_or_else(|| "缺少参数 note（备注内容）".to_string())?;
    let n = sanitize_note(raw);
    if n.is_empty() {
        return Err("备注内容不能为空；如需删除备注请使用 note_delete".to_string());
    }
    if n.chars().count() > MAX_NOTE_CHARS {
        return Err(format!("备注太长：{} 字（上限 {} 字）", n.chars().count(), MAX_NOTE_CHARS));
    }
    Ok(n)
}

