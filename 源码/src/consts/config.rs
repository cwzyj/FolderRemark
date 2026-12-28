use crate::ui_types::Page;
use crate::win32::GUID;

pub const GWLP_USERDATA: i32 = -21;

// 托盘 / DWM

pub const NIM_ADD: u32 = 0;

pub const NIM_MODIFY: u32 = 1;

pub const NIM_DELETE: u32 = 2;

pub const NIF_MESSAGE: u32 = 1;

pub const NIF_ICON: u32 = 2;

pub const NIF_TIP: u32 = 4;

pub const TPM_RIGHTBUTTON: u32 = 2;

pub const TPM_RETURNCMD: u32 = 0x0100;

pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;

pub const DWMWCP_ROUND: u32 = 2;

/// 禁止 DWM 裁剪窗口圆角：Acrylic 画布整窗满覆盖时，DWM 圆角会把窗口背后的亮色桌面/窗口
/// 露成白色三角楔形，在深色玻璃上像抠图毛边；关闭后由本窗满覆盖画布与 1px 内描边定义轮廓。
pub const DWMWCP_DONOTROUND: u32 = 1;

/// Win11 窗口边框颜色属性；DWMWA_COLOR_NONE 表示不画 DWM 边框（自定义无边框窗口用）
pub const DWMWA_BORDER_COLOR: u32 = 34;

pub const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;

/// DWM 任务栏缩略图属性。运行时显式写入 0，保留系统正常的缩略图与 Peek 链路。
/// 数值是 11，不是早期误用的 6（6 是 NONCLIENT_RTL_LAYOUT）。
pub const DWMWA_DISALLOW_PEEK: u32 = 11;
pub const DWMWA_EXCLUDED_FROM_PEEK: u32 = 12;

pub const WM_NCPAINT: u32 = 0x0085;

pub const WM_NCACTIVATE: u32 = 0x0086;

pub const TRAY_CMD_OPEN: usize = 1;

pub const TRAY_CMD_EXIT: usize = 2;



pub const CTX_PKGS_KEY: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages";

pub const CTX_PKG_PREFIX: &str = "FolderRemark.ContextMenu_";

pub const CTX_PREF_BASE_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\ContextMenu\\Preferences";

pub const CTX_PREF_EXT_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\ContextMenu\\Preferences\\extensions";

pub const REG_VALUE_CTX_PFN: &str = "CtxMenuPfn";

/// 提权实例：按证书指纹从本机存储删掉本程序的签名证书（不清其它证书）
pub const PS_CTX_REMOVE_CERT: &str = r#"$base=$env:FR_CTX_BASE; if ($base) { $cer=Join-Path $base 'ContextMenu\FolderRemark.cer'; if (Test-Path $cer) { $c=New-Object System.Security.Cryptography.X509Certificates.X509Certificate2($cer); $tp=$c.Thumbprint; foreach($n in @('Root','TrustedPeople')){ $s=New-Object System.Security.Cryptography.X509Certificates.X509Store($n,'LocalMachine'); $s.Open('ReadWrite'); try { $rm=@(); foreach($x in $s.Certificates){ if($x.Thumbprint -eq $tp){ $rm+=$x } }; foreach($x in $rm){ $s.Remove($x) } } finally { $s.Close() } } } }"#;

pub const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub const EXPLORER_ADV_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

pub const SETTINGS_SUBKEY: &str = r"Software\FolderRemark";


pub const REG_VALUE_SHOW_INFOTIP: &str = "ShowInfoTip";

pub const REG_VALUE_INFOTIP_BEFORE_HINT: &str = "InfoTipBeforeHint";

pub const REG_VALUE_CLOSE_AFTER_SAVE: &str = "CloseAfterSave";

pub const REG_VALUE_HOVER_DELAY: &str = "HoverDelayMs";

pub const HOVER_DELAY_DEFAULT: u32 = 100;

pub const HOVER_DELAY_MIN: u32 = 40;

pub const HOVER_DELAY_MAX: u32 = 1000;

/// 精调步长 = 最小刻度（1ms）：上方 −/+ 逐毫秒微调，粗调交给步进器下方的可拖动量程滑轨
pub const HOVER_DELAY_STEP: u32 = 1;

pub const REG_VALUE_GLASS_OPACITY: &str = "GlassOpacity";

/// 毛玻璃不透明度（百分比）：默认 60 与原视觉一致，数值越高越厚越深，越低越通透
pub const GLASS_OPACITY_DEFAULT: u32 = 60;

pub const GLASS_OPACITY_MIN: u32 = 25;

pub const GLASS_OPACITY_MAX: u32 = 95;

/// 精调步长 = 最小刻度（1%）：上方 −/+ 逐 1% 微调，粗调交给步进器下方可拖动的量程滑轨
pub const GLASS_OPACITY_STEP: u32 = 1;

pub const HINT_PLUGIN_NAME: &str = "ExplorerNoteHint";

pub const REG_VALUE_NOTE_CARD: &str = "NoteCardOn";

pub const PLUGINS_SUBKEY_ROOT: &str = r"Software\FolderRemark\Plugins";

pub const SC_VALUE_SAVE: &str = "ShortcutSave";

pub const SC_VALUE_CANCEL: &str = "ShortcutCancel";

pub const SC_VALUE_DELETE: &str = "ShortcutDelete";

pub const GUID_NULL: GUID = GUID { d1: 0, d2: 0, d3: 0, d4: [0; 8] };

pub const CLSID_SHELL_APP: GUID = GUID { d1: 0x13709620, d2: 0xC279, d3: 0x11CE, d4: [0xA4, 0x9E, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00] };

pub const CLSID_CUIAUTOMATION: GUID = GUID { d1: 0xFF48DBA4, d2: 0x60EF, d3: 0x4201, d4: [0xAA, 0x87, 0x54, 0x10, 0x3E, 0xEF, 0x59, 0x4E] };

pub const IID_IDISPATCH: GUID = GUID { d1: 0x00020400, d2: 0, d3: 0, d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };

pub const IID_IUIAUTOMATION: GUID = GUID { d1: 0x30CBE57D, d2: 0xD9D0, d3: 0x452A, d4: [0xAB, 0x13, 0x7A, 0xC5, 0xAC, 0x48, 0x25, 0xEE] };

pub const PAGES: [Page; 6] = [Page::Overview, Page::General, Page::Appearance, Page::Shortcuts, Page::Startup, Page::Mcp];

pub const APP_ICON_ID: usize = 1;

pub const IMAGE_ICON: u32 = 1;

pub const LR_SHARED: u32 = 0x0000_8000;

pub const SM_CXICON_APP: i32 = 11;

pub const SM_CYICON_APP: i32 = 12;

pub const SM_CXSMICON_APP: i32 = 49;

pub const SM_CYSMICON_APP: i32 = 50;


