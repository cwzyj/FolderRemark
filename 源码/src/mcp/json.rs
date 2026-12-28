
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// 按当前 exe 位置生成 MCP 客户端配置（JSON，可直接粘贴）
pub fn mcp_config_json(exe: &str) -> String {
    format!(
        "{{\n  \"mcpServers\": {{\n    \"folder-remark\": {{\n      \"command\": \"{}\",\n      \"args\": [\"--mcp\"]\n    }}\n  }}\n}}",
        json_escape(exe)
    )
}


#[derive(Clone, Debug)]
pub enum JVal {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<JVal>),
    Obj(Vec<(String, JVal)>),
}

impl JVal {
    pub fn get(&self, key: &str) -> Option<&JVal> {
        match self {
            JVal::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            JVal::Str(s) => Some(s),
            _ => None,
        }
    }
}

pub struct JParser<'a> {
    pub b: &'a [u8],
    pub i: usize,
}

impl<'a> JParser<'a> {
    pub fn new(s: &'a str) -> Self {
        Self { b: s.as_bytes(), i: 0 }
    }
    pub fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
            self.i += 1;
        }
    }
    pub fn parse(&mut self) -> Result<JVal, String> {
        self.ws();
        let v = self.value()?;
        self.ws();
        if self.i != self.b.len() {
            return Err("trailing data".to_string());
        }
        Ok(v)
    }
    pub fn lit(&mut self, l: &[u8]) -> Result<(), String> {
        if self.b[self.i..].starts_with(l) {
            self.i += l.len();
            Ok(())
        } else {
            Err("bad literal".to_string())
        }
    }
    pub fn hex4(&mut self) -> Result<u16, String> {
        if self.i + 4 > self.b.len() {
            return Err("bad unicode escape".to_string());
        }
        let s = std::str::from_utf8(&self.b[self.i..self.i + 4]).map_err(|_| "bad unicode escape".to_string())?;
        let v = u16::from_str_radix(s, 16).map_err(|_| "bad unicode escape".to_string())?;
        self.i += 4;
        Ok(v)
    }
    pub fn string(&mut self) -> Result<String, String> {
        if self.i >= self.b.len() || self.b[self.i] != b'"' {
            return Err("expected string".to_string());
        }
        self.i += 1;
        let mut out = String::new();
        loop {
            if self.i >= self.b.len() {
                return Err("unterminated string".to_string());
            }
            let c = self.b[self.i];
            if c == b'"' {
                self.i += 1;
                return Ok(out);
            }
            if c == b'\\' {
                self.i += 1;
                if self.i >= self.b.len() {
                    return Err("bad escape".to_string());
                }
                let e = self.b[self.i];
                self.i += 1;
                match e {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let u = self.hex4()?;
                        if (0xD800..0xDC00).contains(&u) {
                            if self.i + 1 < self.b.len() && self.b[self.i] == b'\\' && self.b[self.i + 1] == b'u' {
                                self.i += 2;
                                let lo = self.hex4()?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    let cp = 0x10000 + (((u - 0xD800) as u32) << 10) + (lo - 0xDC00) as u32;
                                    out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                                } else {
                                    out.push('\u{FFFD}');
                                }
                            } else {
                                out.push('\u{FFFD}');
                            }
                        } else {
                            out.push(char::from_u32(u as u32).unwrap_or('\u{FFFD}'));
                        }
                    }
                    _ => return Err("bad escape".to_string()),
                }
            } else if c < 0x80 {
                out.push(c as char);
                self.i += 1;
            } else {
                let rest = std::str::from_utf8(&self.b[self.i..]).map_err(|_| "bad utf8".to_string())?;
                let ch = rest.chars().next().ok_or_else(|| "bad utf8".to_string())?;
                out.push(ch);
                self.i += ch.len_utf8();
            }
        }
    }
    pub fn value(&mut self) -> Result<JVal, String> {
        self.ws();
        if self.i >= self.b.len() {
            return Err("unexpected end".to_string());
        }
        match self.b[self.i] {
            b'n' => {
                self.lit(b"null")?;
                Ok(JVal::Null)
            }
            b't' => {
                self.lit(b"true")?;
                Ok(JVal::Bool(true))
            }
            b'f' => {
                self.lit(b"false")?;
                Ok(JVal::Bool(false))
            }
            b'"' => Ok(JVal::Str(self.string()?)),
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.i < self.b.len() && self.b[self.i] == b']' {
                    self.i += 1;
                    return Ok(JVal::Arr(a));
                }
                loop {
                    a.push(self.value()?);
                    self.ws();
                    if self.i >= self.b.len() {
                        return Err("unterminated array".to_string());
                    }
                    match self.b[self.i] {
                        b',' => self.i += 1,
                        b']' => {
                            self.i += 1;
                            break;
                        }
                        _ => return Err("bad array".to_string()),
                    }
                }
                Ok(JVal::Arr(a))
            }
            b'{' => {
                self.i += 1;
                let mut m = Vec::new();
                self.ws();
                if self.i < self.b.len() && self.b[self.i] == b'}' {
                    self.i += 1;
                    return Ok(JVal::Obj(m));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    self.ws();
                    if self.i >= self.b.len() || self.b[self.i] != b':' {
                        return Err("expected :".to_string());
                    }
                    self.i += 1;
                    let v = self.value()?;
                    m.push((k, v));
                    self.ws();
                    if self.i >= self.b.len() {
                        return Err("unterminated object".to_string());
                    }
                    match self.b[self.i] {
                        b',' => self.i += 1,
                        b'}' => {
                            self.i += 1;
                            break;
                        }
                        _ => return Err("bad object".to_string()),
                    }
                }
                Ok(JVal::Obj(m))
            }
            b'-' | b'0'..=b'9' => {
                let st = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                Ok(JVal::Num(String::from_utf8_lossy(&self.b[st..self.i]).into_owned()))
            }
            _ => Err("unexpected token".to_string()),
        }
    }
}

