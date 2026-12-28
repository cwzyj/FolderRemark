
// 颜色（入参按 RGB 写，转成 Win32 的 COLORREF 0x00BBGGRR）

pub const C_WHITE: u32 = 0xFFFFFF;

pub const WM_COMMAND: u32 = 0x0111;

pub const BTN_SAVE: u32 = 1;

pub const BTN_CANCEL: u32 = 2;

pub const BTN_DELETE: u32 = 3;

pub const BTN_DONE: u32 = 4;

pub const BTN_ROW_MENU: u32 = 101;

pub const BTN_ROW_PATH: u32 = 102;

pub const BTN_COPY_MCP: u32 = 103;

pub const BTN_ROW_AUTOSTART: u32 = 104;

pub const BTN_ROW_EXPLORER: u32 = 106;

pub const BTN_PLUGIN_FILE: u32 = 107;

pub const BTN_PLUGIN_DIR: u32 = 108;

pub const BTN_ROW_CLOSESAVE: u32 = 109;

pub const BTN_ROW_SC_SAVE: u32 = 110;

pub const BTN_ROW_SC_CANCEL: u32 = 111;

pub const BTN_ROW_SC_DELETE: u32 = 112;

pub const BTN_SC_RESET: u32 = 113;

pub const BTN_ROW_HOVERDELAY: u32 = 114;

/// 设置行「ⓘ」信息按钮 ID = BTN_INFO_BASE + 行按钮 ID（仅少量需要补充说明的行生成）
pub const BTN_INFO_BASE: u32 = 5000;

pub const BTN_HOVER_MINUS: u32 = 115;

pub const BTN_HOVER_PLUS: u32 = 116;

pub const BTN_CHECK_UPDATE: u32 = 117;

pub const BTN_CHROME_MIN: u32 = 120;

pub const BTN_CHROME_CLOSE: u32 = 121;

pub const BTN_PLUGIN_BASE: u32 = 200;

pub const BTN_NAV_BASE: u32 = 300;

pub const BTN_PLUGIN_REMOVE_BASE: u32 = 500;

pub const BTN_PATH_USAGE: u32 = 118;

pub const BTN_PATH_COPY: u32 = 119;

pub const BTN_COPY_ED_PATH: u32 = 122;

pub const BTN_ED_UNDO: u32 = 123;

pub const BTN_PLUGIN_UNDO: u32 = 124;

pub const BTN_DARK_MODE: u32 = 125;

pub const BTN_ROW_GLASS: u32 = 128;

pub const BTN_GLASS_OPACITY_MINUS: u32 = 129;

pub const BTN_GLASS_OPACITY_PLUS: u32 = 130;

pub const BTN_GLASS_OPACITY_VAL: u32 = 131;

/// 两处连体步进器下方的量程滑轨热区（`BtnKind::Slider`，统一几何见 `stepper.rs`）
pub const BTN_HOVER_TRACK: u32 = 132;

pub const BTN_GLASS_OPACITY_TRACK: u32 = 133;

pub const BTN_PLUGIN_DETAIL_BASE: u32 = 700;

pub const TIMER_ANIM: usize = 0x51;
pub const PAGE_BTN_EXTRA_BASE: u32 = 800;

// 统一外壳尺寸（逻辑像素，按 DPI 缩放；实际窗口按屏幕工作区自动收缩）

pub const WIN_W: f32 = 900.0;

pub const WIN_H: f32 = 600.0;

pub const WIN_MIN_W: f32 = 760.0;

pub const WIN_MIN_H: f32 = 580.0;

pub const WIN_FIT_MARGIN: f32 = 48.0;

pub const WIN_EDITOR_W: f32 = 420.0;

pub const WIN_EDITOR_H: f32 = 272.0;

pub const ED_MIN_W: f32 = 384.0;

pub const ED_MIN_H: f32 = 240.0;

pub const DRAG_H_MAIN: f32 = 44.0;

pub const DRAG_H_EDITOR: f32 = 31.0;

pub const CHROME_BTN_W: f32 = 34.0;

pub const CHROME_BTN_H: f32 = 28.0;

pub const SIDEBAR_W: f32 = 208.0;

/// 侧栏固定展开宽度：不使用断点跳变，拖拽缩放时内容区连续线性变化。
pub const CONTENT_PAD_X: f32 = 28.0;

pub const SWITCH_W: f32 = 40.0;

pub const SWITCH_H: f32 = 22.0;

pub const STEP_BTN: f32 = 28.0;

pub const STEP_VAL: f32 = 56.0;

pub const NAV_TOP: f32 = 76.0;

pub const NAV_H: f32 = 44.0;

pub const NAV_GAP: f32 = 6.0;

pub const MAX_NOTE_CHARS: usize = 512;

pub const EDIT_RAW_LIMIT_CHARS: usize = MAX_NOTE_CHARS * 8;

pub const APP_VERSION: &str = "1.3";
// 全自动更新：读仓库 VERSION 判断版本，下载对应 Release 的 FolderRemark.zip 自动替换重启

pub const UPDATE_URL_MIRROR: &str = "https://hk.gh-proxy.com/https://raw.githubusercontent.com/CWZ5678/FolderRemark/main/VERSION";

pub const UPDATE_URL_DIRECT: &str = "https://raw.githubusercontent.com/CWZ5678/FolderRemark/main/VERSION";

pub const UPDATE_PKG_NAME: &str = "FolderRemark.zip";

pub const FOOTER_TEXT: &str = "日常设置写入 HKCU，备注保存在各文件夹的 desktop.ini（纯本地，不上传）";

