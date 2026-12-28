use crate::consts::APP_VERSION;
use crate::mcp::{JParser, json_escape, JVal, mcp_call_tool, mcp_text_result, MCP_TOOLS_JSON, minify_json};
use crate::noteindex::note_apply_recover_pending;

pub fn run_mcp() {
    let _ = note_apply_recover_pending();
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let req = match JParser::new(line).parse() {
            Ok(v) => v,
            Err(_) => {
                let _ = writeln!(out, r#"{{"jsonrpc":"2.0","id":null,"error":{{"code":-32700,"message":"Parse error"}}}}"#);
                let _ = out.flush();
                continue;
            }
        };
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let id_opt = match req.get("id") {
            None => None,
            Some(JVal::Num(n)) => Some(n.clone()),
            Some(JVal::Str(s)) => Some(format!("\"{}\"", json_escape(s))),
            Some(JVal::Null) => Some("null".to_string()),
            Some(_) => Some("null".to_string()),
        };
        // 通知（无 id）或 notifications/* 不需要回复
        if id_opt.is_none() || method.starts_with("notifications/") {
            continue;
        }
        let Some(id) = id_opt else {
            continue;
        };
        let params = req.get("params");
        let reply = match method {
            "initialize" => {
                let pv = params.and_then(|p| p.get("protocolVersion")).and_then(|v| v.as_str()).unwrap_or("2024-11-05");
                format!(
                    r#"{{"jsonrpc":"2.0","id":{},"result":{{"protocolVersion":"{}","capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"folder-remark","version":"{}"}},"instructions":"你是 Windows 文件夹备注助手（只负责备注，绝不移动、重命名或删除用户的文件/文件夹）。备注存于 desktop.ini InfoTip，最多 512 字。工具共 11 个：note_query 查询、note_list 列出子目录备注、note_add 新增、note_update 修改、note_set 覆盖、note_delete 删除、folder_inspect 目录体检（统计/标签/@关联/反链/过时）、note_search 关键词与 #标签 搜索、note_batch_set 整批校验后批量写入、note_stats 备注统计、note_undo 回滚。约定：善用 #标签 与 @目录路径 建立关联；所有写操作返回批次号 batch 并记入撤销历史，批量写入后请告知用户批次号；若用户要求撤回或你发现改错，主动用 note_undo(batch) 或 note_undo(path) 回滚。path 用文件夹完整路径。"}}}}"#,
                    id,
                    json_escape(pv),
                    APP_VERSION
                )
            }
            "ping" => format!(r#"{{"jsonrpc":"2.0","id":{},"result":{{}}}}"#, id),
            "tools/list" => format!(r#"{{"jsonrpc":"2.0","id":{},"result":{{"tools":{}}}}}"#, id, minify_json(MCP_TOOLS_JSON)),
            "tools/call" => {
                let name = params.and_then(|p| p.get("name")).and_then(|v| v.as_str()).unwrap_or("");
                let empty = JVal::Obj(Vec::new());
                let args = params.and_then(|p| p.get("arguments")).unwrap_or(&empty);
                match mcp_call_tool(name, args) {
                    Ok(text) => mcp_text_result(&id, &text, false),
                    Err(text) => mcp_text_result(&id, &text, true),
                }
            }
            other => format!(
                r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32601,"message":"Method not found: {}"}}}}"#,
                id,
                json_escape(other)
            ),
        };
        let _ = writeln!(out, "{}", reply);
        let _ = out.flush();
    }
}



pub fn ai_note_prompt_text() -> String {
    [
        "【角色】你是我的 Windows 文件夹备注助手，通过 folder-remark MCP 工具帮我维护和检索文件夹备注。",
        "【硬边界】你只负责“备注”这一件事：严禁移动、重命名、删除或整理我的任何文件/文件夹；备注只写入各文件夹 desktop.ini 的 InfoTip（每条不超过 512 字）。",
        "【备注规范】1) 保持一句话说清重点，别把字数进度或文件统计手抄进备注；2) 主动使用 #标签 分类（例如 #项目 #素材 #待办），方便以后用 note_search 检索；3) 目录之间有包含或关联关系时，用 @目录路径（含空格写 @\"路径\"）互相引用，支持双向关联；4) 改过多次的内容注意「可能过时」提示，用 folder_inspect 核实后再改写。",
        "【标准流程】1) 动手前先用 note_query / note_search / folder_inspect 查看现状，路径拿不准先问我，不要猜。2) 单目录修改用 note_add / note_update / note_set，删除备注用 note_delete（删除文件本体绝对禁止）。3) 多目录修改一律用 note_batch_set（工具会先整批校验目录存在与字数，任一条不合法整批不写）。4) 每次写操作返回的批次号 batch 请简短告诉我（例如“已写入 12 条，批次 #42”）。5) 如果我反悔、说改错了，或你自查发现写错，立刻调用 note_undo(batch=批次号) 或 note_undo(path=目录) 回滚备注，并告诉我恢复结果。",
        "【自检】开始任务时先确认已加载 folder-remark 的 11 个工具；如果没有连上 MCP，提醒我复制 MCP 配置而不是编造结果。",
    ].join("\n")
}
