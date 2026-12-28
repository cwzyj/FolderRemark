use crate::config::cfg_dword_get;
use crate::hover_cone::{CONE_DWELL_MS, CONE_JITTER_PX, ConeDecision, ConePoint, ConeRect, near_edge_corners, point_in_triangle};
use crate::win32::{DefWindowProcW, GetTickCount64, HWND};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy)]
pub struct ConeState {
    pub active: bool,
    pub origin: ConePoint,
    pub dwell_pos: ConePoint,
    pub dwell_since_ms: u64,
    tri_b: ConePoint,
    tri_c: ConePoint,
    aabb: (i32, i32, i32, i32),
    tri_key: (ConePoint, ConeRect),
}

impl ConeState {
    pub fn new(origin: ConePoint, now_ms: u64) -> Self {
        Self {
            active: true, origin, dwell_pos: origin, dwell_since_ms: now_ms,
            tri_b: (0, 0), tri_c: (0, 0), aabb: (0, 0, 0, 0),
            tri_key: ((i32::MIN, i32::MIN), (i32::MIN, i32::MIN, i32::MIN, i32::MIN)),
        }
    }

    pub fn reset(&mut self) {
        self.active = false;
    }

    /// 几何缓存：仅在起点或卡片矩形变化时重算底边顶点与包围盒，避免 12ms 轮询重复求交点。
    fn ensure_triangle(&mut self, card: ConeRect) {
        let key = (self.origin, card);
        if self.tri_key == key {
            return;
        }
        self.tri_key = key;
        let (b, c) = near_edge_corners(card, self.origin);
        self.tri_b = b;
        self.tri_c = c;
        let min_x = self.origin.0.min(b.0).min(c.0);
        let min_y = self.origin.1.min(b.1).min(c.1);
        let max_x = self.origin.0.max(b.0).max(c.0);
        let max_y = self.origin.1.max(b.1).max(c.1);
        self.aabb = (min_x, min_y, max_x, max_y);
    }

    /// 当前底边两角（供可视化图层直接复用 update 刚算好的缓存，不再重算）
    pub fn corners(&self) -> (ConePoint, ConePoint) {
        (self.tri_b, self.tri_c)
    }

    /// 每帧（或鼠标位置查询时）调用一次。调用方负责在鼠标进入面板内部时不调用（面板内部天然保持）。
    pub fn update(&mut self, cur: ConePoint, card: ConeRect, now_ms: u64) -> ConeDecision {
        if !self.active {
            return ConeDecision::Inactive;
        }
        self.ensure_triangle(card);
        // 先用包围盒快速排除远处光标（远离锥体时无需做 3 次 64 位叉积）
        let (x0, y0, x1, y1) = self.aabb;
        if cur.0 < x0 || cur.0 > x1 || cur.1 < y0 || cur.1 > y1 || !point_in_triangle(cur, self.origin, self.tri_b, self.tri_c) {
            self.active = false;
            return ConeDecision::SwitchNow;
        }
        let dx = (cur.0 - self.dwell_pos.0).abs();
        let dy = (cur.1 - self.dwell_pos.1).abs();
        if dx > CONE_JITTER_PX || dy > CONE_JITTER_PX {
            self.dwell_pos = cur;
            self.dwell_since_ms = now_ms;
        }
        if now_ms.saturating_sub(self.dwell_since_ms) >= CONE_DWELL_MS {
            self.active = false;
            return ConeDecision::DwellSwitch;
        }
        ConeDecision::KeepAndSuppress
    }
}

// ---------------- 触控 / 键盘隔离辅助 ----------------

pub static TOUCH_UNTIL_TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) mod raw {
    use core::ffi::c_void;
    #[link(name = "user32", kind = "raw-dylib")]
    extern "system" {
        pub fn GetAsyncKeyState(vk: i32) -> i16;
        pub fn GetMessageExtraInfo() -> isize;
        pub fn UpdateLayeredWindow(hwnd: *mut c_void, hdc_dst: *mut c_void, dst_pt: *const WinPoint, size: *const WinSize, hdc_src: *mut c_void, src_pt: *const WinPoint, cr_key: u32, blend: *const BlendFn, flags: u32) -> i32;
    }
    #[link(name = "gdi32", kind = "raw-dylib")]
    extern "system" {
        pub fn CreateDIBSection(hdc: *mut c_void, bmi: *const Bmi, usage: u32, bits: *mut *mut c_void, hsec: *mut c_void, offset: u32) -> *mut c_void;
    }
    #[repr(C)]
    pub struct WinPoint { pub x: i32, pub y: i32 }
    #[repr(C)]
    pub struct WinSize { pub cx: i32, pub cy: i32 }
    #[repr(C)]
    pub struct BlendFn { pub op: u8, pub flags: u8, pub alpha: u8, pub fmt: u8 }
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Bih {
        pub size: u32, pub w: i32, pub h: i32, pub planes: u16, pub bpp: u16,
        pub comp: u32, pub size_img: u32, pub xppm: i32, pub yppm: i32, pub clr_used: u32, pub clr_imp: u32,
    }
    #[repr(C)]
    pub struct Bmi { pub hdr: Bih, pub colors: [u32; 1] }
}

/// 鼠标消息是否由触控或笔模拟产生（MI_WP_SIGNATURE 0xFF515700，掩码 0xFFFFFF80）
pub fn msg_is_touch_mouse() -> bool {
    unsafe { (raw::GetMessageExtraInfo() as u32 & 0xFFFF_FF80) == 0xFF51_5700 }
}

pub fn note_touch_activity() {
    TOUCH_UNTIL_TICK.store(unsafe { GetTickCount64() }.wrapping_add(1200), std::sync::atomic::Ordering::Relaxed);
}

pub fn touch_recent() -> bool {
    let until = TOUCH_UNTIL_TICK.load(std::sync::atomic::Ordering::Relaxed);
    (unsafe { GetTickCount64() }) < until
}

/// 方向键 / Tab 刚被按下时返回 true（键盘导航不走鼠标预测锥）
pub fn keyboard_nav_edge(prev: &mut [bool; 5]) -> bool {
    let vks = [0x26i32, 0x28, 0x25, 0x27, 0x09]; // Up Down Left Right Tab
    let mut edge = false;
    for (i, &vk) in vks.iter().enumerate() {
        let down = unsafe { raw::GetAsyncKeyState(vk) } as u16 & 0x8000 != 0;
        if down && !prev[i] {
            edge = true;
        }
        prev[i] = down;
    }
    edge
}

/// 可视化三角是否显示：注册表 HKCU\Software\FolderRemark\HoverConeVisual（默认 1 显示；0 仅隐藏图形，预测逻辑不变）
pub fn cone_visual_enabled() -> bool {
    static CACHE: OnceLock<Mutex<(u64, bool)>> = OnceLock::new();
    let cell = CACHE.get_or_init(|| Mutex::new((0, true)));
    let now = unsafe { GetTickCount64() };
    let mut g = cell.lock().unwrap_or_else(|e| e.into_inner());
    if now.wrapping_sub(g.0) >= 1000 {
        g.0 = now;
        g.1 = cfg_dword_get("HoverConeVisual").unwrap_or(1) != 0;
    }
    g.1
}

// ---------------- 穿透点击的半透明预测锥图层（纯 Rust 扫描线 + UpdateLayeredWindow） ----------------

pub(super) extern "system" fn cone_layer_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        match msg {
            0x0084 => -1, // WM_NCHITTEST -> HTTRANSPARENT：图层永不拦截鼠标
            0x0021 => 3,  // WM_MOUSEACTIVATE -> MA_NOACTIVATE
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

