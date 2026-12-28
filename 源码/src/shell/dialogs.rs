use core::ptr::null_mut;
use crate::win32::{BROWSEINFOW, CoInitializeEx, CoTaskMemFree, CoUninitialize, GetOpenFileNameW, HWND, OPENFILENAMEW, SHBrowseForFolderW, SHGetPathFromIDListW, wide};

/// 系统「打开文件」对话框：选单个插件文件（.py / .exe）
pub fn pick_plugin_file(owner: HWND) -> Option<String> {
    let mut buf: Vec<u16> = vec![0; 1024];
    let filter = wide("插件文件 (*.py;*.exe)\0*.py;*.exe\0所有文件 (*.*)\0*.*\0");
    let title = wide("选择要导入的插件文件");
    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.l_struct_size = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwnd_owner = owner;
        ofn.lpstr_filter = filter.as_ptr();
        ofn.n_filter_index = 1;
        ofn.lpstr_file = buf.as_mut_ptr();
        ofn.n_max_file = buf.len() as u32;
        ofn.lpstr_title = title.as_ptr();
        ofn.flags = 0x0008_0000 | 0x0000_1000 | 0x0000_0800 | 0x8 | 0x4;
        if GetOpenFileNameW(&mut ofn) == 0 {
            return None;
        }
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if end == 0 { None } else { Some(String::from_utf16_lossy(&buf[..end])) }
}

/// 系统「浏览文件夹」对话框：选插件文件夹
pub fn pick_plugin_folder(owner: HWND) -> Option<String> {
    let title = wide("选择插件文件夹（内含与文件夹同名的 .py/.exe，或只有一个 .py/.exe）");
    let mut display = vec![0u16; 260];
    unsafe {
        let hr = CoInitializeEx(null_mut(), 0x2 /*COINIT_APARTMENTTHREADED*/);
        let mut bi: BROWSEINFOW = std::mem::zeroed();
        bi.hwnd_owner = owner;
        bi.psz_display_name = display.as_mut_ptr();
        bi.lpsz_title = title.as_ptr();
        bi.ul_flags = 0x0001 | 0x0040; // BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE
        let pidl = SHBrowseForFolderW(&mut bi);
        let mut out: Option<String> = None;
        if !pidl.is_null() {
            let mut path = [0u16; 260];
            if SHGetPathFromIDListW(pidl, path.as_mut_ptr()) != 0 {
                let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
                out = Some(String::from_utf16_lossy(&path[..end]));
            }
            CoTaskMemFree(pidl);
        }
        if hr >= 0 {
            CoUninitialize();
        }
        out
    }
}




pub fn pick_folder_dialog(owner: HWND, title_text: &str) -> Option<String> {
    let title = wide(title_text);
    let mut display = vec![0u16; 260];
    unsafe {
        let hr = CoInitializeEx(null_mut(), 0x2 /*COINIT_APARTMENTTHREADED*/);
        let mut bi: BROWSEINFOW = std::mem::zeroed();
        bi.hwnd_owner = owner;
        bi.psz_display_name = display.as_mut_ptr();
        bi.lpsz_title = title.as_ptr();
        bi.ul_flags = 0x0001 | 0x0040;
        let pidl = SHBrowseForFolderW(&mut bi);
        let mut out: Option<String> = None;
        if !pidl.is_null() {
            let mut path = [0u16; 260];
            if SHGetPathFromIDListW(pidl, path.as_mut_ptr()) != 0 {
                let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
                out = Some(String::from_utf16_lossy(&path[..end]));
            }
            CoTaskMemFree(pidl);
        }
        if hr >= 0 { CoUninitialize(); }
        out
    }
}
