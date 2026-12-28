use crate::consts::MAX_NOTE_CHARS;
use crate::ini::{decode_ini_bytes, sanitize_note};
use crate::mcp::{JParser, json_escape, JVal};
use crate::noteindex::note_norm_path;

#[derive(Clone, Debug, PartialEq)]
pub struct NoteRecord {
    pub path: String,
    pub note: String,
}

// =========================================================================
// 1. 导出格式化（纯函数）
// =========================================================================

pub fn format_notes_json(records: &[NoteRecord]) -> String {
    if records.is_empty() {
        return "{\n  \"app\": \"FolderRemark\",\n  \"version\": 1,\n  \"notes\": []\n}\n".to_string();
    }
    let mut lines = Vec::with_capacity(records.len() + 4);
    lines.push("{\n  \"app\": \"FolderRemark\",\n  \"version\": 1,\n  \"notes\": [".to_string());
    for (i, r) in records.iter().enumerate() {
        let comma = if i + 1 < records.len() { "," } else { "" };
        lines.push(format!("    {{\"path\": \"{}\", \"note\": \"{}\"}}{}", json_escape(&r.path), json_escape(&r.note), comma));
    }
    lines.push("  ]\n}".to_string());
    lines.join("\n")
}

pub fn csv_escape_field(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

pub fn format_notes_csv(records: &[NoteRecord]) -> String {
    let mut out = String::from("\u{feff}\"path\",\"note\"\r\n");
    for r in records {
        out.push_str(&csv_escape_field(&r.path));
        out.push(',');
        out.push_str(&csv_escape_field(&r.note));
        out.push_str("\r\n");
    }
    out
}

pub fn md_escape_cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\r', '\n'], " ")
}

pub fn format_notes_md(records: &[NoteRecord]) -> String {
    let mut out = String::from("# FolderRemark 文件夹备注备份\n\n");
    out.push_str(&format!("共 {} 条备注（此 Markdown 表格可直接在 FolderRemark 中重新导入）\n\n", records.len()));
    out.push_str("| path | note |\n| --- | --- |\n");
    for r in records {
        out.push_str(&format!("| {} | {} |\n", md_escape_cell(&r.path), md_escape_cell(&r.note)));
    }
    out
}

// =========================================================================
// 2. 解析导入（纯函数；支持 JSON 根数组或 {notes:[...]}、RFC-4180 CSV、Markdown 表格）
// =========================================================================

pub fn parse_notes_json(text: &str) -> Result<Vec<NoteRecord>, String> {
    let t = text.trim_start_matches('\u{feff}').trim();
    let v = JParser::new(t).parse().map_err(|e| format!("JSON 解析失败：{}", e))?;
    let arr = match &v {
        JVal::Arr(a) => a.as_slice(),
        JVal::Obj(_) => match v.get("notes") {
            Some(JVal::Arr(a)) => a.as_slice(),
            _ => return Err("JSON 缺少 notes 数组".to_string()),
        },
        _ => return Err("JSON 顶层应为数组或包含 notes 数组的对象".to_string()),
    };
    let mut out = Vec::new();
    for item in arr {
        let path = item.get("path").or_else(|| item.get("folder")).and_then(|x| x.as_str()).unwrap_or("").trim();
        let note = item.get("note").and_then(|x| x.as_str()).unwrap_or("");
        if path.is_empty() { continue; }
        let clean = sanitize_note(note);
        if clean.is_empty() { continue; }
        if clean.chars().count() > MAX_NOTE_CHARS {
            return Err(format!("路径 {} 的备注超过 {} 字，已中止导入以保证不丢内容", path, MAX_NOTE_CHARS));
        }
        out.push(NoteRecord { path: note_norm_path(path), note: clean });
    }
    Ok(out)
}

pub fn parse_notes_csv(text: &str) -> Result<Vec<NoteRecord>, String> {
    let t = text.trim_start_matches('\u{feff}');
    let chars: Vec<char> = t.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if in_quotes {
            if c == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    field.push('"');
                    i += 2;
                    continue;
                } else {
                    in_quotes = false;
                    i += 1;
                    continue;
                }
            } else {
                field.push(c);
                i += 1;
                continue;
            }
        }
        match c {
            '"' if field.is_empty() => { in_quotes = true; i += 1; }
            ',' => { row.push(std::mem::take(&mut field)); i += 1; }
            '\r' => { i += 1; }
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                i += 1;
            }
            _ => { field.push(c); i += 1; }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    let mut out = Vec::new();
    for r in rows {
        if r.len() < 2 { continue; }
        let p0 = r[0].trim();
        if p0.is_empty() { continue; }
        if (p0.eq_ignore_ascii_case("path") || p0 == "路径" || p0 == "文件夹路径") && r[1].trim().eq_ignore_ascii_case("note") {
            continue;
        }
        let clean = sanitize_note(&r[1]);
        if clean.is_empty() { continue; }
        if clean.chars().count() > MAX_NOTE_CHARS {
            return Err(format!("路径 {} 的备注超过 {} 字，已中止导入", p0, MAX_NOTE_CHARS));
        }
        out.push(NoteRecord { path: note_norm_path(p0), note: clean });
    }
    Ok(out)
}

/// 按 Markdown 表格单元分隔规则切分：仅 \| 视为字面竖线，普通反斜杠原样保留（与 md_escape_cell 严格互逆）
pub fn split_md_cells(line: &str) -> Vec<String> {
    let t = line.trim();
    if !t.starts_with('|') { return Vec::new(); }
    let bytes = t.as_bytes();
    let inner = &t[1..if bytes.len() >= 2 && bytes[bytes.len() - 1] == b'|' { t.len() - 1 } else { t.len() }];
    let chars: Vec<char> = inner.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1] == '|' {
            cur.push('|');
            i += 2;
        } else if chars[i] == '|' {
            out.push(cur.trim().to_string());
            cur.clear();
            i += 1;
        } else {
            cur.push(chars[i]);
            i += 1;
        }
    }
    out.push(cur.trim().to_string());
    out
}

pub fn parse_notes_md(text: &str) -> Result<Vec<NoteRecord>, String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if !t.starts_with('|') { continue; }
        if t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) { continue; }
        let cells = split_md_cells(t);
        if cells.len() < 2 { continue; }
        if cells[0].eq_ignore_ascii_case("path") || cells[0] == "路径" { continue; }
        if cells[0].is_empty() || cells[1].is_empty() { continue; }
        let clean = sanitize_note(&cells[1]);
        if clean.chars().count() > MAX_NOTE_CHARS {
            return Err(format!("路径 {} 的备注超过 {} 字，已中止导入", cells[0], MAX_NOTE_CHARS));
        }
        out.push(NoteRecord { path: note_norm_path(&cells[0]), note: clean });
    }
    Ok(out)
}

pub fn decode_backup_bytes(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
        let u: Vec<u16> = b[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF {
        let u: Vec<u16> = b[2..].as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    if b.len() >= 3 && b[0] == 0xEF && b[1] == 0xBB && b[2] == 0xBF {
        return String::from_utf8_lossy(&b[3..]).into_owned();
    }
    decode_ini_bytes(b)
}

/// 自动识别格式：返回 (记录列表, 格式名)
pub fn parse_backup_any(bytes: &[u8]) -> Result<(Vec<NoteRecord>, &'static str), String> {
    let s = decode_backup_bytes(bytes);
    let t = s.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('{') || t.starts_with('[') {
        return parse_notes_json(&s).map(|r| (r, "JSON"));
    }
    if t.starts_with('#') || t.lines().any(|l| l.trim().starts_with("| path |")) {
        return parse_notes_md(&s).map(|r| (r, "Markdown"));
    }
    parse_notes_csv(&s).map(|r| (r, "CSV"))
}

