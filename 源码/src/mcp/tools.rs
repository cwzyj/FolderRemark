use crate::ini::{dir_is_valid, get_folder_note};
use crate::mcp::{JVal, mcp_note_arg, mcp_path_arg};
use crate::noteindex::{extract_links, extract_tags, filter_index_arc, folder_stats_cached, format_bytes_compact, index_notes_snapshot, index_stats_summary, next_undo_batch, note_apply, note_backlinks_for, note_expand_env, note_norm_path, note_paths_match, note_undo_batch, note_undo_dir_last, refresh_note_index_sync, SRC_MCP, stale_info_for};

pub fn mcp_call_tool(name: &str, args: &JVal) -> Result<String, String> {
    match name {
        "note_query" => {
            let p = mcp_path_arg(args)?;
            if !dir_is_valid(&p) {
                return Err(format!("文件夹不存在或不是目录：{}", p));
            }
            let note = get_folder_note(&p);
            if note.trim().is_empty() {
                Ok(format!("没有备注\n文件夹：{}", p))
            } else {
                Ok(format!("文件夹：{}\n备注：{}", p, note))
            }
        }
        "note_list" => {
            let p = mcp_path_arg(args)?;
            if !dir_is_valid(&p) {
                return Err(format!("文件夹不存在或不是目录：{}", p));
            }
            let rd = std::fs::read_dir(&p).map_err(|e| format!("读取目录失败：{}", e))?;
            let mut dirs: Vec<String> = Vec::new();
            for ent in rd.flatten() {
                let is_dir = ent.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if !is_dir {
                    continue;
                }
                dirs.push(ent.path().to_string_lossy().into_owned());
            }
            let mut rows: Vec<String> = Vec::new();
            if dirs.len() <= 8 {
                for ds in &dirs {
                    let note = get_folder_note(ds);
                    if !note.trim().is_empty() {
                        rows.push(format!("{}  ——  {}", ds, note));
                        if rows.len() >= 200 {
                            break;
                        }
                    }
                }
            } else {
                // 多线程并发读子目录备注，再按原目录顺序汇总（输出格式与 200 条上限不变）
                let workers = 8usize.min(dirs.len());
                let chunk = dirs.len().div_ceil(workers);
                let parts: Vec<Vec<(usize, String)>> = std::thread::scope(|s| {
                    let handles: Vec<_> = dirs.chunks(chunk).enumerate().map(|(ci, slice)| {
                        s.spawn(move || {
                            let base = ci * chunk;
                            let mut out = Vec::new();
                            for (off, ds) in slice.iter().enumerate() {
                                let note = get_folder_note(ds);
                                if !note.trim().is_empty() {
                                    out.push((base + off, format!("{}  ——  {}", ds, note)));
                                }
                            }
                            out
                        })
                    }).collect();
                    handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
                });
                let mut all: Vec<(usize, String)> = parts.into_iter().flatten().collect();
                all.sort_by_key(|(i, _)| *i);
                rows = all.into_iter().take(200).map(|(_, s)| s).collect();
            }
            if rows.is_empty() {
                Ok(format!("{} 下的子文件夹都没有备注。", p))
            } else {
                Ok(format!("{} 下有备注的子文件夹（{} 个）：\n{}", p, rows.len(), rows.join("\n")))
            }
        }
        "note_add" => {
            let p = mcp_path_arg(args)?;
            let n = mcp_note_arg(args)?;
            if !dir_is_valid(&p) {
                return Err(format!("文件夹不存在或不是目录：{}", p));
            }
            let cur = get_folder_note(&p);
            if !cur.trim().is_empty() {
                return Err(format!("该文件夹已有备注，未做修改。可改用 note_update 修改，或先 note_delete 再 note_add。\n当前备注：{}", cur));
            }
            let batch = next_undo_batch();
            note_apply(&p, &n, SRC_MCP, batch)?;
            Ok(format!("已新增备注（批次 #{}，可撤销）\n文件夹：{}\n备注：{}", batch, p, n))
        }
        "note_update" => {
            let p = mcp_path_arg(args)?;
            let n = mcp_note_arg(args)?;
            if !dir_is_valid(&p) {
                return Err(format!("文件夹不存在或不是目录：{}", p));
            }
            let cur = get_folder_note(&p);
            if cur.trim().is_empty() {
                return Err("该文件夹暂无备注，无法修改。请改用 note_add 或 note_set 新增。".to_string());
            }
            let batch = next_undo_batch();
            note_apply(&p, &n, SRC_MCP, batch)?;
            Ok(format!("已更新备注（批次 #{}，可撤销）\n文件夹：{}\n原备注：{}\n新备注：{}", batch, p, cur, n))
        }
        "note_set" => {
            let p = mcp_path_arg(args)?;
            let n = mcp_note_arg(args)?;
            if !dir_is_valid(&p) {
                return Err(format!("文件夹不存在或不是目录：{}", p));
            }
            let existed = !get_folder_note(&p).trim().is_empty();
            let batch = next_undo_batch();
            note_apply(&p, &n, SRC_MCP, batch)?;
            Ok(format!("{}备注（批次 #{}，可撤销）\n文件夹：{}\n备注：{}", if existed { "已更新" } else { "已新增" }, batch, p, n))
        }
        "note_delete" => {
            let p = mcp_path_arg(args)?;
            if !dir_is_valid(&p) {
                return Err(format!("文件夹不存在或不是目录：{}", p));
            }
            let existed = !get_folder_note(&p).trim().is_empty();
            let batch = next_undo_batch();
            note_apply(&p, "", SRC_MCP, batch)?;
            if existed {
                Ok(format!("已删除备注（批次 #{}，可用 note_undo 恢复）\n文件夹：{}", batch, p))
            } else {
                Ok(format!("该文件夹本来就没有备注：{}", p))
            }
        }
        "folder_inspect" => {
            let p = note_norm_path(&mcp_path_arg(args)?);
            if !dir_is_valid(&p) {
                return Err(format!("文件夹不存在或不是目录：{}", p));
            }
            let note = get_folder_note(&p);
            let fs = folder_stats_cached(&p);
            let tags = extract_tags(&note);
            let links: Vec<String> = extract_links(&note).into_iter().map(|l| note_expand_env(&l)).collect();
            if index_notes_snapshot().is_empty() { let _ = refresh_note_index_sync(false); }
            let bls = note_backlinks_for(&p, &index_notes_snapshot());
            let stale_txt = match stale_info_for(&p) {
                Some((b, c)) => format!("可能过时（写入时顶层 {} 项，现在 {} 项）", b, c),
                None => "未触发过时提醒".to_string(),
            };
            let trunc_note = if fs.truncated { "（统计达到抽样上限，为下限值）" } else { "" };
            Ok(format!(
                "文件夹：{}\n备注存在：{}\n备注字数：{}/512\n备注：{}\n统计：文件 {} 个、子目录 {} 个、体积约 {}{}\n标签（{}）：{}\n@关联路径（{}）：{}\n反向引用来源（{} 个）：{}\n备注时效：{}",
                p, if note.is_empty() { "否" } else { "是" }, note.chars().count(), if note.is_empty() { "（无）" } else { &note },
                fs.files, fs.dirs, format_bytes_compact(fs.bytes), trunc_note,
                tags.len(), if tags.is_empty() { "无".into() } else { tags.join(", ") },
                links.len(), if links.is_empty() { "无".into() } else { links.join("\n  - ") },
                bls.len(), if bls.is_empty() { "无".into() } else { bls.iter().take(20).cloned().collect::<Vec<_>>().join("\n  - ") },
                stale_txt
            ))
        }
        "note_search" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let tag = args.get("tag").and_then(|v| v.as_str()).unwrap_or("").trim().trim_start_matches('#').to_string();
            let limit = match args.get("limit") {
                Some(JVal::Num(n)) => n.parse::<usize>().unwrap_or(50),
                _ => 50,
            }.clamp(1, 200);
            if index_notes_snapshot().is_empty() { let _ = refresh_note_index_sync(false); }
            let all = index_notes_snapshot();
            let hits = filter_index_arc(&all, &q, &tag, limit);
            if hits.is_empty() {
                Ok(format!("未找到匹配备注（索引共 {} 个带备注目录，query={:?}, tag={:?}）。", all.len(), q, tag))
            } else {
                let lines: Vec<String> = hits.iter().map(|it| format!("{}  ——  {}", it.path, it.note)).collect();
                Ok(format!("匹配到 {} 条备注（显示前 {} 条，索引共 {} 条）：\n{}", lines.len(), hits.len(), all.len(), lines.join("\n")))
            }
        }
        "note_batch_set" => {
            let arr = match args.get("items") {
                Some(JVal::Arr(a)) => a,
                _ => return Err("缺少参数 items（[{path, note}] 数组）".to_string()),
            };
            if arr.is_empty() { return Err("items 不能为空数组".to_string()); }
            if arr.len() > 200 { return Err(format!("单批最多 200 条，当前 {} 条；请拆成多批调用", arr.len())); }
            let mut validated: Vec<(String, String)> = Vec::with_capacity(arr.len());
            for (idx, it) in arr.iter().enumerate() {
                let raw_p = mcp_path_arg(it).map_err(|e| format!("第 {} 项参数错误：{}（整批未写入）", idx + 1, e))?;
                let p = note_norm_path(&raw_p);
                let n = mcp_note_arg(it).map_err(|e| format!("第 {} 项（{}）备注非法：{}（整批未写入）", idx + 1, p, e))?;
                if !dir_is_valid(&p) {
                    return Err(format!("第 {} 项目录不存在：{}（整批未写入，未修改任何备注）", idx + 1, p));
                }
                if let Some(pos) = validated.iter().position(|(x, _)| note_paths_match(x, &p)) {
                    validated[pos].1 = n;
                } else {
                    validated.push((p, n));
                }
            }
            let batch = next_undo_batch();
            let mut ok_c = 0usize;
            let mut errs: Vec<String> = Vec::new();
            for (p, n) in &validated {
                match note_apply(p, n, SRC_MCP, batch) {
                    Ok(_) => ok_c += 1,
                    Err(e) => errs.push(format!("{}: {}", p, e)),
                }
            }
            Ok(format!("批量写入完成：成功 {}/{} 条，批次号 #{}。{}如需回滚本批，调用 note_undo(batch={}) 即可整批恢复。",
                ok_c, validated.len(), batch,
                if errs.is_empty() { String::new() } else { format!("部分写入失败（{}），", errs.join("；")) },
                batch))
        }
        "note_stats" => {
            let refresh = match args.get("refresh") { Some(JVal::Bool(b)) => *b, _ => false };
            if refresh || index_notes_snapshot().is_empty() {
                if refresh { let _ = refresh_note_index_sync(true); } else { let _ = refresh_note_index_sync(false); }
            }
            let all = index_notes_snapshot();
            let (total, tag_freq, tag_distinct, tops, max_len) = index_stats_summary(&all);
            let total_chars: usize = all.iter().map(|it| it.note.chars().count()).sum();
            let avg_chars = total_chars.checked_div(total).unwrap_or(0);
            let tagged_cnt = all.iter().filter(|it| !extract_tags(&it.note).is_empty()).count();
            let linked_cnt = all.iter().filter(|it| !extract_links(&it.note).is_empty()).count();
            let stale_cnt = all.iter().take(200).filter(|it| stale_info_for(&it.path).is_some()).count();
            let top_str = if tops.is_empty() { "（暂无标签，建议在备注中加入 #标签）".to_string() } else {
                tops.iter().map(|(t, c)| format!("#{}({})", t, c)).collect::<Vec<_>>().join("、")
            };
            Ok(format!("备注索引统计（仅统计备注，与文件整理无关）：\n带备注目录数：{}\n标签：总使用 {} 次，去重 {} 个，含标签备注 {} 个\nTop 标签：{}\n字数：平均 {} 字，最大 {} / 512 字\n含 @关联 的备注：{} 个\n可能过时提醒：{} 个（抽样前 200 条）",
                total, tag_freq, tag_distinct, tagged_cnt, top_str, avg_chars, max_len, linked_cnt, stale_cnt))
        }
        "note_undo" => {
            let b_opt = match args.get("batch") {
                Some(JVal::Num(n)) => n.parse::<u32>().ok(),
                Some(JVal::Str(s)) => s.trim().parse::<u32>().ok(),
                _ => None,
            };
            if let Some(b) = b_opt {
                let (n, err) = note_undo_batch(b);
                if n == 0 { return Err(format!("批次 #{} 无可回滚记录或回滚失败：{}", b, err)); }
                return Ok(format!("已整批回滚批次 #{} 的 {} 条备注到修改前内容（仅回滚备注，未触碰文件）。{}", b, n, if err.is_empty() { String::new() } else { format!(" 提示：{}", err) }));
            }
            if let Some(raw_p) = args.get("path").and_then(|v| v.as_str()) {
                let p = note_norm_path(raw_p);
                match note_undo_dir_last(&p) {
                    Ok(restored) => return Ok(format!("已回滚文件夹最近一次备注修改（仅回滚备注）：\n文件夹：{}\n已恢复为：{}", p, if restored.is_empty() { "（无备注）".into() } else { restored })),
                    Err(e) => return Err(format!("回滚失败：{}", e)),
                }
            }
            Err("请提供 batch（整批回滚）或 path（回滚该目录最近一次修改）之一".to_string())
        }
        other => Err(format!("未知工具：{}", other)),
    }
}
