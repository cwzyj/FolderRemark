use core::ptr::null_mut;
use crate::win32::MultiByteToWideChar;

pub fn decode_ini_bytes(b: &[u8]) -> String {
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
    // 无 BOM 的 UTF-16LE 兜底识别（如首行 "[.ShellClassInfo]" 呈 x\0y\0 特征）
    let m = b.len().min(200) & !1usize;
    if b.len() >= 8 && b[0] != 0 && b[1] == 0 {
        let zeros = b[1..m].iter().step_by(2).filter(|&&c| c == 0).count();
        if zeros >= (m / 4) {
            let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            return String::from_utf16_lossy(&u);
        }
    }
    if let Ok(s) = std::str::from_utf8(b) {
        return s.to_string();
    }
    // ANSI 回退
    unsafe {
        let n = MultiByteToWideChar(0, 0, b.as_ptr() as *const i8, b.len() as i32, null_mut(), 0);
        if n <= 0 {
            return String::new();
        }
        let mut buf: Vec<u16> = vec![0; n as usize];
        MultiByteToWideChar(0, 0, b.as_ptr() as *const i8, b.len() as i32, buf.as_mut_ptr(), n);
        String::from_utf16_lossy(&buf)
    }
}

pub fn encode_ini(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + text.len() * 2);
    out.push(0xFF);
    out.push(0xFE);
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

pub fn ini_path(dir: &str) -> String {
    format!("{}\\desktop.ini", dir.trim_end_matches('\\'))
}

pub fn read_ini(dir: &str) -> Option<String> {
    let p = ini_path(dir);
    std::fs::read(&p).ok().map(|b| decode_ini_bytes(&b))
}

pub fn key_of(line: &str) -> Option<(&str, &str)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with(';') || t.starts_with('[') {
        return None;
    }
    let eq = t.find('=')?;
    Some((t[..eq].trim(), t[eq + 1..].trim()))
}

pub fn section_bounds(lines: &[String]) -> Option<(usize, usize)> {
    let mut start = None;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if let Some(s) = start {
                return Some((s, i));
            }
            if t.eq_ignore_ascii_case("[.ShellClassInfo]") {
                start = Some(i);
            }
        }
    }
    start.map(|s| (s, lines.len()))
}

pub fn parse_note(ini: &str) -> String {
    let lines: Vec<String> = ini.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
    if let Some((s, e)) = section_bounds(&lines) {
        for l in &lines[s + 1..e] {
            if let Some((k, v)) = key_of(l) {
                if k.eq_ignore_ascii_case("InfoTip") {
                    return v.to_string();
                }
            }
        }
    }
    String::new()
}

/// 返回新的 desktop.ini 内容；None 表示文件应删除（没有其他内容了）
pub fn update_infotip(content: &str, note: Option<&str>) -> Option<String> {
    let mut lines: Vec<String> = content.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    match section_bounds(&lines) {
        Some((s, e)) => {
            // 移除节内所有重复 InfoTip 行（兼容系统残留多个键），并把新值插回原来的首个位置
            let mut first_pos: Option<usize> = None;
            let mut end = e;
            let mut i = s + 1;
            while i < end {
                if let Some((k, _)) = key_of(&lines[i]) {
                    if k.eq_ignore_ascii_case("InfoTip") {
                        if first_pos.is_none() { first_pos = Some(i); }
                        lines.remove(i);
                        end -= 1;
                        continue;
                    }
                }
                i += 1;
            }
            match note {
                Some(n) => {
                    let e2 = section_bounds(&lines).map(|(_, e)| e).unwrap_or(lines.len());
                    let entry = format!("InfoTip={}", n);
                    let pos = first_pos.unwrap_or(e2).min(lines.len());
                    lines.insert(pos, entry);
                }
                None => {
                    if let Some((s2, e2)) = section_bounds(&lines) {
                        let has_body = lines[s2 + 1..e2].iter().any(|l| !l.trim().is_empty());
                        if !has_body {
                            lines.drain(s2..e2);
                        }
                    }
                    while lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
                        lines.pop();
                    }
                    if lines.iter().all(|l| l.trim().is_empty()) {
                        return None;
                    }
                }
            }
        }
        None => {
            if let Some(n) = note {
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push("[.ShellClassInfo]".to_string());
                lines.push(format!("InfoTip={}", n));
            } else {
                if lines.iter().all(|l| l.trim().is_empty()) {
                    return None;
                }
            }
        }
    }
    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    Some(out)
}

