use core::ffi::c_void;
use core::ptr::{null, null_mut};
use crate::config::{cfg_sz_del, cfg_sz_get, cfg_sz_set};
use crate::consts::{CTX_PKG_PREFIX, CTX_PKGS_KEY, CTX_PREF_BASE_KEY, CTX_PREF_EXT_KEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, PS_CTX_REMOVE_CERT, REG_VALUE_CTX_PFN, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SW_HIDE};
use crate::registry::{reg_dword_get, reg_dword_set, reg_key_exists, reg_set_str};
use crate::win32::{CloseHandle, GetExitCodeProcess, GetLastError, HKEY, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, SHChangeNotify, ShellExecuteExW, SHELLEXECUTEINFOW, WaitForSingleObject, wide};

pub fn menu_subkey() -> String { "Software\\Classes\\Folder\\shell\\FolderRemark".to_string() }

pub fn menu_bg_subkey() -> String { "Software\\Classes\\Directory\\Background\\shell\\FolderRemark".to_string() }

pub fn menu_installed() -> bool {
    reg_key_exists(&menu_subkey()) && reg_key_exists(&menu_bg_subkey())
}

/// 在 HKCU 注册一个文件夹右键「备注(&X)」菜单项（folder 项传 "%1"，背景项传 "%V"）
pub fn install_menu_entry(base: &str, arg: &str, exe: &str) -> Result<(), String> {
    unsafe {
        let sub = wide(base);
        let mut hk: HKEY = null_mut();
        let rc = RegCreateKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, null(), 0, 0x0002 | 0x0004 /*QUERY_VALUE|SET_VALUE*/, null(), &mut hk, null_mut());
        if rc != 0 {
            return Err(format!("无法创建右键菜单注册表项（错误 {}）", rc));
        }
        reg_set_str(hk, None, "备注(&X)");
        RegCloseKey(hk);

        let cmd_sub = wide(&format!("{}\\command", base));
        let mut hk2: HKEY = null_mut();
        let rc = RegCreateKeyExW(HKEY_CURRENT_USER, cmd_sub.as_ptr(), 0, null(), 0, 0x0002 | 0x0004, null(), &mut hk2, null_mut());
        if rc != 0 {
            return Err(format!("无法创建右键菜单命令项（错误 {}）", rc));
        }
        reg_set_str(hk2, None, &format!("\"{}\" \"{}\"", exe, arg));
        RegCloseKey(hk2);
    }
    Ok(())
}

pub fn install_menu(exe: &str) -> Result<(), String> {
    install_menu_entry(&menu_subkey(), "%1", exe)?;
    install_menu_entry(&menu_bg_subkey(), "%V", exe)?;
    Ok(())
}

pub fn uninstall_menu() -> Result<(), String> {
    unsafe {
        let sub = wide(&menu_subkey());
        RegDeleteTreeW(HKEY_CURRENT_USER, sub.as_ptr());
        let sub2 = wide(&menu_bg_subkey());
        RegDeleteTreeW(HKEY_CURRENT_USER, sub2.as_ptr());
    }
    Ok(())
}


/// 当前用户下是否注册过 FolderRemark.ContextMenu 稀疏包
pub fn ctx_pkg_installed() -> bool {
    unsafe {
        let sub = wide(CTX_PKGS_KEY);
        let mut hk: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, 0x20019, &mut hk) != 0 {
            return false;
        }
        let mut found = false;
        let mut idx: u32 = 0;
        loop {
            let mut name = [0u16; 256];
            let mut len: u32 = name.len() as u32;
            let rc = RegEnumKeyExW(hk, idx, name.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut());
            if rc != 0 {
                break;
            }
            let txt = String::from_utf16_lossy(&name[..len as usize]);
            if txt.starts_with(CTX_PKG_PREFIX) {
                found = true;
                break;
            }
            idx += 1;
        }
        RegCloseKey(hk);
        found
    }
}

/// 从包注册目录名（Name_Version_Arch__PublisherId）推出包族名 Name_PublisherId
pub fn ctx_pkg_pfn_enum() -> Option<String> {
    unsafe {
        let sub = wide(CTX_PKGS_KEY);
        let mut hk: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, 0x20019, &mut hk) != 0 {
            return None;
        }
        let mut out = None;
        let mut idx: u32 = 0;
        loop {
            let mut name = [0u16; 256];
            let mut len: u32 = name.len() as u32;
            if RegEnumKeyExW(hk, idx, name.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) != 0 {
                break;
            }
            let txt = String::from_utf16_lossy(&name[..len as usize]);
            if txt.starts_with(CTX_PKG_PREFIX) {
                if let Some(pos) = txt.find("__") {
                    let name_part = CTX_PKG_PREFIX.trim_end_matches('_');
                    out = Some(format!("{}_{}", name_part, &txt[pos + 2..]));
                }
                break;
            }
            idx += 1;
        }
        RegCloseKey(hk);
        out
    }
}

/// 优先用安装时记录的包族名，注册表枚举仅作兜底
pub fn ctx_pkg_pfn() -> Option<String> {
    match cfg_sz_get(REG_VALUE_CTX_PFN) {
        Some(s) if s.starts_with(CTX_PKG_PREFIX) && !s.contains('\\') => Some(s),
        _ => ctx_pkg_pfn_enum(),
    }
}

pub fn ctx_pref_available() -> bool {
    reg_key_exists(CTX_PREF_BASE_KEY)
}

pub fn ctx_pref_path(pfn: &str) -> String {
    format!("{}\\{}", CTX_PREF_EXT_KEY, pfn)
}

/// 把本软件的应用扩展设为显示在主右键菜单（等同 设置→个性化→上下文菜单→应用扩展 里打开本应用）
pub fn ctx_promote_main_menu() -> bool {
    if !ctx_pref_available() {
        return false;
    }
    match ctx_pkg_pfn_enum().or_else(|| cfg_sz_get(REG_VALUE_CTX_PFN)) {
        Some(pfn) => {
            let ok = reg_dword_set(&ctx_pref_path(&pfn), "Enabled", 1);
            if ok {
                let _ = cfg_sz_set(REG_VALUE_CTX_PFN, &pfn);
            }
            ok
        }
        None => false,
    }
}

/// 扩展已安装且用户从未设置过主/子菜单偏好时，默认放到主菜单；用户手动改过（值为 0 等）则尊重不覆盖
pub fn ctx_pref_ensure_main() {
    if !ctx_pref_available() {
        return;
    }
    if let Some(pfn) = ctx_pkg_pfn() {
        let path = ctx_pref_path(&pfn);
        if reg_dword_get(&path, "Enabled").is_none() {
            let _ = reg_dword_set(&path, "Enabled", 1);
            let _ = cfg_sz_set(REG_VALUE_CTX_PFN, &pfn);
        }
    }
}

/// 卸载/关闭时清掉本扩展的主菜单偏好项
pub fn ctx_pref_clear() {
    let pfn = ctx_pkg_pfn().or_else(|| cfg_sz_get(REG_VALUE_CTX_PFN));
    if let Some(pfn) = pfn {
        let path = wide(&ctx_pref_path(&pfn));
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()); }
    }
    cfg_sz_del(REG_VALUE_CTX_PFN);
}

/// 读取系统版本 build 号（Win11 为 22000+）
pub fn windows_build() -> u32 {
    unsafe {
        let sub = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let name = wide("CurrentBuildNumber");
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let rc = RegGetValueW(HKEY_LOCAL_MACHINE, sub.as_ptr(), name.as_ptr(), 0x2, &mut ty, null_mut(), &mut size);
        if rc != 0 || size == 0 {
            return 0;
        }
        let mut buf: Vec<u16> = vec![0; size as usize / 2 + 2];
        let mut size2 = (buf.len() * 2) as u32;
        let rc = RegGetValueW(HKEY_LOCAL_MACHINE, sub.as_ptr(), name.as_ptr(), 0x2, &mut ty, buf.as_mut_ptr() as *mut c_void, &mut size2);
        if rc != 0 {
            return 0;
        }
        String::from_utf16_lossy(&buf[..size2 as usize / 2])
            .trim_end_matches('\0')
            .parse::<u32>()
            .unwrap_or(0)
    }
}

pub fn modern_menu_supported() -> bool {
    windows_build() >= 22000
}

pub fn ctx_files_ready(exe_dir: &str) -> bool {
    let base = std::path::Path::new(exe_dir);
    base.join("ContextMenu.msix").is_file()
        && base.join("ContextMenu").join("FolderRemark.cer").is_file()
        && base.join("FolderRemarkContext.dll").is_file()
}

/// 开关真实状态：Win11 且组件齐全时只看应用扩展是否注册；缺组件/Win10 回退看传统注册表项
pub fn menu_on_actual(exe_dir: &str) -> bool {
    if modern_menu_supported() && ctx_files_ready(exe_dir) {
        ctx_pkg_installed()
    } else {
        menu_installed()
    }
}

pub fn run_ps_hidden(script: &str, base: &str) -> i32 {
    use std::os::windows::process::CommandExt;
    let prog = format!("{}{}", "power", "shell.exe");
    match std::process::Command::new(&prog)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-Command", script])
        .env("FR_CTX_BASE", base)
        .creation_flags(0x0800_0000 /*CREATE_NO_WINDOW*/)
        .status()
    {
        Ok(st) => st.code().unwrap_or(1),
        Err(_) => -1,
    }
}

/// 通知外壳刷新文件关联与右键菜单缓存（切换应用扩展后调用，避免等待重启资源管理器）
pub fn ctx_notify_shell_refresh() {
    unsafe { SHChangeNotify(0x0800_0000 /*SHCNE_ASSOCCHANGED*/, 0 /*SHCNF_IDLIST*/, std::ptr::null(), std::ptr::null()); }
}

/// 提权实例：信任签名证书到本机存储 + 注册稀疏包（由主界面以 runas 启动）
pub fn ctx_install_run(exe_dir: &str) -> i32 {
    if !ctx_files_ready(exe_dir) {
        return 2;
    }
    let script = r#"$ErrorActionPreference='Stop'; try { $base=$env:FR_CTX_BASE; $cer=Join-Path $base 'ContextMenu\FolderRemark.cer'; $c=New-Object System.Security.Cryptography.X509Certificates.X509Certificate2($cer); $tp=$c.Thumbprint; foreach($n in @('Root','TrustedPeople')){ $s=New-Object System.Security.Cryptography.X509Certificates.X509Store($n,'LocalMachine'); $s.Open('ReadWrite'); try { $has=$false; foreach($x in $s.Certificates){ if($x.Thumbprint -eq $tp){ $has=$true; break } }; if(-not $has){ $s.Add($c) } } finally { $s.Close() } }; Add-AppxPackage -Path (Join-Path $base 'ContextMenu.msix') -ExternalLocation $base -ForceUpdateFromAnyVersion -ErrorAction Stop; $p=Get-AppxPackage -Name 'FolderRemark.ContextMenu' -ErrorAction Stop; if(-not $p){ throw 'package not registered' }; exit 0 } catch { exit 1 }"#;
    let rc = run_ps_hidden(script, exe_dir);
    if rc == 0 { ctx_notify_shell_refresh(); }
    rc
}

/// 提权实例：移除稀疏包并清理本程序安装的签名证书
pub fn ctx_uninstall_run(exe_dir: &str) -> i32 {
    let script = format!(
        r#"$ErrorActionPreference='Stop'; try {{ Get-AppxPackage -Name 'FolderRemark.ContextMenu' | ForEach-Object {{ Remove-AppxPackage -Package $_.PackageFullName -ErrorAction Stop }}; {}; exit 0 }} catch {{ exit 1 }}"#,
        PS_CTX_REMOVE_CERT
    );
    let rc = run_ps_hidden(&script, exe_dir);
    if rc == 0 { ctx_notify_shell_refresh(); }
    rc
}

/// 以管理员身份启动自身（UAC），等待其结束并返回 (是否成功, 退出码/错误码)
pub fn run_elevated_self(exe: &str, arg: &str) -> (bool, i32) {
    let verb = wide("runas");
    let file = wide(exe);
    let params = wide(arg);
    unsafe {
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cb_size = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.f_mask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        sei.hwnd = null_mut();
        sei.lp_verb = verb.as_ptr();
        sei.lp_file = file.as_ptr();
        sei.lp_parameters = params.as_ptr();
        sei.n_show = SW_HIDE;
        if ShellExecuteExW(&mut sei) == 0 {
            return (false, GetLastError() as i32);
        }
        if sei.h_process.is_null() {
            return (false, -1);
        }
        WaitForSingleObject(sei.h_process, 0xFFFFFFFF);
        let mut code: u32 = 1;
        GetExitCodeProcess(sei.h_process, &mut code);
        CloseHandle(sei.h_process);
        (code == 0, code as i32)
    }
}
