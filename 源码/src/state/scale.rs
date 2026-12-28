use crate::consts::WM_SETFONT;
use crate::state::State;
use crate::theme::make_font;
use crate::win32::{HFONT, SendMessageW};

/// 全程序唯一的界面字体规格表（逻辑 px、GDI 字重、字族）。初始建窗与 DPI 变化共用，
/// 避免两处规格漂移（label 此前一处 500、一处 600）。粗体判断统一按字重 ≥550 交给字体层映射。
pub const UI_FONT_SPECS: [(f32, i32, &str); 10] = [
    (16.5, 700, "Microsoft YaHei UI"), // font_page
    (14.5, 400, "Microsoft YaHei UI"), // font_ui
    (13.0, 400, "Microsoft YaHei UI"), // font_small
    (14.5, 600, "Microsoft YaHei UI"), // font_btn
    (12.0, 400, "Consolas"),           // font_mono
    (12.0, 700, "Consolas"),           // font_mono_b
    (12.0, 400, "Microsoft YaHei UI"), // font_tiny
    (23.0, 700, "Microsoft YaHei UI"), // font_h1
    (13.5, 600, "Microsoft YaHei UI"), // font_label
    (13.0, 600, "Microsoft YaHei UI"), // font_btn_sm
];

/// 按统一规格表创建 10 个界面 HFONT（调用方负责在替换时 destroy_font）。
pub fn create_ui_fonts(scale: f32) -> [HFONT; 10] {
    let s = scale.clamp(0.5, 4.0);
    let mut out = [std::ptr::null_mut(); 10];
    let mut i = 0;
    while i < UI_FONT_SPECS.len() {
        let (px, weight, face) = UI_FONT_SPECS[i];
        out[i] = make_font((px * s).round() as i32, weight, face);
        i += 1;
    }
    out
}

impl State {
    /// 应用新的统一缩放倍率：重建全部 UI 字体并同步原生 EDIT 子控件字体。
    /// 供 `WM_DPICHANGED` 跨 DPI 显示器移动与离屏 UI 审计共用，保证布局/字体口径一致。
    pub fn apply_ui_scale(&mut self, scale: f32) {
        let s = scale.clamp(0.5, 4.0);
        let new_fonts = create_ui_fonts(s);
        let old_fonts = [
            self.font_page, self.font_ui, self.font_small, self.font_btn, self.font_mono,
            self.font_mono_b, self.font_tiny, self.font_h1, self.font_label, self.font_btn_sm,
        ];
        self.scale = s;
        self.font_page = new_fonts[0];
        self.font_ui = new_fonts[1];
        self.font_small = new_fonts[2];
        self.font_btn = new_fonts[3];
        self.font_mono = new_fonts[4];
        self.font_mono_b = new_fonts[5];
        self.font_tiny = new_fonts[6];
        self.font_h1 = new_fonts[7];
        self.font_label = new_fonts[8];
        self.font_btn_sm = new_fonts[9];
        unsafe {
            for f in old_fonts {
                crate::theme::destroy_font(f);
            }
            if !self.edit.is_null() {
                SendMessageW(self.edit, WM_SETFONT, self.font_ui as usize, 1);
            }
            if !self.ov_search.is_null() {
                SendMessageW(self.ov_search, WM_SETFONT, self.font_ui as usize, 1);
            }
        }
    }
}