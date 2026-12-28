use std::time::Instant;
use crate::theme::is_dark_mode;

use std::sync::atomic::AtomicUsize;
use std::sync::OnceLock;

/// 主窗口句柄地址（跨线程 PostMessage 用 usize 规避裸指针非 Send 限制；窗口销毁后 PostMessage 安全失败）
pub static MAIN_HWND: AtomicUsize = AtomicUsize::new(0);

pub const SRC_MANUAL: u8 = 0;
pub const SRC_MCP: u8 = 1;
pub const SRC_IMPORT: u8 = 2;
pub const SRC_BATCH: u8 = 3;

pub fn mono_ms() -> u64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub fn epoch_secs_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

// =========================================================================
// 1. #标签 解析与配色（纯函数）
// =========================================================================

/// 提取备注中的 #标签：# 位于开头、空白、标点或非 ASCII 字符（如中文）之后，避免误抓 URL 片段 foo#bar。
/// 标签字符为字母数字/汉字/_/-，最长 20 字、最多 12 个，忽略大小写去重。
pub fn extract_tags(note: &str) -> Vec<String> {
    let mut it = note.char_indices();
    let mut prev: Option<char> = None;
    let mut pending: Option<char> = None;
    let mut out: Vec<String> = Vec::with_capacity(4);
    loop {
        let c = match pending.take() {
            Some(ch) => ch,
            None => match it.next() { Some((_, ch)) => ch, None => break },
        };
        if c == '#' {
            let prev_ok = match prev {
                None => true,
                Some(p) => p.is_whitespace() || (p.is_ascii_punctuation() && p != '/' && p != '\\') || (!p.is_ascii() && p != '，' && p != '。'),
            };
            let mut last_consumed = c;
            if prev_ok {
                let mut tag = String::new();
                let mut tlen = 0usize;
                let mut all_digits = true;
                loop {
                    match it.next() {
                        Some((_, nc)) if nc.is_alphanumeric() || nc == '_' || nc == '-' => {
                            last_consumed = nc;
                            if tlen < 20 {
                                tag.push(nc);
                                if !nc.is_ascii_digit() { all_digits = false; }
                                tlen += 1;
                            }
                        }
                        Some((_, nc)) => { pending = Some(nc); break; }
                        None => break,
                    }
                }
                if !tag.is_empty() && !all_digits && !out.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    out.push(tag);
                    if out.len() >= 12 { break; }
                }
            }
            prev = Some(last_consumed);
            continue;
        }
        prev = Some(c);
    }
    out
}

pub fn tag_color_idx(tag: &str) -> usize {
    // FNV-1a 32 位稳定哈希，跨重启同一标签颜色一致
    let mut h: u32 = 0x811C9DC5;
    for b in tag.to_lowercase().as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    (h % 8) as usize
}

/// 8 组浅/深双模式色板：(浅底, 浅字, 深底, 深字)，全不透明 0xRRGGBB
pub static TAG_PALETTE: [(u32, u32, u32, u32); 8] = [
    (0xE8F1FE, 0x1B5FC1, 0x1D3452, 0x8CC0FF), // 蓝
    (0xE5F6ED, 0x177A47, 0x173B2C, 0x6EE7A8), // 绿
    (0xFFF3DC, 0xA85800, 0x3E2D15, 0xFFC069), // 橙
    (0xF2ECFF, 0x6A35C8, 0x30224E, 0xC7A8FF), // 紫
    (0xFDEAF1, 0xB5255E, 0x432033, 0xFF94BD), // 粉
    (0xE3F6F8, 0x0D6E79, 0x15393F, 0x6FE0EC), // 青
    (0xFCEBEC, 0xBE3036, 0x422226, 0xFF9B9E), // 红
    (0xECEEFF, 0x3D47B8, 0x262C52, 0xAEB8FF), // 靛
];

pub fn tag_color_for(tag: &str, dark: bool) -> (u32, u32) {
    let (lbg, lfg, dbg, dfg) = TAG_PALETTE[tag_color_idx(tag)];
    if dark { (dbg, dfg) } else { (lbg, lfg) }
}

pub fn tag_color(tag: &str) -> (u32, u32) {
    tag_color_for(tag, is_dark_mode())
}

