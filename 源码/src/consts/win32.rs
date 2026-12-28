use crate::win32::HKEY;


pub const HKEY_CURRENT_USER: HKEY = 0x80000001usize as HKEY;

pub const HKEY_LOCAL_MACHINE: HKEY = 0x80000002usize as HKEY;



pub const WM_DESTROY: u32 = 0x0002;

pub const WM_PAINT: u32 = 0x000F;

pub const WM_CLOSE: u32 = 0x0010;

pub const WM_SETTINGCHANGE: u32 = 0x001A;

pub const WM_SETCURSOR: u32 = 0x0020;

pub const WM_MOUSEMOVE: u32 = 0x0200;

pub const WM_LBUTTONDOWN: u32 = 0x0201;

pub const WM_LBUTTONUP: u32 = 0x0202;

pub const WM_MOUSELEAVE: u32 = 0x02A3;

/// 鼠标捕获被系统改派（拖动滑轨期间弹菜单/切窗时中止拖动）
pub const WM_CAPTURECHANGED: u32 = 0x0215;

pub const WM_NCMOUSEMOVE: u32 = 0x00A0;
pub const WM_NCMOUSELEAVE: u32 = 0x02A2;

pub const WM_KEYDOWN: u32 = 0x0100;

pub const WM_KEYUP: u32 = 0x0101;

pub const WM_TIMER: u32 = 0x0113;

pub const WM_MOUSEWHEEL: u32 = 0x020A;

pub const WM_CHAR: u32 = 0x0102;

pub const WM_ERASEBKGND: u32 = 0x0014;

pub const WM_SETFONT: u32 = 0x0030;

pub const WM_CTLCOLOREDIT: u32 = 0x0133;

pub const WM_NULL: u32 = 0;

pub const WM_SETTEXT: u32 = 0x000C;

pub const SPI_GETWORKAREA: u32 = 0x0030;

pub const WM_NCHITTEST: u32 = 0x0084;

pub const WM_NCLBUTTONDBLCLK: u32 = 0x00A3;

pub const WM_SYSKEYDOWN: u32 = 0x0104;

pub const WM_SYSCHAR: u32 = 0x0106;

pub const WM_APP: u32 = 0x8000;

pub const WM_APP_SHOW: u32 = WM_APP + 1;

pub const WM_TRAY: u32 = WM_APP + 2;

pub const WM_APP_MENU_DONE: u32 = WM_APP + 3;

pub const WM_APP_DESTROY: u32 = WM_APP + 4;

pub const WM_APP_UPDATE: u32 = WM_APP + 5;

pub const WM_APP_UPDATE_PACKAGE: u32 = WM_APP + 6;

pub const WM_APP_THEME: u32 = WM_APP + 30;

pub const WM_APP_GLASS: u32 = WM_APP + 31;

pub const SEE_MASK_NOCLOSEPROCESS: u32 = 0x00000040;

pub const SEE_MASK_NOASYNC: u32 = 0x00000100;

pub const SEE_MASK_FLAG_NO_UI: u32 = 0x00000400;

pub const ERROR_CANCELLED: i32 = 1223;

pub const HTCLIENT: isize = 1;

pub const HTCAPTION: isize = 2;

pub const SW_MINIMIZE: i32 = 6;

pub const SW_RESTORE: i32 = 9;

pub const ERROR_ALREADY_EXISTS: u32 = 183;


pub const WS_CAPTION: u32 = 0x00C00000;

pub const WS_SYSMENU: u32 = 0x00080000;

pub const WS_MINIMIZEBOX: u32 = 0x00020000;

pub const WS_MAXIMIZEBOX: u32 = 0x00010000;

pub const WS_CLIPCHILDREN: u32 = 0x02000000;

pub const WS_POPUP: u32 = 0x80000000;

pub const WS_VISIBLE: u32 = 0x10000000;

pub const WS_CHILD: u32 = 0x40000000;


pub const WS_TABSTOP: u32 = 0x00010000;


pub const WS_EX_APPWINDOW: u32 = 0x00040000;

pub const ES_MULTILINE: u32 = 0x0004;

pub const ES_AUTOVSCROLL: u32 = 0x0040;

pub const ES_WANTRETURN: u32 = 0x1000;

pub const ES_NOHIDESEL: u32 = 0x0100;

pub const SW_HIDE: i32 = 0;

pub const SW_SHOW: i32 = 5;

pub const GWLP_WNDPROC: i32 = -4;

pub const SM_CXSCREEN: i32 = 0;

pub const SM_CYSCREEN: i32 = 1;

pub const IDC_ARROW: usize = 32512;

pub const IDC_HAND: usize = 32649;

pub const IDI_APPLICATION: usize = 32512;

pub const LOGPIXELSX: i32 = 88;


pub const EM_SETSEL: u32 = 0x00B1;

pub const EM_SETMARGINS: u32 = 0x00D3;

pub const EM_SETLIMITTEXT: u32 = 0x00C5;

pub const EC_LEFTMARGIN: usize = 0x0001;

pub const EC_RIGHTMARGIN: usize = 0x0002;

// GDI

pub const TRANSPARENT: i32 = 1;

pub const PS_SOLID: i32 = 0;

pub const DT_TOP: u32 = 0x0000;
pub const DT_LEFT: u32 = 0x0000;

pub const DT_CENTER: u32 = 0x0001;

pub const DT_RIGHT: u32 = 0x0002;

pub const DT_VCENTER: u32 = 0x0004;
pub const DT_BOTTOM: u32 = 0x0008;

pub const DT_WORDBREAK: u32 = 0x0010;

pub const DT_EDITCONTROL: u32 = 0x2000;

pub const DT_CALCRECT: u32 = 0x0400;

pub const DT_SINGLELINE: u32 = 0x0020;

pub const DT_NOPREFIX: u32 = 0x0800;

pub const DT_END_ELLIPSIS: u32 = 0x8000;

pub const DT_PATH_ELLIPSIS: u32 = 0x4000;

// 文件属性

pub const INVALID_FILE_ATTRS: u32 = 0xFFFF_FFFF;

pub const FILE_ATTR_READONLY: u32 = 0x1;

pub const FILE_ATTR_HIDDEN: u32 = 0x2;

pub const FILE_ATTR_SYSTEM: u32 = 0x4;

pub const FILE_ATTR_DIRECTORY: u32 = 0x10;

pub const FILE_ATTR_NORMAL: u32 = 0x80;

