# FolderRemark

给 Windows 文件夹写备注的轻量工具 —— 备注保存在文件夹自带的 `desktop.ini`（`InfoTip`）里，随文件夹移动/复制保留，资源管理器鼠标悬停即可看到。

**纯 Rust + Win32 / GDI+，零第三方 crate**，只做备注这一件小事，不替代文件管理器，绝不移动、重命名或删除你的文件/文件夹。

![Release](https://img.shields.io/github/v/release/cwzyj/FolderRemark?label=release)
![License](https://img.shields.io/badge/license-MIT-blue)
![Rust](https://img.shields.io/badge/Rust-zero%20crates-orange)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-lightgrey)

| 浅色总览 | 深色总览 |
| --- | --- |
| ![浅色总览](docs/screenshots/overview-light.png) | ![深色总览](docs/screenshots/overview-dark.png) |

| 紧凑编辑小窗（浅色 420×272） | 紧凑编辑小窗（深色） |
| --- | --- |
| ![浅色编辑小窗](docs/screenshots/editor-light.png) | ![深色编辑小窗](docs/screenshots/editor-dark.png) |

更多界面预览见 [`docs/screenshots/`](docs/screenshots/)。

## 功能特性

- **原生备注写入**：只读写 `desktop.ini` 的 `InfoTip`（UTF-16LE + BOM，无损保留同文件其他键值），资源管理器「备注 / Comments」列与悬停提示原生可读；保留只读/隐藏属性，临时文件原子替换写入。
- **备注总览与索引**：后台扫描常用目录形成内存索引，支持实时搜索、`#标签` 筛选、`@路径` 双向引用与反链（Backlinks）、中文/拼音首字母/子序列模糊匹配；备注体检可找出可能过时、失效引用、空壳、重复相似与孤立标签。
- **撤销中心与历史**：保存、删除、批量修改均按批次记录到 `UndoBinV2`，支持按批次或按路径回滚（含 MCP 写入的变更）；详情页可查看历史版本并恢复。
- **快捷入口**：
  - 资源管理器悬停备注卡片：UIA 跟随条目、预测锥辅助移入、移入卡片有走廊宽限；支持复制备注、钉住卡片、直接编辑与右键菜单。
  - 全局快捷备注搜索浮窗：默认 `Alt+Q`，也可开启双击 `Ctrl` 呼出；↑↓ 选择、`Enter` 编辑、`Ctrl+Enter` 打开目录、`Esc` 关闭。
  - 紧凑备注编辑小窗：默认 420×272（最小 384×240），原生拖拽缩放并记忆尺寸；两段式删除确认、保存后 5 秒撤销、标签胶囊与反向引用提示。
  - 桌面钉住卡：把常用文件夹备注固定在桌面，位置/尺寸与模块显隐持久化。
- **现代自绘界面**：暖纸中性浅底 / 暖石墨深色，单一靛蓝主色（`#5E6AD2`）；圆角卡片、细边线与低饱和填充全部由纯 GDI+ 抗锯齿绘制，统一 PArgb 画布与整窗背景直写。
  - 毛玻璃开关、不透明度、边框强度与暗色模式可调；换肤采用临界阻尼弹簧驱动的圆形扩散，外圈叠加**极光边缘光环带**（512 项 7 色 Catmull-Rom 连续色板 + 6 层宽钟形径向光晕 + ±0.5px 抗锯齿圆边界），支持动画中快速连点不叠环、不丢动画。
  - 字体优先 `Noto Sans SC Medium / Bold`（不可用回退微软雅黑 UI）；`UI_FONT_SPECS` 统一字号/字重表，提高正文与弱文字对比度；主窗关闭 DWM 圆角并自绘 1px 内描边，消除深色玻璃四角白楔形毛边。
  - 多 DPI 自适应（`UI_DENSITY_MIN=0.90`）、多屏坐标与原生四边/四角拖拽缩放；设置页 6 页结构（备注总览 / 常规 / 外观与卡片 / 交互与快捷键 / 系统与扩展 / AI 访问），支持 `Ctrl+F` 搜索设置项。
- **右键菜单**：支持 Windows 传统右键菜单（HKCU 注册表，免管理员）与 Windows 11 现代右键主菜单（稀疏包 `ContextMenu.msix` + `IExplorerCommand` COM DLL）。
- **备份与恢复**：支持 JSON / CSV / Markdown 三格式导出与嗅探导入；导入前展示差异预览（新增 / 覆盖 / 无变化 / 跳过），确认后整批写入并记为撤销批次。
- **AI 与扩展**：
  - 内置 **MCP stdio 服务器**（`FolderRemark.exe --mcp`，换行分隔 JSON-RPC），提供 11 个备注专用工具：`note_query`、`note_list`、`note_add`、`note_update`、`note_set`、`note_delete`、`folder_inspect`、`note_search`、`note_batch_set`、`note_stats`、`note_undo`。
  - 插件机制：支持导入 `.exe` / `.py` 插件并由设置页开关、单实例与 `--quit` 生命周期管理；附带纯 Rust 示例插件 `ArkeNoteHint` 与[插件开发约定](插件/插件开发约定.md)。
- **中英文切换**：内置 `i18n` 词条，可在设置页一键切换。

## 下载与安装

预编译包统一发布在 **GitHub Releases**（源码仓库内不直接存放 `.exe` / `.zip` 编译产物）：

1. 打开 [Releases 页面](https://github.com/cwzyj/FolderRemark/releases) 下载最新的 `FolderRemark.zip`（也可下载 Source code 自行编译）。
2. 解压到任意目录，**免安装运行**：双击 `FolderRemark.exe` 即可打开设置主界面。
3. 右键菜单：
   - **传统右键菜单（推荐，免管理员）**：运行 `FolderRemark.exe --install` 添加，`--uninstall` 移除；也可在软件「系统与扩展」页用开关控制。
   - **Windows 11 现代右键主菜单**：以管理员身份运行 `install_context_menu.cmd`（首次需信任自带证书并注册稀疏包，会弹一次 UAC）；卸载运行 `uninstall_context_menu.cmd`。同样可在软件设置里开关。
4. **开机自启**：在软件「系统与扩展」页开启，程序以 `--startup` 常驻系统托盘。

> 源码仓库的 `main` 分支包含最新的界面与性能修复；如果你希望使用最新实现，可按下方「从源码编译与测试」自行构建（当前需要 Rust stable MSVC 工具链）。

## 常用快捷键与操作

| 场景 | 默认快捷键 / 操作 |
| --- | --- |
| 编辑小窗保存备注 | `Ctrl + Enter` |
| 编辑小窗取消 / 关闭 | `Esc` |
| 编辑小窗删除备注 | `Ctrl + Delete`（两段确认，3 秒未确认自动取消） |
| 全局快捷备注搜索浮窗 | `Alt + Q`（可在「交互与快捷键」页修改） |
| 双击 Ctrl 打开快捷搜索 | 默认开启（「交互与快捷键」页可关） |
| 写当前文件夹备注 | `Ctrl + Alt + M`（自动识别资源管理器鼠标下/选中文件夹） |
| 设置页搜索设置项 | `Ctrl + F`（支持中文 / 英文别名 / 拼音首字母） |
| 资源管理器查看备注 | 鼠标悬停文件夹；或在详细信息视图添加「备注」列 |
| 主窗口深色模式 | 左侧栏左下角深色开关（极光圆形扩散过渡） |
| 主窗口边框缩放 | 鼠标拖拽四边或四角（最小 760×580，尺寸记忆） |

所有快捷键均可在「交互与快捷键」页点击录制自定义（普通按键需配合 Ctrl/Alt，`Esc`、`F1–F12` 可单按；撞键有颜色提示）。

## 命令行用法

在 `FolderRemark.exe` 所在目录执行（也可加入 PATH）：

```powershell
FolderRemark.exe "<文件夹路径>"                  # 打开该文件夹的备注编辑小窗
FolderRemark.exe --set "<文件夹>" "<备注>"      # 写入/更新备注（传 "" 则删除）
FolderRemark.exe --view "<文件夹>"             # 读取并输出备注
FolderRemark.exe --delete "<文件夹>"           # 删除备注
FolderRemark.exe --install                     # 添加传统右键菜单（HKCU，免管理员）
FolderRemark.exe --uninstall                   # 移除传统右键菜单
FolderRemark.exe --startup                     # 自启模式（常驻托盘并拉起已启用插件）
FolderRemark.exe --mcp                         # 以 MCP stdio 服务器运行
FolderRemark.exe --bench                       # 运行内置性能基准（结果写入本地报告）
FolderRemark.exe --ui-audit "<临时目录>"        # 离屏 UI 审计（输出布局报告与截图）
FolderRemark.exe --version                     # 查看版本
FolderRemark.exe --help                        # 查看帮助
```

## 接入 AI 客户端（MCP）

在支持 MCP 的客户端配置中加入（路径改成你的实际 `FolderRemark.exe` 位置）：

```json
{
  "mcpServers": {
    "folder-remark": {
      "command": "D:\\Tools\\FolderRemark\\FolderRemark.exe",
      "args": ["--mcp"]
    }
  }
}
```

软件内「AI 访问」页有「一键复制配置」与「一键复制提示词」按钮，可直接粘贴使用。MCP 只会读写备注，绝不改动用户的文件结构。

## 数据与隐私

- **备注数据**：保存在各文件夹的 `desktop.ini`（`[.ShellClassInfo]` → `InfoTip`）中，完全离线，随文件夹走。
- **应用设置**：保存在当前用户注册表 `HKCU\Software\FolderRemark`（窗口尺寸、深浅色、语言、快捷键、模块显隐、悬停/自启开关、撤销日志、钉住卡位置等）。
- **不上传备注内容**：软件不发起遥测或数据上传；仅「检查更新」会主动读取本仓库 `VERSION` 与 Release 资源（按需手动触发）。
- **备份**：支持界面内 JSON / CSV / Markdown 导出与导入，批量清理或换机前建议先导出备份。

## 从源码编译与测试

- 系统要求：Windows 10 / 11（x64）。
- 工具链：Rust **stable-msvc**（含 `rustc`、`rust-lld`、`clippy-driver` 可选）。**零第三方 crate**，不需要 Cargo 拉取依赖；图标资源编译器 `rc.exe` 使用 Windows SDK 自带的即可（`build.cmd` 会自动查找，找不到则跳过自定义图标继续编译）。
- 运行主程序单元测试（当前 **102 项**）：

  ```cmd
  源码\test.cmd
  ```

- 编译主程序（输出 `源码\FolderRemark.exe`）：

  ```cmd
  源码\build.cmd
  ```

- 编译 Win11 现代右键菜单 DLL（输出 `源码\ctx\FolderRemarkContext.dll`）：

  ```cmd
  源码\ctx\build_ctx.cmd
  ```

- 编译并测试示例插件 `ArkeNoteHint`：

  ```cmd
  插件\ArkeNoteHint\test.cmd
  插件\ArkeNoteHint\build.cmd
  ```

- 工程门禁（文件行数 ≤300、生产代码无 `unwrap/expect`、设置键边界、部署目录白名单、`rustc -D warnings` 与 clippy 棘轮）：

  ```cmd
  dev.cmd check
  ```

## 性能基准

项目在纯 Rust + Win32/GDI+ 前提下对索引、字符串深拷贝、整窗绘制与文字测量做了缓存/增量/规则化改造：

- 10 组界面场景整帧合计 **16.78 ms → 3.37 ms（约 4.98×）**；9 个玻璃场景合计 11.99 ms → 2.93 ms（约 4.09×），不透明页约 **11.02×**；整帧绝对耗时 0.17–0.47 ms（相对 60Hz 16.7 ms 预算余量 35–98×）。
- 微基准：卡片取值缓存 56.673 µs → 0.005 µs；文字测宽 59.44 ns → 12.64 ns（4.7×）。
- 圆形换肤极光环带在 1216×928@1.6、测试优化级别下平均 **2.91 ms/帧**（含首帧冷启），Release LTO 构建更低。

完整方法、口径与 A/B 数据见 [`docs/benchmarks.md`](docs/benchmarks.md)，或运行 `FolderRemark.exe --bench` 在本机复测。

## 仓库结构

```text
FolderRemark/
├─ README.md                  # 项目门面：简介、截图、安装、CLI/MCP、编译指南
├─ 说明.md                    # 使用与开发说明
├─ AGENTS.md                  # AI / 协作者快速上手约束
├─ 开发速查.md                # 开发总入口：命令、任务路由、源码地图、高频契约
├─ 开发速查/                  # 架构 / UI 标准 / 工程规范 / 历史避坑 / 发布 / 变更日志
├─ LICENSE                    # MIT 许可证
├─ VERSION                    # 更新检查版本号文件（与 APP_VERSION 对应）
├─ dev.cmd                    # 一键测试 / 构建 / 部署脚本
├─ .github/workflows/         # GitHub Actions 自动测试、打包与 Release 工作流
├─ docs/
│  ├─ screenshots/            # 界面实机截图（README 引用）
│  └─ benchmarks.md           # 性能基准实测与口径说明
├─ 源码/
│  ├─ src/                    # 纯 Rust 主程序（208 个 .rs，均 ≤300 行，零第三方 crate）
│  ├─ ctx/                    # Win11 现代右键菜单 IExplorerCommand COM 扩展
│  ├─ icon.ico / icon.rc      # 应用图标资源
│  ├─ build.cmd / test.cmd    # 构建脚本与测试脚本
│  └─ check.cmd / check_standards.ps1  # 工程门禁
└─ 插件/                      # 示例插件 ArkeNoteHint（纯 Rust）与插件开发约定
```

## 架构与开发约定

- **单一职责与 ≤300 行**：主程序按领域拆分为 208 个 `.rs` 文件，入口 `foo.rs` + 同名子目录 `foo/`；同类 UI 组件由规则表统一调度（`PAGE_IMPLS`、`PAGE_RULES`、`PILL_RULES`、`ROW_RULES`、`SPECS`、`MAT_LIGHT/MAT_DARK` + `BORDER_RULES`）。
- **配置与写入边界**：设置读写集中在 `源码/src/config.rs`；备注写入统一走 `note_apply`（pending 日志 + 原子替换 + 撤销历史）。
- **规则化稳定性**：生产路径禁止 `unwrap/expect`，错误统一 `Result<T, String>` 或零依赖自定义枚举；工程门禁强制行数、边界、零警告与 clippy 棘轮。
- **渲染不变量**：统一 PArgb 画布、整窗背景满覆盖直写、`WM_PAINT` 整客户区单次 `BitBlt`；顶层搜索 `EDIT` 经 `wnd::place_popup_edit` 定位并做可见性守卫；换肤事务化并支持同帧对可逆重定向。

更详细的模块地图、数据流与设计理由见 [`说明.md`](说明.md)、[`开发速查/架构与模块.md`](开发速查/架构与模块.md)、[`开发速查/UI与交互标准.md`](开发速查/UI与交互标准.md) 与 [`开发速查/历史与避坑.md`](开发速查/历史与避坑.md)。

## 开源许可

[MIT](LICENSE)。欢迎按需修改、提交 Issue 或 PR。