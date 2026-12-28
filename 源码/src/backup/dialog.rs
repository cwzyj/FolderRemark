use crate::win32::{GetOpenFileNameW, GetSaveFileNameW, HWND, OPENFILENAMEW, wide};

// =========================================================================
// 3. 文件对话框与导入导出动作（仅写用户指定位置的备份文件与用户主动确认的目标 desktop.ini）
// =========================================================================

pub fn pick_save_file(owner: HWND, ext: &str, filter_spec: &str, title: &str, default_name: &str) -> Option<String> {
    let mut buf: Vec<u16> = vec![0u16; 1024];
    let init = wide(default_name);
    for (i, u) in init.iter().take(buf.len() - 1).enumerate() {
        buf[i] = *u;
    }
    let filter = wide(filter_spec);
    let wext = wide(ext);
    let wtitle = wide(title);
    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.l_struct_size = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwnd_owner = owner;
        ofn.lpstr_filter = filter.as_ptr();
        ofn.n_filter_index = 1;
        ofn.lpstr_file = buf.as_mut_ptr();
        ofn.n_max_file = buf.len() as u32;
        ofn.lpstr_title = wtitle.as_ptr();
        ofn.lpstr_def_ext = wext.as_ptr();
        ofn.flags = 0x0002 | 0x0800 | 0x0008 | 0x0004; // OVERWRITEPROMPT | PATHMUSTEXIST | NOCHANGEDIR | HIDEREADONLY
        if GetSaveFileNameW(&mut ofn) == 0 {
            return None;
        }
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if end == 0 { None } else { Some(String::from_utf16_lossy(&buf[..end])) }
}

pub fn pick_open_backup(owner: HWND) -> Option<String> {
    let mut buf: Vec<u16> = vec![0u16; 1024];
    let filter = wide("备注备份 (*.json;*.csv;*.md)\0*.json;*.csv;*.md\0所有文件 (*.*)\0*.*\0");
    let title = wide("选择要导入的备注备份文件");
    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.l_struct_size = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwnd_owner = owner;
        ofn.lpstr_filter = filter.as_ptr();
        ofn.n_filter_index = 1;
        ofn.lpstr_file = buf.as_mut_ptr();
        ofn.n_max_file = buf.len() as u32;
        ofn.lpstr_title = title.as_ptr();
        ofn.flags = 0x1000 | 0x0800 | 0x0008 | 0x0004; // FILEMUSTEXIST | PATHMUSTEXIST | NOCHANGEDIR | HIDEREADONLY
        if GetOpenFileNameW(&mut ofn) == 0 {
            return None;
        }
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if end == 0 { None } else { Some(String::from_utf16_lossy(&buf[..end])) }
}

