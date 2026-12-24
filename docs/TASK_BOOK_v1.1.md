# OpenShellMenu v0.1.0 项目任务书（v1.1 完整归档）

## 1. 项目定位与技术栈

- **项目名称**：`OpenShellMenu`（v0.1.0）
- **定位**：面向 **Nilesoft Shell**（`shell.nss`）与 Windows 用户级 **OpenWith（「打开方式 →」）** 菜单的原生桌面可视化配置器，帮助普通用户安全、可逆地整理杂乱的 Windows 11 右键菜单，无需手写 `.nss` 脚本或手动编辑注册表。
- **技术栈与硬约束**：
  - 语言与框架：Rust（edition 2021）+ `gpui = "=0.3.0"` + `gpui_platform = "=0.3.0"`
  - 内存安全：全仓库 `#![forbid(unsafe_code)]`（零 `unsafe`）
  - 代码规范：严格遵循 Google Rust Style Guide（无 glob imports、单模块粒度 `use`、顶层函数按模块前缀调用而类型不带前缀、`expect("reason")` 替代裸 `unwrap()`、公开 API 文档注释、`#[must_use]`、无 `catch_unwind`、无 shell 字符串拼接）
  - 核心依赖：`chrono`、`serde`、`serde_json`、`thiserror`；Windows 目标下引入 `winreg = "0.55"`
- **协议**：`MITNC-1.0`（根目录 `LICENSE` + `Cargo.toml` 中 `license-file = "LICENSE"`）。
  - **公开前提醒**：推公开仓库或发布 release 前，必须核对官方 `MITNC-1.0` 协议原文并替换 `LICENSE` 中的说明占位文本。

## 2. 已锁定规格

- **双语支持**：完整简体中文（`zh-CN`）与英文（`en-US`）实时切换（`src/i18n.rs`）。
- **视觉与双主题**：
  - Gemini 深色哑光（默认）：`#131314` 画布 / `#1E1F20` 卡片 / `#2F3133` 悬停与描边 / `#8AB4F8` 强调色
  - 浅色极简：`#F8F9FA` 画布 / `#FFFFFF` 卡片 / `#DADCE0` 描边 / `#1A73E8` 强调色
  - 遵循克制清晰排版，无多余装饰徽章与嵌套卡片笼子；采用固定宽控件防语言/状态切换抖动。
  - 兼容可选磨砂/亚克力外观参数（`Matte` / `Acrylic` / `LiquidGlass`），默认保持高对比哑光，用户可在设置中自选并导出至 `imports/theme.nss`。
- **双栏核心布局**：
  - 左栏：主右键菜单项管理（含 19 个预置友好名/分类映射 + Windows 注册表扫描扩展）
  - 右栏：「打开方式 →」管理（含 7 个预置友好名/分类映射 + `HKCU` 注册表项扫描扩展）

## 3. 安全边界与防踩坑原则

1. **托管标记块无损编辑**：`src/nss_parser.rs` 仅编辑 `// >>> OpenShellMenu BEGIN` 与 `// <<< OpenShellMenu END` 之间的内容，块外用户原有 `shell.nss` 规则原样保留，且重复生成严格幂等。
2. **原子临时文件写入**：`backup::write_file_atomic` 先写同目录隐藏临时文件再 `fs::rename` 替换目标文件，降低写入中途崩溃损坏配置的风险。
3. **严格只写 `HKCU`**：`src/openwith_reg.rs` 绝不写入 `HKLM`，也绝不卸载联想应用商店、联想电脑管家或任何第三方软件。
4. **快照备份与一键回滚**：每次保存前自动将当前 `shell.nss`、`hkcu_snapshot.json` 与 `meta.json` 备份至 `%LOCALAPPDATA%\OpenShellMenu\backups\`，支持历史列表查看与一键恢复。
5. **零 shell 字符串拼接与按需提权**：默认普通权限启动；写入受保护目录（如 `C:\Program Files\Nilesoft Shell\`）时通过 `Command::args` 结构化参数调用 `Start-Process -Verb RunAs` 复制并执行 `shell.exe -restart`，设置中提供「总是以管理员权限运行」开关。
6. **错误显式可见**：保存、暂存写入、`imports/theme.nss` 导出、`config.json` 持久化、`HKCU` 应用、提权重启及 JSON 导入导出任一步失败均通过 Toast 向用户展示真实错误并中止后续步骤，禁止静默吞错。

## 4. 需求决策树定稿记录

- **扫描策略**：混合扫描（Windows 上读取 `HKCR` / `HKCU` 注册表与 AppX 元数据并套用双语友好名/分类词典；非 Windows 环境使用确定性 Demo 数据集）。
- **受保护项处置**：对 `HKLM` 与联想应用商店注入项，优先生成安全的 `HKCU` `NoOpenWith` 覆盖/屏蔽策略；对于无法安全覆盖的商店注入项，标记为 `Protected` 并在 UI 红字标明来源与原因。
- **分组与三态**：每项支持 `Show` / `Group` / `Hide` 三态；支持自由新建、重命名、删除、上下排序自定义子菜单分组，并可为折叠项指定归属分组。
- **权限模型**：默认普通权限启动，保存时按需触发 UAC 提权；设置中提供「总是以管理员权限运行」持久化开关。
- **交付范围**：v0.1.0 按 v1.1 全量规格交付，不留空壳占位按钮；文档与功能拆分同步归档进源码。

## 5. 非目标边界与已知风险备注

- **非目标**：
  - 不卸载任何系统预装应用或 OEM（联想）软件。
  - 不修改 `HKLM` 注册表分支。
  - 不替代 Nilesoft Shell 本体的渲染引擎与脚本语法解释器。
- **已知上游兼容风险**：
  - 在 **Windows 11 26H2** 环境下，**Nilesoft Shell v1.9.18** 存在已知兼容问题（参考上游 `moudey/shell` issues `#858` / `#859`）。实机验收时请核对本机 Windows 构建号与 Nilesoft Shell 版本，必要时在升级或回退 Shell 版本后再排查配置器问题。
- **沙盒构建说明**：
  - 本项目核心库已通过 `cargo fmt --all -- --check`、`cargo clippy -j 1 --lib --no-default-features -- -D warnings` 与 `cargo test -j 1 --lib --no-default-features`（35/35 通过）。
  - 无头 Linux 沙盒缺少真实 Windows 注册表/UAC 环境，且多线程解压 `gpui = "=0.3.0"` 依赖树时出现沙盒文件系统子文件缺失（`E0583`），完整原生 GUI 二进制需在 Windows 11 本机执行 `cargo build --release` 验证。

## 6. 里程碑与三轮自检/修复记录摘要

- **M1 架构与核心库（已完成并测试通过）**：搭建 `Cargo.toml`、`build.rs`、`LICENSE`、`assets/icon.{svg,png,ico}` 与 9 个核心模块（`model`、`i18n`、`theme`、`scanner`、`openwith_reg`、`nss_parser`、`backup`、`elevate`、`config_io`），35 个单元测试全绿。
- **M2 GPUI 桌面界面与功能闭环（源码完成，待 Windows 编译验收）**：完成 `assets.rs`、`app.rs`、`main.rs` 全部双栏、场景 Tab、顶部工具栏、自定义分组、快捷项、Diff 预览、备份回滚、设置与 Toast 逻辑。
- **M3 三轮复审与修复记录（全部落盘）**：
  1. **Google Rust Style Guide 三轮复审**：
     - 拆分 `src/app.rs` 中 `use gpui::prelude::{ ... };` 单模块导入并补齐漏导的 `gpui::prelude::FluentBuilder`（修复 `.when()` / `.when_some()` 潜在编译错误）。
     - 全部顶层跨模块函数改为带模块前缀调用，类型保持不带前缀导入。
     - `model.rs` `move_group` 布尔参数改为语义枚举 `GroupDirection::{Up, Down}`；`openwith_reg.rs` 匿名元组改为具名结构体 `PlannedOpenWith`；`app.rs` `render_item_row` 改为 `RowTarget` + `ItemRowView`。
     - `nss_parser.rs` 分组排序去掉不必要的 `Vec<CustomGroup>` 深拷贝，改用 `Vec<&CustomGroup>`。
     - `backup.rs` 增加 `write_file_atomic` 与 `std::cmp::Reverse` 排序。
     - 修复 `src/app.rs` `perform_save_and_apply()` 此前未先写 `staged_shell.nss` 且静默吞错的真实缺陷。
     - 清理 `src/main.rs` 未使用 `bounds` 导入；整理 `rustfmt.toml` 将 3 个 nightly 选项转为注释以消除 stable 警告；补全单元测试 `assert!` 上下文信息。
  2. **任务书 14 项功能闭环排查与补齐（8+ 处真实缺口修复）**：
     - 新增 `config_io::default_config_path()` 并接通启动读取与磁盘持久化 JSON 导入/导出（取代内存占位）。
     - `perform_save_and_apply()` 新增导出 `imports/theme.nss` 与写入 `config.json`。
     - 补齐顶部重新扫描按钮（`btn-rescan`）。
     - 场景 Tab 动态接入 `config.custom_extensions`。
     - 分组管理补齐下移（`grp-down-`）、重命名（`grp-ren-`）及折叠项行内归属分组循环选择（`grp-pick-`）。
     - 快捷项补齐删除按钮（`sc-del-`）。
     - Diff 抽屉补齐 `HKCU` OpenWith 变更计划与 `Protected` 红字来源显示。
     - 新建分组与快捷项默认前缀改为读取 `i18n::strings`。


## 真机复盘 P0 / P1 / P2 一次性修复记录（35/35 测试通过）

- **P0-1**：`src/app.rs` 3 处 `palette.text_secondary` 统一修正为 `palette.text_muted`。
- **P0-2**：移除硬编码假 `initial_nss`；启动与保存前真实读取目标 `shell.nss`，缺失/不可读时拒绝保存并弹出双语错误 Toast（仅非 Windows 演示模式允许内存预览并显示「演示模式」徽章）。
- **P0-3**：`src/openwith_reg.rs` + `src/backup.rs` 实现真实 `OpenWithListSnapshot` 与纯函数 `parse_open_with_list` / `plan_mru_hide` / `plan_mru_restore`；`Show` 无备份时不写伪值，`Hide` 仅删除匹配单字母值并更新 `MRUList`，Windows 写错如实返回 `Err`。
- **P0-4**：`NoOpenWith` 写入 `Software\Classes\Applications\<exe>` 键本身（去除 `\shell\open`）；空或纯非 ASCII 键段直接标记 `Protected` 跳过写入。
- **P1-5**：`scan_windows()` 改为从空集合起步，区分 `HKCU\Software\Classes\*\shell`（可写）与 `HKLM\SOFTWARE\Classes\*\shell`（只读受保护）。
- **P1-6**：`is_elevated()` 改为零 `unsafe` 的 Windows `fltmc` 探测；保存应用与回滚写盘放入 `cx.spawn` + `background_executor` 异步执行，不再阻塞 UI 线程。
- **P1-7**：`apply_managed_block` 遇到残缺 `BEGIN_MARKER`（无后续 `END_MARKER`）时干净替换至 EOF，防止重复追加。
- **P1-8**：一键回滚真实写回目标 `shell.nss` 并调用 `restore_open_with_list_snapshot` 恢复 `HKCU`。
- **P1-9**：左右双栏与右侧 380px 抽屉补齐 `.min_h_0()` + `.overflow_y_scroll()`。
- **P1-10**：`shell.nss` 与 `imports/theme.nss` 暂存目录迁至 `%LOCALAPPDATA%\OpenShellMenu\staging\`，提权复制时同步创建 `<shell_dir>\imports\` 并在托管块输出 `import 'imports/theme.nss'`。
- **P1-11**：`menu(...)` 与 `move=` 统一使用 `group.id`；孤儿 `group_id` 跳过并产生警告。
- **P2-1 ~ P2-6**：补齐 `CustomExt` 匹配、`HashMap` 多重集 `diff_summary` 与缓存、全量双语错误/状态文案、PID+递增序号原子临时文件与备份 ID、`add_group` 空名拒绝与唯一 ID 循环、诚实改名提示（待接 IME 输入）、`main.rs` 记录 `open_window` 错误。
- **UI 精简与图标说明**：按布局自解释原则移除冗余副标题与解释小字；`morphicons.com` 经核实为面向 JS/TS 框架的弹簧变形动效库而非独立静态 SVG 包，Rust + GPUI 保留本地内联 Lucide 风格静态 SVG 图标。


## 第二轮 Windows 双审查者 11 条问题修复记录（41/41 测试通过）

1. **P0 (`src/main.rs`)**：`gpui 0.3.0` 的 `App::open_window` 返回 `Task<Result<WindowHandle<V>>>`，已改为在 `cx.spawn(async move |_cx| { if let Err(err) = open_task.await { eprintln!(...); } }).detach()` 中异步等待并记录错误。
2. **P1 (`src/openwith_reg.rs` + `src/app.rs`)**：新增 `merge_mru_snapshots` 维护持久化 `original_mru_snapshots` 基线，与 `current_mru_snapshots` 分离，确保 `Hide` 后多次保存再切回 `Show` 仍能精确还原原始字母键与 `MRUList` 位置。
3. **P1 (`src/app.rs`)**：修正 `perform_save_and_apply` 保存顺序为：读取真实 `shell.nss` → 备份 + 合并 MRU 基线 → 暂存文件 → **先**执行提权复制（`apply_with_optional_elevation`）→ **确认成功后**才提交 `HKCU`、`config.json`、`current_nss` 与 diff 缓存；UAC 取消或复制失败时不触碰 `HKCU` 与 `config.json` 且保留 Diff 预览。
4. **P1 (`src/app.rs`)**：`ensure_diff_loaded` 改为传入真实 `current_mru_snapshots` 与 `original_mru_snapshots`（不再传空数组 `&[]`）。
5. **P1 (`src/app.rs`)**：抽离 `mark_config_dirty()`，补齐新建/删除/排序分组、归属切换、快捷项增删改、工具栏开关、Shift 开关、主题/材质变更、配置导入与重新扫描后的缓存失效。
6. **P2 (`src/app.rs`)**：回滚写盘成功后同步调用 `config_io::save_config_file` 持久化 `config.json`。
7. **P2 (`src/nss_parser.rs` + `src/app.rs`)**：新增 `apply_managed_block_with_warnings` 单次生成托管块并回传警告计数至 Toast。
8. **P2 (`src/app.rs`)**：接入 `toast_seq` + `cx.background_executor().timer(...)` 异步定时消失（普通 2.8s / 错误 4.5s），保留点击立即关闭。
9. **P2 (`src/i18n.rs`)**：清理内部开发术语，改名提示统一为「当前版本暂不支持改名 / Rename unavailable in this version」。
10. **P2 (`src/scanner.rs` + `src/app.rs`)**：新增 `merge_open_with_entries` 按 `id` 或 `(extension, raw_name)` 去重合并并保留用户的 `visibility` / `group_id`。
11. **P2 (`src/openwith_reg.rs`)**：`OpenWithProgids` 在具备可逆快照前于 `Hide` 时标记 `Protected`，阻止不可逆删除。
