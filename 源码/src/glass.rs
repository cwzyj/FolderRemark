// 原生毛玻璃（Windows Acrylic）+ 32 位预乘 ARGB 画布。
//
// 方案要点（实测 Win11 26H2 2560×1600@200% 后定型）：
// 1. 主窗/编辑小窗保持普通非分层窗口（原生 EDIT 子控件、任务栏动画、拖拽缩放全部照旧），
//    通过 SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND, flags=2, 主题色) 交给 DWM 做 GPU 模糊；
// 2. WM_PAINT 画到 32bpp 自上而下 DIB 而不是普通兼容位图：GDI+ 半透明圆角/面板直接写入预乘 ARGB，
//    再 BitBlt 到窗口 DC，DWM 会按逐像素 alpha 与 Acrylic 背景合成（非分层窗口同样生效）；
// 3. GDI 的 DrawTextW 不维护 alpha 字节，会破坏预乘关系：text_in 在绘制前快照矩形，画完按文字颜色
//    反推覆盖率并修复 alpha（纯 Rust 像素循环，只遍历文字矩形，不额外分配大缓冲）；
// 4. 不再做软件截屏/CPU 盒式模糊；旧方案既卡又容易在移动/缩放窗口时抓到残影。

use crate::theme::{cref, is_dark_mode, is_glass_mode};
use crate::win32::HWND;

mod raw {
    use core::ffi::c_void;
    #[link(name = "user32", kind = "raw-dylib")]
    extern "system" {
        pub fn SetWindowCompositionAttribute(hwnd: *mut c_void, data: *mut WinCompAttrData) -> i32;
    }
    #[link(name = "gdi32", kind = "raw-dylib")]
    extern "system" {
        pub fn CreateDIBSection(hdc: *mut c_void, bmi: *const Bmi, usage: u32, bits: *mut *mut c_void, hsec: *mut c_void, offset: u32) -> *mut c_void;
        pub fn GdiFlush() -> i32;
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Bih {
        pub size: u32, pub w: i32, pub h: i32, pub planes: u16, pub bpp: u16,
        pub comp: u32, pub size_img: u32, pub xppm: i32, pub yppm: i32, pub clr_used: u32, pub clr_imp: u32,
    }
    #[repr(C)]
    pub struct Bmi { pub hdr: Bih, pub colors: [u32; 1] }

    /// Windows 10/11 Acrylic 策略：state=4 (ACCENT_ENABLE_ACRYLICBLURBEHIND)，flags=2 启用 GradientColor。
    /// color 为 0xAABBGGRR（与 COLORREF 低字节序一致）。
    #[repr(C)]
    pub struct AccentPolicy {
        pub state: i32,
        pub flags: i32,
        pub color: u32,
        pub anim: i32,
    }
    #[repr(C)]
    pub struct WinCompAttrData {
        pub attr: i32,
        pub data: *mut c_void,
        pub size: usize,
    }
}

const WCA_ACCENT_POLICY: i32 = 19;
const ACCENT_DISABLED: i32 = 0;
const ACCENT_ENABLE_ACRYLIC_BLUR_BEHIND: i32 = 4;
const ACCENT_FLAG_USE_GRADIENT_COLOR: i32 = 2;

fn set_window_accent(hwnd: HWND, state: i32, flags: i32, color: u32) -> bool {
    if hwnd.is_null() { return false; }
    unsafe {
        let mut policy = raw::AccentPolicy { state, flags, color, anim: 0 };
        let mut data = raw::WinCompAttrData {
            attr: WCA_ACCENT_POLICY,
            data: &mut policy as *mut raw::AccentPolicy as *mut core::ffi::c_void,
            size: std::mem::size_of::<raw::AccentPolicy>(),
        };
        raw::SetWindowCompositionAttribute(hwnd, &mut data) != 0
    }
}

/// 给窗口开启/关闭系统 Acrylic 背景。返回 false 表示系统调用失败（调用方回退不透明绘制）。
pub fn apply_acrylic(hwnd: HWND) -> bool {
    if is_glass_mode() {
        // 系统 Acrylic tint 按当前主题着色（浅色 F2F2F0 / 深色 141416），alpha 0x58 随不透明度倍率缩放并 clamp 0x20..0xC8。
        // 换肤时旧帧已由切换前的整窗屏幕快照做不透明遮罩，圆外不会透出新 tint；圆内由新画布覆盖。
        let tint = cref(if is_dark_mode() { 0x141416 } else { 0xF2F2F0 });
        let alpha = (0x58u32 as f32 * glass_alpha_factor()).round().clamp(0x20 as f32, 0xC8 as f32) as u32;
        set_window_accent(hwnd, ACCENT_ENABLE_ACRYLIC_BLUR_BEHIND, ACCENT_FLAG_USE_GRADIENT_COLOR, (alpha << 24) | (tint & 0x00FF_FFFF))
    } else {
        disable_acrylic(hwnd)
    }
}

/// 撤掉窗口上的系统 Acrylic 模糊（隐藏到托盘/最小化时调用，释放 DWM 侧合成资源）。
pub fn disable_acrylic(hwnd: HWND) -> bool {
    set_window_accent(hwnd, ACCENT_DISABLED, 0, 0)
}

mod cache;
mod rect_fill;
pub(crate) mod material;
mod surface;
pub(crate) mod sprite_cache;
mod paint;
mod reveal;
mod reveal_bake;
mod reveal_bits;
mod reveal_ring;
pub(crate) mod layer_cache;

pub use cache::*;
pub use material::*;
pub use surface::*;
pub use paint::*;
pub use reveal::*;
pub use layer_cache::*;
