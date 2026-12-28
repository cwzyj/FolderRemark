use core::ffi::c_void;
use core::ptr::null;
use crate::consts::{FILE_ATTR_DIRECTORY, FILE_ATTR_HIDDEN, FILE_ATTR_NORMAL, FILE_ATTR_READONLY, FILE_ATTR_SYSTEM, INVALID_FILE_ATTRS, MAX_NOTE_CHARS};
use crate::ini::{encode_ini, ini_path, parse_note, read_ini, update_infotip};
use crate::win32::{DeleteFileW, GetFileAttributesW, SetFileAttributesW, SHChangeNotify, wide};

/// 清理某目录可能残留的 `desktop.ini.frtmp`（崩溃/断电留下的临时文件），返回是否删除了文件。
pub fn cleanup_ini_tmp(dir: &str) -> bool {
    let tmp = format!("{}.frtmp", ini_path(dir));
    let wtmp = wide(&tmp);
    unsafe { DeleteFileW(wtmp.as_ptr()) != 0 }
}

pub fn notify_shell(dir: &str) {
    unsafe {
        let w = wide(dir);
        // SHCNE_UPDATEITEM = 0x2000, SHCNF_PATHW = 0x0005, SHCNF_FLUSH = 0x1000
        SHChangeNotify(0x2000, 0x0005 | 0x1000, w.as_ptr() as *const c_void, null());
        // 顺便通知父目录刷新
        let trimmed = dir.trim_end_matches('\\');
        if let Some(pos) = trimmed.rfind('\\') {
            let parent = if pos <= 2 { &trimmed[..pos + 1] } else { &trimmed[..pos] };
            let pw = wide(parent);
            SHChangeNotify(0x1000, 0x0005 | 0x1000, pw.as_ptr() as *const c_void, null()); // SHCNE_UPDATEDIR
        }
    }
}

pub fn sanitize_note(note: &str) -> String {
    let single: String = note.chars().map(|c| if c == '\r' || c == '\n' || c == '\t' { ' ' } else { c }).collect();
    let collapsed = single.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.trim().to_string()
}

pub fn dir_is_valid(dir: &str) -> bool {
    let w = wide(dir);
    unsafe {
        let a = GetFileAttributesW(w.as_ptr());
        a != INVALID_FILE_ATTRS && (a & FILE_ATTR_DIRECTORY) != 0
    }
}

/// 备注写入结果：desktop.ini 已原子替换成功后，若只是后续属性位（隐藏/系统/文件夹只读）设置失败，
/// 返回 `Ok(warning)` 而不是 `Err`，避免上层误判为未写入而清掉 pending 事务与撤销历史。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteWriteOutcome {
    pub warning: Option<String>,
}

/// 写入备注（note 为空等同于删除）
/// 写文件走同目录临时文件 + 原子替换，保留 desktop.ini 原有属性（只叠隐藏/系统）；
/// 删除后在 desktop.ini 已无其他内容时撤掉本程序为显示备注加的文件夹只读位；检查所有属性/删除返回值。
pub fn set_folder_note(dir: &str, note: &str) -> Result<NoteWriteOutcome, String> {
    let dir = dir.trim_matches('"').trim().trim_end_matches('\\').to_string();
    let dir = if dir.len() == 2 && dir.ends_with(':') { format!("{}\\", dir) } else { dir };
    if !dir_is_valid(&dir) {
        return Err(format!("文件夹不存在或不是目录：\n{}", dir));
    }
    let note = sanitize_note(note);
    if note.chars().count() > MAX_NOTE_CHARS {
        return Err(format!("备注太长：{} 字（上限 {} 字）", note.chars().count(), MAX_NOTE_CHARS));
    }
    let existing = read_ini(&dir).unwrap_or_default();
    let new_content = update_infotip(&existing, if note.is_empty() { None } else { Some(&note) });
    let ini = ini_path(&dir);
    let wini = wide(&ini);
    let wdir = wide(&dir);
    let mut warnings: Vec<String> = Vec::new();
    unsafe {
        match new_content {
            Some(content) => {
                let old_attrs = GetFileAttributesW(wini.as_ptr());
                let had_old = old_attrs != INVALID_FILE_ATTRS;
                // 保留原文件属性（压缩/加密/稀疏等），只去掉 NORMAL/DIRECTORY 并叠加隐藏+系统
                let base_attrs = if had_old { old_attrs & !FILE_ATTR_DIRECTORY } else { 0 };
                let target_attrs = (base_attrs & !FILE_ATTR_NORMAL) | FILE_ATTR_HIDDEN | FILE_ATTR_SYSTEM;
                let tmp = format!("{}.frtmp", ini);
                let wtmp = wide(&tmp);
                // 清理上次异常残留的临时文件（忽略失败）
                let _ = DeleteFileW(wtmp.as_ptr());
                let bytes = encode_ini(&content);
                if let Err(e) = std::fs::write(&tmp, &bytes) {
                    let _ = DeleteFileW(wtmp.as_ptr());
                    return Err(format!("写入 desktop.ini 失败：{}", e));
                }
                if SetFileAttributesW(wtmp.as_ptr(), target_attrs) == 0 {
                    let err = std::io::Error::last_os_error();
                    let _ = DeleteFileW(wtmp.as_ptr());
                    return Err(format!("设置 desktop.ini 属性失败：{}", err));
                }
                // 旧文件若是只读，先临时去掉只读位，否则无法替换
                if had_old && (old_attrs & FILE_ATTR_READONLY) != 0 {
                    let _ = SetFileAttributesW(wini.as_ptr(), base_attrs & !FILE_ATTR_READONLY);
                }
                if let Err(e) = std::fs::rename(&tmp, &ini) {
                    let _ = DeleteFileW(wtmp.as_ptr());
                    if had_old && (old_attrs & FILE_ATTR_READONLY) != 0 {
                        let _ = SetFileAttributesW(wini.as_ptr(), base_attrs);
                    }
                    return Err(format!("替换 desktop.ini 失败：{}", e));
                }
                // 以下均为“文件已提交后”的属性收尾：失败只降级为警告，不能回滚成 Err 让上层误判未写入
                if SetFileAttributesW(wini.as_ptr(), target_attrs) == 0 {
                    warnings.push(format!("设置 desktop.ini 属性失败：{}", std::io::Error::last_os_error()));
                }
                // 文件夹需要只读属性，Explorer 才认这个自定义信息
                let da = GetFileAttributesW(wdir.as_ptr());
                if da != INVALID_FILE_ATTRS && (da & FILE_ATTR_READONLY) == 0
                    && SetFileAttributesW(wdir.as_ptr(), da | FILE_ATTR_READONLY) == 0 {
                        warnings.push(format!("设置文件夹属性失败：{}", std::io::Error::last_os_error()));
                    }
            }
            None => {
                let a = GetFileAttributesW(wini.as_ptr());
                if a != INVALID_FILE_ATTRS {
                    let cleared = (a & !(FILE_ATTR_HIDDEN | FILE_ATTR_SYSTEM | FILE_ATTR_READONLY | FILE_ATTR_DIRECTORY)) | FILE_ATTR_NORMAL;
                    let _ = SetFileAttributesW(wini.as_ptr(), cleared);
                    if DeleteFileW(wini.as_ptr()) == 0 {
                        let err = std::io::Error::last_os_error();
                        if err.raw_os_error() != Some(2 /*ERROR_FILE_NOT_FOUND*/) {
                            let _ = SetFileAttributesW(wini.as_ptr(), a & !FILE_ATTR_DIRECTORY);
                            return Err(format!("删除 desktop.ini 失败：{}", err));
                        }
                    } else {
                        // desktop.ini 已整个删除（无其他内容）：撤掉文件夹只读位；失败只警告
                        let da = GetFileAttributesW(wdir.as_ptr());
                        if da != INVALID_FILE_ATTRS && (da & FILE_ATTR_READONLY) != 0
                            && SetFileAttributesW(wdir.as_ptr(), da & !FILE_ATTR_READONLY) == 0 {
                                warnings.push(format!("备注已删除，但恢复文件夹属性失败：{}", std::io::Error::last_os_error()));
                            }
                    }
                }
            }
        }
        notify_shell(&dir);
    }
    Ok(NoteWriteOutcome { warning: if warnings.is_empty() { None } else { Some(warnings.join("；")) } })
}

pub fn delete_folder_note(dir: &str) -> Result<(), String> {
    set_folder_note(dir, "").map(|_| ())
}

/// 判断是否为 Windows 系统自带的 InfoTip 资源引用（如 @%SystemRoot%\system32\shell32.dll,-21798）
pub fn is_system_infotip_ref(s: &str) -> bool {
    let t = s.trim();
    t.starts_with('@') && t.to_ascii_lowercase().contains(".dll")
}

pub fn get_folder_note(dir: &str) -> String {
    read_ini(dir).map(|s| {
        let n = parse_note(&s);
        if is_system_infotip_ref(&n) { String::new() } else { n }
    }).unwrap_or_default()
}


