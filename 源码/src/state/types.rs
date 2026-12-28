use crate::glass::{GlassCache, GlassReveal};
use crate::plugins::Plugin;
use crate::shortcuts::{ScKey, ScSlot};
use crate::stepper::StepperKind;
use crate::ui_types::{Btn, Mode, Page};
use crate::win32::{HANDLE, HBRUSH, HCURSOR, HFONT, HICON, HINSTANCE, HWND, RECT};

/// 下划线指示器滑动状态（标签切换 220ms ease-out，可打断：新起点取当前插值位置）
#[derive(Clone, Copy)]
pub struct SlideInd { pub from_x: f32, pub from_w: f32, pub t: f32 }
impl SlideInd {
    pub const fn new() -> Self { Self { from_x: 0.0, from_w: 0.0, t: 1.0 } }
    pub fn start(&mut self, x: f32, w: f32) { self.from_x = x; self.from_w = w; self.t = 0.0; }
    pub fn at(&self, tx: f32, tw: f32) -> (f32, f32) {
        if self.t >= 1.0 { return (tx, tw); }
        let k = 1.0 - (1.0 - self.t).powi(3);
        (self.from_x + (tx - self.from_x) * k, self.from_w + (tw - self.from_w) * k)
    }
}

impl Default for SlideInd {
    fn default() -> Self {
        Self::new()
    }
}

pub struct State {
    pub mode: Mode,
    pub page: Page,
    pub close_after_save: bool,
    pub recording: Option<ScSlot>,
    pub hover_delay: u32,
    pub glass_opacity: u32,
    pub sc_save: ScKey,
    pub sc_cancel: ScKey,
    pub sc_delete: ScKey,
    pub sc_quick: ScKey,
    pub sc_active: ScKey,
    pub tray_added: bool,
    pub tray_icon: HICON,
    pub wm_taskbar_created: u32,
    pub mutex: HANDLE,
    pub glass: GlassCache,
    /// 毛玻璃开关的圆形扩散换肤：切换瞬间的旧帧快照 + 扩散进度（结束/隐藏即释放）
    pub reveal: GlassReveal,
    /// 鼠标是否在窗口（含子控件）内
    pub cursor_inside: bool,
    /// 当前窗口是否成功应用系统 Acrylic 背景（失败或关闭毛玻璃时为 false，绘制回退不透明）
    pub acrylic: bool,
    /// 已因隐藏/最小化释放渲染缓冲并收缩内存（恢复显示时由 restore_visible 置回 false）
    pub render_suspended: bool,
    /// 正处于原生拖拽尺寸会话（WM_ENTERSIZEMOVE..WM_EXITSIZEMOVE），期间上屏后只做 GdiFlush
    pub in_size_move: bool,
    /// 当前窗口是否持有 1ms 计时器精度（动画/拖拽期间持有，空闲释放）
    pub hi_res_timer: bool,
    pub hwnd: HWND,
    pub edit: HWND,
    pub edit_old_proc: isize,
    pub inst: HINSTANCE,
    pub folder: String,
    pub exe: String,
    pub exe_dir: String,
    pub scale: f32,
    pub cw: i32,
    pub ch: i32,
    pub font_page: HFONT,
    pub font_ui: HFONT,
    pub font_small: HFONT,
    pub font_btn: HFONT,
    pub font_mono: HFONT,
    pub font_mono_b: HFONT,
    pub font_tiny: HFONT,
    /// 新版主界面专用字号：页头 22/700、行标签 13/500、小按钮 12.5/600
    pub font_h1: HFONT,
    pub font_label: HFONT,
    pub font_btn_sm: HFONT,
    /// 设置页整页滚动偏移与最大可滚动距离（逻辑像素按缩放换算；总览列表仍用 ov_scroll）
    pub page_scroll: i32,
    pub page_scroll_max: i32,
    pub mcp_config: String,
    pub edit_bg: HBRUSH,
    pub hand_cursor: HCURSOR,
    pub arrow_cursor: HCURSOR,
    pub buttons: Vec<Btn>,
    pub hover: Option<usize>,
    pub pressed: Option<usize>,
    /// 正在拖动的步进器量程滑轨（Some 期间鼠标已 SetCapture，移出窗口仍持续更新）
    pub stepper_drag: Option<StepperKind>,
    pub tracking: bool,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub explorer_on: bool,
    pub menu_on: bool,
    pub menu_busy: bool,
    pub update_busy: bool,
    pub update_latest: String,
    pub path_on: bool,
    pub autostart_on: bool,
    pub plugins: Vec<Plugin>,
    pub plugins_shown: usize,
    pub plugin_top: i32,
    pub mcp_top: i32,
    pub editor_card: RECT,
    pub editor_edit: RECT,
    pub note_exists: bool,
    pub status: String,
    pub status_ok: bool,
    pub edit_focused: bool,
    pub note_len: usize,
    // ---- 16ms SetTimer 驱动的纯 GDI 动画与即时反馈状态 ----
    pub t0: std::time::Instant,
    pub last_tick_ms: u64,
    pub timer_on: bool,
    pub sw_phys: std::collections::HashMap<u32, (f32, f32)>,
    pub path_drawer_open: bool,
    pub path_drawer_prog: f32,
    pub path_copied_until: u64,
    pub delay_dim: f32,
    pub nav_bar_pos: f32,
    pub nav_bar_from: f32,
    pub nav_bar_t: f32,
    pub ap_ind: SlideInd,
    pub page_anim_t: f32,
    pub plugin_scroll: i32,
    pub plugin_list_top: i32,
    pub plugin_list_bottom: i32,
    pub plugin_max_scroll: i32,
    pub plugin_detail_idx: Option<usize>,
    pub plugin_detail_prog: f32,
    pub plugin_undo: Option<(String, String, bool, u64)>,
    pub rec_state: u8, // 0 无/普通录制, 1 非法键红提示, 2 冲突琥珀提示, 3 录制成功短暂高亮
    pub rec_flash_until: u64,
    pub rec_flash_slot: Option<ScSlot>,
    pub rec_bad_key: Option<ScKey>,
    pub rec_preview: Option<ScKey>,
    pub rec_msg: String,
    pub sc_reset_until: u64,
    pub mcp_copied_until: u64,
    pub del_armed_until: u64,
    pub undo_until: u64,
    pub undo_text: String,
    pub save_anim_until: u64,
    pub close_pending_at: u64,
    // ---- v1.4 模块化与总览/外观扩展状态 ----
    pub ov_search: HWND,
    pub ov_search_focused: bool,
    pub ov_scroll: usize,
    pub ov_sel_path: String,
    pub ov_tab_undo: bool,
    pub ov_filter_tag: String,
    pub ov_stale_only: bool,
    pub ov_undo_sel_idx: Option<usize>,
    pub ov_copy_until: u64,
    pub ap_tab: u8,
    pub ap_scroll: usize,
    pub ap_sel_key: String,
    pub ai_prompt_copied_until: u64,
    pub click_x: i32,
    pub click_y: i32,
    pub ov_backlinks_mode: Option<String>,
    pub ov_health_only: bool,
    pub ov_history_mode: Option<String>,
    pub ed_hist_chips: Vec<String>,
    pub ed_links_parsed: Vec<String>,
    pub settings_search: HWND,
    pub settings_search_open: bool,
    pub settings_search_sel: usize,
    pub settings_search_highlight: Option<u32>,
    pub ov_import_preview: Option<crate::backup::ImportPlan>,
    pub ov_import_scroll: usize,
}

