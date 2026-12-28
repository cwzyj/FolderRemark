//! 卡片外观配置单一内核入口：32bit 原子位域缓存 + 差量注册表写入。
//! 热路径（步进器、钉住卡、悬停预览、外观页）全部读 `card_cfg_cached()`（单次原子 load，纳秒级）；
//! 写入 `card_cfg_save` 只把发生变化的字段写进注册表，避免拖动滑轨一次写 6 个键值造成 IO 风暴。

use std::sync::atomic::{AtomicU64, Ordering};
use crate::config::{cfg_dword_get, cfg_dword_set};
use crate::modcfg::{card_cfg_clamped_full, CardAppearance};

const UNINIT: u64 = u64::MAX;
static CARD_BITS: AtomicU64 = AtomicU64::new(UNINIT);

fn pack(c: &CardAppearance) -> u64 {
    let f = (c.font_px.saturating_sub(11) as u64).min(15);
    let w = (c.max_w.saturating_sub(260) as u64).min(511);
    let l = (c.max_lines.saturating_sub(3) as u64).min(31);
    let t = (c.theme as u64).min(3);
    let o = (c.opacity.saturating_sub(80) as u64).min(31);
    let b = (c.border as u64).min(127);
    f | (w << 4) | (l << 13) | (t << 18) | (o << 20) | (b << 25)
}

fn unpack(bits: u64) -> CardAppearance {
    card_cfg_clamped_full(
        11 + (bits & 15) as u32,
        260 + ((bits >> 4) & 511) as u32,
        3 + ((bits >> 13) & 31) as u32,
        ((bits >> 18) & 3) as u32,
        80 + ((bits >> 20) & 31) as u32,
        ((bits >> 25) & 127) as u32,
    )
}

fn load_from_registry() -> CardAppearance {
    card_cfg_clamped_full(
        cfg_dword_get("CardFontPx").unwrap_or(14),
        cfg_dword_get("CardMaxW").unwrap_or(380),
        cfg_dword_get("CardMaxLines").unwrap_or(10),
        cfg_dword_get("CardTheme").unwrap_or(0),
        cfg_dword_get("CardOpacity").unwrap_or(94),
        cfg_dword_get("CardBorder").unwrap_or(60),
    )
}

pub fn card_cfg_cached() -> CardAppearance {
    let b = CARD_BITS.load(Ordering::Acquire);
    if b != UNINIT { return unpack(b); }
    let c = load_from_registry();
    CARD_BITS.store(pack(&c), Ordering::Release);
    c
}

pub fn card_cfg_save(c: CardAppearance) {
    let v = card_cfg_clamped_full(c.font_px, c.max_w, c.max_lines, c.theme, c.opacity, c.border);
    let old = card_cfg_cached();
    let mut ok = true;
    if old.font_px != v.font_px { ok &= cfg_dword_set("CardFontPx", v.font_px); }
    if old.max_w != v.max_w { ok &= cfg_dword_set("CardMaxW", v.max_w); }
    if old.max_lines != v.max_lines { ok &= cfg_dword_set("CardMaxLines", v.max_lines); }
    if old.theme != v.theme { ok &= cfg_dword_set("CardTheme", v.theme); }
    if old.opacity != v.opacity { ok &= cfg_dword_set("CardOpacity", v.opacity); }
    if old.border != v.border { ok &= cfg_dword_set("CardBorder", v.border); }
    let final_v = if ok { v } else { load_from_registry() };
    CARD_BITS.store(pack(&final_v), Ordering::Release);
}
