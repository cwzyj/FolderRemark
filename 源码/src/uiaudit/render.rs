//! 开发者离屏 UI 审计：`FolderRemark.exe --ui-audit <输出目录>`（锁屏/后台均可运行，不显示窗口、不写注册表）。
//! 直接复用真实 `State`、真实 `layout()` 与 `draw_ui()` 绘制到 `GlassCache` 预乘 ARGB 离屏画布，
//! 再按 DWM 公式 `src + backdrop*(1-a)` 合成导出 24bpp BMP，并对多页/多宽度/多缩放做按钮碰撞、越界与文本溢出扫描。
use core::ptr::null_mut;
use crate::draw_ui::draw_ui;
use crate::glass::{GlassCache, set_glass_draw, set_target};
use crate::state::State;
use crate::theme::{C_INPUT_BG, is_glass_mode, round_box, with_gp};
use crate::ui_types::Page;
use crate::win32::{GetClientRect, HWND, RECT, SendMessageW};
use std::path::Path;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AuditPt { x: i32, y: i32 }

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn ClientToScreen(hwnd: HWND, lp: *mut AuditPt) -> i32;
    fn ScreenToClient(hwnd: HWND, lp: *mut AuditPt) -> i32;
}

pub fn rebuild_fonts_for_scale(st: &mut State, scale: f32) {
    st.apply_ui_scale(scale);
}

/// 合成参考壁纸（模拟真实彩色桌面的亮暗区域，检验毛玻璃下的可读性）
#[inline]
pub fn wallpaper_rgb(x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32) {
    let fx = if w > 1 { x as f32 / (w - 1) as f32 } else { 0.0 };
    let fy = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
    let t = (fx * 0.65 + fy * 0.35).clamp(0.0, 1.0);
    let r = 70.0 + (205.0 - 70.0) * t;
    let g = 108.0 + (165.0 - 108.0) * t;
    let b = 168.0 + (128.0 - 168.0) * t;
    (r as i32, g as i32, b as i32)
}

pub fn write_bmp24(path: &Path, w: i32, h: i32, rgb_topdown: &[u8]) {
    let row_bytes = ((w as usize) * 3 + 3) & !3;
    let img_size = row_bytes * (h as usize);
    let mut out = Vec::with_capacity(54 + img_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + img_size) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes()); // 正高度 = 自下而上
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(img_size as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    let mut row = vec![0u8; row_bytes];
    for y in (0..h as usize).rev() {
        row.iter_mut().for_each(|b| *b = 0);
        let src_off = y * (w as usize) * 3;
        for x in 0..(w as usize) {
            // rgb_topdown 存的是 R,G,B；BMP 存 B,G,R
            row[x * 3] = rgb_topdown[src_off + x * 3 + 2];
            row[x * 3 + 1] = rgb_topdown[src_off + x * 3 + 1];
            row[x * 3 + 2] = rgb_topdown[src_off + x * 3];
        }
        out.extend_from_slice(&row);
    }
    let _ = std::fs::write(path, &out);
}

pub fn render_to_bmp(st: &mut State, path: &Path) {
    let (w, h) = (st.cw.max(1), st.ch.max(1));
    let mut gc = GlassCache::new();
    if !gc.ensure(w, h) { return; }
    gc.clear_rect(0, 0, w, h);
    let glass_on = is_glass_mode();
    // 两种模式统一使用 PArgb 画布与同一绘制管线，仅材质角色由 set_glass_draw 决定
    set_target(gc.bits(), w, h);
    with_gp(gc.hdc(), || {
        set_glass_draw(glass_on);
        draw_ui(st, gc.hdc());
        set_glass_draw(false);
    });
    set_target(null_mut(), 0, 0);
    let src = unsafe { std::slice::from_raw_parts(gc.bits(), (w * h) as usize) };
    let mut rgb = vec![0u8; (w * h * 3) as usize];
    for y in 0..h {
        let (br, bg, bb) = wallpaper_rgb(0, y, w, h);
        for x in 0..w {
            let (wr, wg, wb) = wallpaper_rgb(x, y, w, h);
            let _ = (br, bg, bb);
            let p = src[(y * w + x) as usize];
            let a: i32 = if glass_on { ((p >> 24) & 0xFF) as i32 } else { 255 };
            let pr = ((p >> 16) & 0xFF) as i32;
            let pg = ((p >> 8) & 0xFF) as i32;
            let pb = (p & 0xFF) as i32;
            let o = ((y * w + x) * 3) as usize;
            rgb[o] = (pr + wr * (255 - a) / 255).clamp(0, 255) as u8;
            rgb[o + 1] = (pg + wg * (255 - a) / 255).clamp(0, 255) as u8;
            rgb[o + 2] = (pb + wb * (255 - a) / 255).clamp(0, 255) as u8;
        }
    }
    // 叠加内嵌原生 EDIT（总览搜索框 / 编辑小窗输入框）：把真实 EDIT 用 WM_PRINTCLIENT 画进离屏位图后原样覆盖 RGB
    let child_edit = if st.page == Page::Overview && !st.ov_search.is_null() { Some(st.ov_search) } else if !st.edit.is_null() { Some(st.edit) } else { None };
    if let Some(ed) = child_edit {
        let mut erc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(ed, &mut erc); }
        let (ew, eh) = (erc.right - erc.left, erc.bottom - erc.top);
        if ew > 2 && eh > 2 {
            let mut pt = AuditPt { x: 0, y: 0 };
            unsafe {
                ClientToScreen(ed, &mut pt);
                ScreenToClient(st.hwnd, &mut pt);
            }
            let mut egc = GlassCache::new();
            if egc.ensure(ew, eh) {
                egc.clear_rect(0,0,ew,eh);
                with_gp(egc.hdc(), || { set_glass_draw(false); round_box(egc.hdc(), &RECT{left:0,top:0,right:ew,bottom:eh}, 0, C_INPUT_BG(), None); });
                unsafe { SendMessageW(ed, 0x0317 /*WM_PRINTCLIENT*/, egc.hdc() as usize, 6 /*PRF_CLIENT|PRF_ERASEBKGND*/); }
                let ebits = unsafe { std::slice::from_raw_parts(egc.bits(), (ew * eh) as usize) };
                for yy in 0..eh {
                    let dy = pt.y + yy;
                    if dy < 0 || dy >= h { continue; }
                    for xx in 0..ew {
                        let dx = pt.x + xx;
                        if dx < 0 || dx >= w { continue; }
                        let ep = ebits[(yy * ew + xx) as usize];
                        let o = ((dy * w + dx) * 3) as usize;
                        rgb[o] = (ep & 0xFF) as u8;        // DIB u32 存 0x00BBGGRR（COLORREF 布局）
                        rgb[o + 1] = ((ep >> 8) & 0xFF) as u8;
                        rgb[o + 2] = ((ep >> 16) & 0xFF) as u8;
                    }
                }
            }
            egc.release_canvas();
        }
    }
    gc.release_canvas();
    write_bmp24(path, w, h, &rgb);
}
