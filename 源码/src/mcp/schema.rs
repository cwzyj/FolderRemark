
pub const MCP_TOOLS_JSON: &str = r#"[
  {
    "name": "note_query",
    "description": "查询某个文件夹的备注（保存在 desktop.ini 的 InfoTip）。返回是否存在备注及备注内容。",
    "inputSchema": {
      "type": "object",
      "properties": { "path": { "type": "string", "description": "文件夹完整路径，例如 D:\\GAME" } },
      "required": ["path"]
    }
  },
  {
    "name": "note_list",
    "description": "列出某个文件夹下所有带备注的直接子文件夹（不递归）。",
    "inputSchema": {
      "type": "object",
      "properties": { "path": { "type": "string", "description": "要查看的文件夹完整路径" } },
      "required": ["path"]
    }
  },
  {
    "name": "note_add",
    "description": "给文件夹新增备注（写入自动记入撤销历史）。仅当该文件夹还没有备注时成功；已有备注请改用 note_update 或 note_set。",
    "inputSchema": {
      "type": "object",
      "properties": {
        "path": { "type": "string", "description": "文件夹完整路径" },
        "note": { "type": "string", "description": "备注内容（单行，最多 512 字，可含 #标签 与 @路径 关联）" }
      },
      "required": ["path", "note"]
    }
  },
  {
    "name": "note_update",
    "description": "修改文件夹已有的备注（写入自动记入撤销历史）。仅当已有备注时成功。",
    "inputSchema": {
      "type": "object",
      "properties": {
        "path": { "type": "string", "description": "文件夹完整路径" },
        "note": { "type": "string", "description": "新的备注内容（最多 512 字）" }
      },
      "required": ["path", "note"]
    }
  },
  {
    "name": "note_set",
    "description": "新增或覆盖文件夹备注（upsert，写入自动记入撤销历史）。note 不能为空，删除请用 note_delete。",
    "inputSchema": {
      "type": "object",
      "properties": {
        "path": { "type": "string", "description": "文件夹完整路径" },
        "note": { "type": "string", "description": "备注内容（最多 512 字）" }
      },
      "required": ["path", "note"]
    }
  },
  {
    "name": "note_delete",
    "description": "删除文件夹备注（移除 InfoTip，写入自动记入撤销历史，可用 note_undo 恢复）。绝不删除文件夹或其它文件。",
    "inputSchema": {
      "type": "object",
      "properties": { "path": { "type": "string", "description": "文件夹完整路径" } },
      "required": ["path"]
    }
  },
  {
    "name": "folder_inspect",
    "description": "体检单个文件夹：返回路径有效性、备注与字数、文件/子目录/总体积统计、#标签、@关联路径、引用它的反向备注来源与备注是否可能过时。不修改任何东西。",
    "inputSchema": {
      "type": "object",
      "properties": { "path": { "type": "string", "description": "文件夹完整路径" } },
      "required": ["path"]
    }
  },
  {
    "name": "note_search",
    "description": "按关键词和/或 #标签 在备注索引中搜索备注（同时匹配备注正文和路径）。query 与 tag 至少填一个（也可都留空列出前若干条）。",
    "inputSchema": {
      "type": "object",
      "properties": {
        "query": { "type": "string", "description": "搜索关键词（可选）" },
        "tag": { "type": "string", "description": "标签名（可不带 #，可选）" },
        "limit": { "type": "number", "description": "最多返回条数，默认 50，上限 200" }
      },
      "required": []
    }
  },
  {
    "name": "note_batch_set",
    "description": "批量写入备注（新增或覆盖）：先校验全部目录存在且每条备注非空 ≤512 字，任一条非法则整批不写入。全部成功写入共用一个批次号 batch，可用 note_undo 按批次整批回滚。",
    "inputSchema": {
      "type": "object",
      "properties": {
        "items": {
          "type": "array",
          "description": "要写入的 {path, note} 列表（最多 200 条）",
          "items": {
            "type": "object",
            "properties": {
              "path": { "type": "string", "description": "文件夹完整路径" },
              "note": { "type": "string", "description": "备注内容（1~512 字）" }
            },
            "required": ["path", "note"]
          }
        }
      },
      "required": ["items"]
    }
  },
  {
    "name": "note_stats",
    "description": "统计全部已索引备注：带备注目录总数、标签总频次与去重数量、Top 标签排行、最大字数、含 @关联的备注数与可能过时提醒数量。",
    "inputSchema": {
      "type": "object",
      "properties": {
        "refresh": { "type": "boolean", "description": "是否先刷新一次索引（默认 false，仅在索引为空时自动同步刷新）" }
      },
      "required": []
    }
  },
  {
    "name": "note_undo",
    "description": "回滚备注修改（只回滚备注内容，绝不改动用户文件）：传 batch 整批回滚该批次全部修改；或传 path 回滚该文件夹最近一次备注修改。",
    "inputSchema": {
      "type": "object",
      "properties": {
        "batch": { "type": "number", "description": "批次号（可选，与 path 二选一）" },
        "path": { "type": "string", "description": "文件夹完整路径（可选，撤销该目录最近一次修改）" }
      },
      "required": []
    }
  }
]"#;
