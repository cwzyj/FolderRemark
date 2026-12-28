use crate::backup::{format_notes_csv, format_notes_json, format_notes_md, NoteRecord, parse_backup_any, parse_notes_json, parse_notes_md};
use crate::ini::{decode_ini_bytes, get_folder_note, ini_path, parse_note, set_folder_note, update_infotip};
use crate::noteindex::{decode_pending_apply, encode_pending_apply, epoch_secs_now, MAX_UNDO_ENTRIES, MAX_UNDO_PER_DIR, PendingApply, prune_undo_entries, SRC_IMPORT, SRC_MANUAL, UndoEntry};
use crate::win32::{SetFileAttributesW, wide};

#[test]
fn json_backup_roundtrip_unicode_quotes() {
    let recs = vec![
        NoteRecord { path: "D:\\目录A".into(), note: "带\"引号\"与\\反斜杠 #标签".into() },
        NoteRecord { path: "D:\\B".into(), note: "".into() },
    ];
    let s = format_notes_json(&recs);
    let p = parse_notes_json(&s).expect("json parse ok");
    assert_eq!(p.len(), 1); // 空备注导入时跳过或保留？按解析器规则验证非空保留
    assert_eq!(p[0].path, recs[0].path);
    assert_eq!(p[0].note, recs[0].note);
    let (any_p, kind) = parse_backup_any(s.as_bytes()).expect("auto detect json");
    assert_eq!(kind, "JSON");
    assert_eq!(any_p[0].note, recs[0].note);
}

#[test]
fn csv_backup_roundtrip_commas_quotes_bom() {
    let recs = vec![
        NoteRecord { path: "D:\\A,1".into(), note: "备注含,逗号和\"引号\"".into() },
    ];
    let s = format_notes_csv(&recs);
    let bytes = [b"\xEF\xBB\xBF".as_slice(), s.as_bytes()].concat();
    let (p, kind) = parse_backup_any(&bytes).expect("csv parse");
    assert_eq!(kind, "CSV");
    assert_eq!(p, recs);
}

#[test]
fn md_backup_roundtrip_pipes_backslashes() {
    let recs = vec![NoteRecord { path: "D:\\A\\B".into(), note: "含|竖线与\\路径 #tag".into() }];
    let s = format_notes_md(&recs);
    let p = parse_notes_md(&s).expect("md parse");
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].note, recs[0].note);
}

#[test]
fn ini_nobom_utf16le_and_duplicate_infotip_dedup() {
    // 无 BOM UTF-16LE
    let raw: Vec<u16> = "[.ShellClassInfo]\r\nInfoTip=无BOM备注\r\n".encode_utf16().collect();
    let mut bytes: Vec<u8> = Vec::new();
    for u in &raw { bytes.extend_from_slice(&u.to_le_bytes()); }
    let dec = decode_ini_bytes(&bytes);
    assert_eq!(parse_note(&dec), "无BOM备注");

    // 同节多个 InfoTip 合并为一个并插回首次出现位置
    let multi = "[.ShellClassInfo]\r\nConfirmFileOp=0\r\nInfoTip=旧一\r\nIconResource=foo.dll,0\r\nInfoTip=旧二\r\n[ExtShellFolderViews]\r\nDefault={A}\r\n";
    let out = update_infotip(multi, Some("新备注")).unwrap();
    let ls: Vec<&str> = out.lines().collect();
    assert_eq!(ls.iter().filter(|l| l.starts_with("InfoTip=")).count(), 1);
    assert_eq!(ls[2], "InfoTip=新备注");
    assert!(ls.iter().any(|l| *l == "IconResource=foo.dll,0"));
    assert!(ls.iter().any(|l| *l == "[ExtShellFolderViews]"));
}

#[test]
fn temp_folder_note_roundtrip_isolated() {
    let base = std::env::temp_dir().join(format!("FR_UnitTest_{}_{}", std::process::id(), epoch_secs_now()));
    std::fs::create_dir_all(&base).unwrap();
    let dir_s = base.to_string_lossy().to_string();
    // 模拟外部遗留无 BOM UTF-16LE desktop.ini 与其它节键
    let raw: Vec<u16> = "[.ShellClassInfo]\r\nInfoTip=旧备注\r\nInfoTip=重复键\r\nIconResource=imageres.dll,3\r\n".encode_utf16().collect();
    let mut bytes: Vec<u8> = Vec::new();
    for u in &raw { bytes.extend_from_slice(&u.to_le_bytes()); }
    std::fs::write(ini_path(&dir_s), &bytes).unwrap();

    assert_eq!(get_folder_note(&dir_s), "旧备注");
    set_folder_note(&dir_s, "新备注 #测试").expect("write note");
    assert_eq!(get_folder_note(&dir_s), "新备注 #测试");
    let rb = std::fs::read(ini_path(&dir_s)).unwrap();
    assert_eq!(&rb[..2], &[0xFF, 0xFE]);
    let content = decode_ini_bytes(&rb);
    assert!(content.contains("IconResource=imageres.dll,3"));
    assert_eq!(content.matches("InfoTip=").count(), 1);

    set_folder_note(&dir_s, "").expect("clear note");
    assert_eq!(get_folder_note(&dir_s), "");
    // 清理临时目录前恢复属性避免只读占用
    unsafe {
        let w = wide(&dir_s);
        SetFileAttributesW(w.as_ptr(), 0x80);
        let wini = wide(&ini_path(&dir_s));
        SetFileAttributesW(wini.as_ptr(), 0x80);
    }
    let _ = std::fs::remove_dir_all(&base);
    assert!(!base.exists());
}


#[test]
fn undo_prune_keeps_per_dir_and_global_limits() {
    let mut list = Vec::new();
    for i in 0..(MAX_UNDO_PER_DIR + 15) {
        list.push(UndoEntry { ts: i as u64, batch: i as u32, src: SRC_MANUAL, dir: format!("C:\\a"), old_note: format!("o{}", i), new_note: format!("n{}", i) });
    }
    for i in 0..5 {
        list.push(UndoEntry { ts: 999 + i as u64, batch: i as u32, src: SRC_MANUAL, dir: "C:\\b".to_string(), old_note: "o".to_string(), new_note: "n".to_string() });
    }
    let kept = prune_undo_entries(list);
    assert_eq!(kept.iter().filter(|e| e.dir == "C:\\a").count(), MAX_UNDO_PER_DIR);
    assert_eq!(kept.iter().filter(|e| e.dir == "C:\\b").count(), 5);
    assert!(kept.len() <= MAX_UNDO_ENTRIES);
    assert_eq!(kept[0].dir, "C:\\a");
}

#[test]
fn pending_apply_binary_roundtrip_and_garbage() {
    let p = PendingApply { ts: 123456789, batch: 7, src: SRC_IMPORT, dir: "D:\\资料\\项目".to_string(), old_note: "旧备注 \"x\"".to_string(), new_note: "新备注\n换行".to_string() };
    let raw = encode_pending_apply(&p);
    assert_eq!(decode_pending_apply(&raw), Some(p));
    assert_eq!(decode_pending_apply(b"FRP1bad"), None);
}
