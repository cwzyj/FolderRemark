use crate::backup::{build_plan, format_notes_csv, format_notes_json, format_notes_md, parse_backup_any, pick_open_backup, pick_save_file, ImportPlan, NoteRecord};
use crate::ini::get_folder_note;
use crate::noteindex::{epoch_secs_now, index_notes_snapshot, known_paths_snapshot, note_path_key, NoteItem};
use crate::util::fmt_epoch_utc8;
use crate::win32::HWND;

pub fn collect_export_records() -> Vec<NoteRecord> {
    let mut items = (*index_notes_snapshot()).clone();
    if items.is_empty() {
        // 索引尚未建立时直接从已知路径补读一次（不弹窗、不扫盘大范围）
        let paths = known_paths_snapshot();
        for p in paths {
            let n = get_folder_note(&p);
            if !n.trim().is_empty() {
                items.push(NoteItem { path: p, note: n });
            }
        }
    }
    items.sort_by_key(|it| note_path_key(&it.path));
    items.into_iter().map(|it| NoteRecord { path: it.path, note: it.note }).collect()
}

/// kind: 0=JSON, 1=CSV, 2=Markdown；返回导出的记录条数
pub fn export_notes_file(owner: HWND, kind: u8) -> Result<usize, String> {
    let records = collect_export_records();
    if records.is_empty() {
        return Err("当前还没有备注记录可导出，请先点「刷新 / 扫描」或先给文件夹添加备注。".to_string());
    }
    let stamp = {
        let (y, m, d, h, mi) = local_ymdhm_now();
        format!("{:04}{:02}{:02}_{:02}{:02}", y, m, d, h, mi)
    };
    let (ext, filter, name) = match kind {
        1 => ("csv", "CSV 表格 (*.csv)\0*.csv\0\0", format!("FolderRemark备份_{}.csv", stamp)),
        2 => ("md", "Markdown 文档 (*.md)\0*.md\0\0", format!("FolderRemark备份_{}.md", stamp)),
        _ => ("json", "JSON 备份 (*.json)\0*.json\0\0", format!("FolderRemark备份_{}.json", stamp)),
    };
    let path = match pick_save_file(owner, ext, filter, "导出备注备份到…", &name) {
        Some(p) => p,
        None => return Ok(0), // 用户取消另存为
    };
    let content = match kind {
        1 => format_notes_csv(&records),
        2 => format_notes_md(&records),
        _ => format_notes_json(&records),
    };
    // CSV / Markdown 带 UTF-8 BOM 以便 Excel / 记事本直接识别中文；JSON 保持标准无 BOM UTF-8
    std::fs::write(&path, content.as_bytes()).map_err(|e| format!("导出写入失败：{}", e))?;
    Ok(records.len())
}

pub fn local_ymdhm_now() -> (u32, u32, u32, u32, u32) {
    // 使用已有的本地格式化函数或系统时间近似（只用于文件名）
    let s = fmt_epoch_utc8(epoch_secs_now() as i64);
    // fmt_epoch_utc8 输出形如 2026-12-23 20:30:05 或类似格式，直接提取数字
    let digits: Vec<u32> = s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse::<u32>().ok()).collect();
    if digits.len() >= 5 {
        (digits[0], digits[1], digits[2], digits[3], digits[4])
    } else {
        (2026, 12, 23, 12, 0)
    }
}

/// 选择备份文件并生成差异预览计划：Ok(None) 表示用户取消选择；Ok(Some(plan)) 交给预览面板确认后再写入。
pub fn begin_import(owner: HWND) -> Result<Option<ImportPlan>, String> {
    let path = match pick_open_backup(owner) {
        Some(p) => p,
        None => return Ok(None),
    };
    let bytes = std::fs::read(&path).map_err(|e| format!("读取备份文件失败：{}", e))?;
    let (records, fmt) = parse_backup_any(&bytes)?;
    if records.is_empty() {
        return Err("备份文件里没有可导入的非空备注记录。".to_string());
    }
    let source = std::path::Path::new(&path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.clone());
    Ok(Some(build_plan(fmt, &records, source)))
}
