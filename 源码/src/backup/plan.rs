//! 导入备份的差异预检与执行：先只读分类（新增 / 覆盖 / 无变化 / 跳过），用户确认后再批量写入并记入撤销批次。

use crate::backup::NoteRecord;
use crate::ini::{dir_is_valid, get_folder_note};
use crate::noteindex::{next_undo_batch, note_apply, refresh_note_index_async, SRC_IMPORT};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportAction { Create, Overwrite, Unchanged, Missing }

#[derive(Clone, Debug)]
pub struct ImportEntry {
    pub path: String,
    pub note: String,
    pub old_note: String,
    pub action: ImportAction,
}

#[derive(Clone, Debug)]
pub struct ImportPlan {
    pub fmt: &'static str,
    pub source: String,
    pub entries: Vec<ImportEntry>,
    pub writable: usize,
    pub create_n: usize,
    pub overwrite_n: usize,
    pub unchanged_n: usize,
    pub missing_n: usize,
}

/// 纯分类：目录不存在→Missing；目标备注为空→Create；与备份相同→Unchanged；否则→Overwrite。
pub fn classify(valid: bool, old_note: &str, new_note: &str) -> ImportAction {
    if !valid { return ImportAction::Missing; }
    if old_note.trim().is_empty() { return ImportAction::Create; }
    if old_note == new_note { return ImportAction::Unchanged; }
    ImportAction::Overwrite
}

pub fn build_plan(fmt: &'static str, records: &[NoteRecord], source: String) -> ImportPlan {
    let mut entries = Vec::with_capacity(records.len());
    let mut create_n = 0usize;
    let mut overwrite_n = 0usize;
    let mut unchanged_n = 0usize;
    let mut missing_n = 0usize;
    for r in records {
        let valid = dir_is_valid(&r.path);
        let old = if valid { get_folder_note(&r.path) } else { String::new() };
        let action = classify(valid, &old, &r.note);
        match action {
            ImportAction::Create => create_n += 1,
            ImportAction::Overwrite => overwrite_n += 1,
            ImportAction::Unchanged => unchanged_n += 1,
            ImportAction::Missing => missing_n += 1,
        }
        entries.push(ImportEntry { path: r.path.clone(), note: r.note.clone(), old_note: old, action });
    }
    ImportPlan {
        fmt, source, entries, writable: create_n + overwrite_n,
        create_n, overwrite_n, unchanged_n, missing_n,
    }
}

/// 确认后执行写入：仅写 Create/Overwrite；无变化与缺目录计入跳过；返回 (成功数, 跳过数, 撤销批次号)。
pub fn execute_plan(plan: &ImportPlan) -> (usize, usize, u32) {
    let batch = next_undo_batch();
    let mut ok = 0usize;
    let mut skip = 0usize;
    for e in &plan.entries {
        if !matches!(e.action, ImportAction::Create | ImportAction::Overwrite) {
            skip += 1;
            continue;
        }
        if dir_is_valid(&e.path) && note_apply(&e.path, &e.note, SRC_IMPORT, batch).is_ok() {
            ok += 1;
        } else {
            skip += 1;
        }
    }
    refresh_note_index_async(0, false);
    (ok, skip, batch)
}