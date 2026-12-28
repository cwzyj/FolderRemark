use crate::consts::WM_APP;

// ---- v1.4 模块化与备注垂直扩展新增常量 ----
pub const WM_GETMINMAXINFO: u32 = 0x0024;
pub const WM_NCCALCSIZE: u32 = 0x0083;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_ENTERSIZEMOVE: u32 = 0x0231;
pub const WM_EXITSIZEMOVE: u32 = 0x0232;
pub const WM_HOTKEY: u32 = 0x0312;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MOUSEACTIVATE: u32 = 0x0021;

pub const HTLEFT: isize = 10;
pub const HTRIGHT: isize = 11;
pub const HTTOP: isize = 12;
pub const HTTOPLEFT: isize = 13;
pub const HTTOPRIGHT: isize = 14;
pub const HTBOTTOM: isize = 15;
pub const HTBOTTOMLEFT: isize = 16;
pub const HTBOTTOMRIGHT: isize = 17;

pub const WS_THICKFRAME: u32 = 0x00040000;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const EM_SETCUEBANNER: u32 = 0x1501;
pub const EM_GETSEL: u32 = 0x00B0;

pub const WM_APP_QUICK_TOGGLE: u32 = WM_APP + 40;
pub const WM_APP_PIN_ADD: u32 = WM_APP + 41;
pub const WM_APP_INDEX_DONE: u32 = WM_APP + 42;
pub const WM_APP_HEALTH_DONE: u32 = WM_APP + 44;

pub const HOTKEY_QUICK_ID: i32 = 0x4601;
pub const HOTKEY_ACTIVE_ID: i32 = 0x4602;
pub const TRAY_CMD_PAUSE30: usize = 4;
pub const TRAY_CMD_PAUSE_TODAY: usize = 5;
pub const TRAY_CMD_RESUME: usize = 6;
pub const TRAY_CMD_GHOST_TOGGLE: usize = 7;
pub const SC_VALUE_QUICK: &str = "ShortcutQuick";
pub const SC_VALUE_ACTIVE: &str = "ShortcutActiveFolder";
pub const REG_VALUE_DBL_CTRL: &str = "DoubleCtrlOn";

pub const BTN_ROW_SC_QUICK: u32 = 126;
pub const BTN_ROW_SC_ACTIVE: u32 = 127;
pub const BTN_COPY_AI_PROMPT: u32 = 900;
pub const BTN_SEARCH_RES_BASE: u32 = 3400;
pub const BTN_IMPORT_CONFIRM: u32 = 3410;
pub const BTN_IMPORT_CANCEL: u32 = 3411;
pub const BTN_IMPORT_UP: u32 = 3412;
pub const BTN_IMPORT_DOWN: u32 = 3413;

// 总览页按钮
pub const BTN_OV_TAB_NOTES: u32 = 901;
pub const BTN_OV_TAB_UNDO: u32 = 902;
pub const BTN_OV_SCAN: u32 = 903;
pub const BTN_OV_IMPORT: u32 = 907;
pub const BTN_OV_STALE_FILTER: u32 = 908;
pub const BTN_OV_EDIT_SEL: u32 = 911;
pub const BTN_OV_OPEN_SEL: u32 = 912;
pub const BTN_OV_COPY_SEL: u32 = 913;
pub const BTN_OV_BACKLINKS: u32 = 914;
pub const BTN_OV_SNAP_RESET: u32 = 915;
pub const BTN_OV_UNDO_SEL: u32 = 916;
pub const BTN_OV_UNDO_BATCH: u32 = 917;
pub const BTN_OV_CLEAR_TAG: u32 = 918;
pub const BTN_OV_HEALTH_FILTER: u32 = 920;
pub const BTN_OV_HISTORY: u32 = 921;
pub const BTN_OV_HISTORY_BACK: u32 = 922;
pub const BTN_OV_ROW_BASE: u32 = 2000;
pub const BTN_OV_TAGCHIP_BASE: u32 = 2100;
pub const BTN_OV_HISTORY_RESTORE_BASE: u32 = 2200;

// 外观与卡片页按钮
pub const BTN_AP_TAB_BASE: u32 = 3100;
pub const BTN_AP_MOD_UP: u32 = 3110;
pub const BTN_AP_MOD_DOWN: u32 = 3111;
pub const BTN_AP_MOD_RESET: u32 = 3112;
pub const BTN_AP_W_MINUS: u32 = 3113;
pub const BTN_AP_W_PLUS: u32 = 3114;
pub const BTN_AP_H_MINUS: u32 = 3115;
pub const BTN_AP_H_PLUS: u32 = 3116;
pub const BTN_AP_WIN_DEFAULT: u32 = 3117;
pub const BTN_AP_WIN_WIDE: u32 = 3118;
pub const BTN_AP_WIN_LARGE: u32 = 3119;
pub const BTN_AP_WIN_COMPACT: u32 = 3139;
pub const BTN_AP_CF_MINUS: u32 = 3120;
pub const BTN_AP_CF_PLUS: u32 = 3121;
pub const BTN_AP_CW_MINUS: u32 = 3122;
pub const BTN_AP_CW_PLUS: u32 = 3123;
pub const BTN_AP_CL_MINUS: u32 = 3124;
pub const BTN_AP_CL_PLUS: u32 = 3125;
pub const BTN_AP_CTHEME: u32 = 3126;
pub const BTN_AP_LANG: u32 = 3127;
pub const BTN_AP_DBLCTRL: u32 = 3128;
pub const BTN_AP_HOVER_PREVIEW: u32 = 3129;
pub const BTN_AP_CO_MINUS: u32 = 3130;
pub const BTN_AP_CO_PLUS: u32 = 3131;
pub const BTN_AP_CB_MINUS: u32 = 3132;
pub const BTN_AP_CB_PLUS: u32 = 3133;
pub const BTN_AP_GHOST: u32 = 3134;
pub const BTN_AP_MODVIS_BASE: u32 = 3140;
pub const BTN_AP_MODROW_BASE: u32 = 3160;
// 新版界面：悬停卡片 5 个连体步进器的数值与量程滑轨按钮（−/+ 复用上面的 BTN_AP_CF_* 等常量）
pub const BTN_AP_CF_VAL: u32 = 3210;
pub const BTN_AP_CF_TRACK: u32 = 3211;
pub const BTN_AP_CW_VAL: u32 = 3212;
pub const BTN_AP_CW_TRACK: u32 = 3213;
pub const BTN_AP_CL_VAL: u32 = 3214;
pub const BTN_AP_CL_TRACK: u32 = 3215;
pub const BTN_AP_CO_VAL: u32 = 3216;
pub const BTN_AP_CO_TRACK: u32 = 3217;
pub const BTN_AP_CB_VAL: u32 = 3218;
pub const BTN_AP_CB_TRACK: u32 = 3219;
// 新版界面：分段胶囊的独立段按钮（主题 3 段 / 语言 2 段）
pub const BTN_AP_CTHEME_BASE: u32 = 3220;
pub const BTN_AP_LANG_BASE: u32 = 3224;
/// 模块列表中每一行右侧的「显示中/已隐藏」状态胶囊（按 slot 切换该行显隐，和底部动作栏的选中项开关分开）
pub const BTN_AP_MODPILL_BASE: u32 = 3240;

// 编辑小窗增强按钮
pub const BTN_ED_ROLLBACK: u32 = 3001;
pub const BTN_ED_LINK_ADD: u32 = 3002;
pub const BTN_ED_HIST_BASE: u32 = 3010;
pub const BTN_ED_LINK_OPEN_BASE: u32 = 3020;
pub const WM_ACTIVATE: u32 = 0x0006;
