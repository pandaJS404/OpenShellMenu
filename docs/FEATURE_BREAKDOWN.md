# OpenShellMenu v0.1.0 逐个功能点详细拆分与复盘清单

> 本文档按 **F01 ~ F17** 逐个功能点记录任务书要求、功能描述、预期效果、对应真实源码符号、UI 控件 ID、平台差异、单元测试、当前真实状态与故障定位提示，用于复盘和 Windows 实机验收对照。

---

## F01 左栏主菜单混合扫描与重新扫描

- **任务书要求 / 验收标准**：Windows 下读取 `HKCR` / `HKCU` 注册表及 AppX 元数据，套用内置中英双语友好名与分类词典；提供重新扫描入口刷新列表并保留用户已改状态。
- **功能描述**：自动识别电脑右键菜单里已经存在的各种命令（包括系统自带项、Bandizip、PowerRename、Code、Clipchamp 等），把晦涩的英文注册表键名翻译成易懂的中英文名称和分类，解决用户面对一堆看不懂的菜单项不敢下手的问题。
- **预期效果**：打开软件后，左栏立刻列出 19 个常见预置主菜单项以及本机扫描到的 `HKCR\*\shell` 新项，每项显示友好名与来源标签（`shell.nss` / `HKCU` / `HKLM 受保护`）。点击顶部「重新扫描」后，新增软件的菜单项会追加到列表，且用户先前改过的显示/折叠/隐藏状态不会被冲掉，右下角弹出刷新完成的 Toast。
- **对应源码与关键符号**：
  - `src/scanner.rs`：`FriendlyMeta`、`ScanResult`、`lookup_friendly_name`、`scan_all`、`demo_scan_result`、`scan_windows`（`#[cfg(windows)]`）
  - `src/app.rs`：`OpenShellMenuApp::new`、`OpenShellMenuApp::perform_rescan`
- **前端 UI 入口 / 控件 ID**：`btn-rescan`
- **Windows 实机行为 vs 非 Windows 回退**：Windows 下读取 `HKCR\*\shell`（只读，最多取前 32 项增量合并）与 `HKCU\...\FileExts\.png\OpenWithList`；非 Windows 返回 `is_demo_data = true` 的确定性 19+7 演示数据集。
- **覆盖的单元测试**：`scanner::tests::dictionary_covers_all_required_main_and_openwith_items`、`scanner::tests::demo_dataset_contains_19_main_and_7_openwith_items`
- **当前真实状态**：`部分接通 / 待 Windows 实机验证`（`HKCR`/`HKCU` 扫描与重扫已接通；AppX 包动态枚举尚未在 `#[cfg(windows)]` 中接入 WinRT/PowerShell 查询）。
- **复盘与修复定位提示**：若扫描列表为空或漏项，优先检查 `src/scanner.rs::scan_windows` 的子键路径与 `.take(32)` 上限；若重扫丢失用户修改，检查 `src/app.rs::perform_rescan`。

---

## F02 右栏「打开方式 →」管理与 `HKCU` 可逆调整

- **任务书要求 / 验收标准**：支持对 `HKCU`（`OpenWithList` / `OpenWithProgids`）中的图片/文件「打开方式」项进行可逆的隐藏与恢复，绝不损坏系统关联。
- **功能描述**：专门管理右键「打开方式 →」子菜单里不断膨胀的推荐软件列表（如 ViewRS、WorkBuddy、画图、截图工具、照片等），把不需要的软件安全地藏起来，以后想用时还能一键恢复。
- **预期效果**：在右栏切换某 `HKCU` 应用为「隐藏」并点击「保存并应用」后，Diff 弹窗会显示对应的 `HKCU` 操作；在 Windows 实机上重启资源管理器或右键 `.png` 文件时，该应用从用户级 `OpenWithList` 移除，切换回「显示」并保存后重新出现在「打开方式 →」中。
- **对应源码与关键符号**：
  - `src/openwith_reg.rs`：`RegistryAction`、`OpenWithOutcome`、`PlannedOpenWith`、`plan_open_with_changes`、`evaluate_entry`、`capture_hkcu_snapshot`、`apply_hkcu_plan`
  - `src/app.rs`：`OpenShellMenuApp::perform_save_and_apply`、`OpenShellMenuApp::render_dual_columns`
- **前端 UI 入口 / 控件 ID**：`seg-o-{row_id}-0` / `seg-o-{row_id}-1` / `seg-o-{row_id}-2`（显示/折叠/隐藏）、`btn-save-apply`
- **Windows 实机行为 vs 非 Windows 回退**：Windows 下调用 `winreg::RegKey::predef(HKEY_CURRENT_USER)` 删除或写回 `OpenWithList` / `OpenWithProgids`；非 Windows 返回模拟执行计数 `Ok(actions.len())`。
- **覆盖的单元测试**：`openwith_reg::tests::hkcu_hide_and_restore_produce_reversible_hkcu_actions`
- **当前真实状态**：`待 Windows 实机验证`（代码与单元测试完整接通）。
- **复盘与修复定位提示**：若隐藏后仍出现，优先检查 `src/openwith_reg.rs::evaluate_entry` 生成的 `hkcu_subkey`（当前默认 `.png` fallback）与 `value_name` 是否与本机实际注册表值名一致。

---

## F03 受保护 `HKLM` / 联想应用商店注入项分级标识与防护

- **任务书要求 / 验收标准**：绝不修改 `HKLM`、绝不卸载联想应用商店或电脑管家；对 `HKLM` 注入项优先尝试安全 `HKCU` 覆盖（`NoOpenWith`），无法覆盖时标为 `Protected` 并在 UI 红字标明来源与原因。
- **功能描述**：很多厂商软件（如联想应用商店、Microsoft Store 查询项）会把入口写死在系统级注册表 `HKLM` 中，普通工具强行删除容易引发系统异常或破坏软件。本功能给这类条目加上醒目红色边框和说明，明确告诉用户为什么不能直接删，以及软件采用了什么安全保护措施。
- **预期效果**：在右栏与 Diff 弹窗中，「在应用商店中搜索」「搜索 Microsoft Store」等项目会显示红色边框、`HKLM 受保护` 标签以及红色原因文案；整个保存流程不会向 `HKLM` 发起任何写操作，也不会触发任何卸载命令。对于非商店类普通 `HKLM` 项，会生成安全的 `HKCU\Software\Classes\Applications\...\shell\open\NoOpenWith` 覆盖计划。
- **对应源码与关键符号**：
  - `src/model.rs`：`ItemSource::HklmProtected`、`ItemSource::is_protected`、`ProtectionInfo`
  - `src/openwith_reg.rs`：`evaluate_entry`、`RegistryAction::WriteHkcuNoOpenWithOverride`
  - `src/app.rs`：`render_item_row`（红框与红字提示）、Diff 弹窗 `Protected` 行
- **前端 UI 入口 / 控件 ID**：状态筛选 `status-filter-{idx}`（受保护）、行内红色提示区
- **Windows 实机行为 vs 非 Windows 回退**：两端均严守不写 `HKLM` 规则；Windows 实机仅对非商店 `HKLM` 隐藏项写 `HKCU` `NoOpenWith` 覆盖。
- **覆盖的单元测试**：`openwith_reg::tests::lenovo_store_hklm_entry_is_marked_protected_and_never_touches_hklm`、`openwith_reg::tests::non_store_hklm_entry_uses_safe_hkcu_override`
- **当前真实状态**：`已完整接通`（待 Windows 实机验证 `NoOpenWith` 屏蔽效果）。
- **复盘与修复定位提示**：若某厂商注入项未标红或误尝试覆盖，检查 `src/openwith_reg.rs::evaluate_entry` 中的 `is_lenovo_or_store` 判定与 `src/scanner.rs::demo_scan_result` 的 `ProtectionInfo`。

---

## F04 三态显示（Show / Group / Hide）

- **任务书要求 / 验收标准**：每个主菜单项和 OpenWith 项均支持独立切换「显示 / 折叠 / 隐藏」三态，并准确生成对应 `shell.nss` 规则。
- **功能描述**：传统菜单整理工具只有“开/关”两档，容易让人纠结“平时不常用但偶尔需要”的功能怎么办。三态设计让高频项留在顶层（显示）、低频项收进二级菜单（折叠）、无用项彻底隐身（隐藏）。
- **预期效果**：每行右侧都有固定宽度的三段式按钮（`显示` / `折叠` / `隐藏` 或 `Show` / `Group` / `Hide`）。点击立即高亮切换且整行不会晃动；切换到 `折叠` 时该行下方出现可点击的归属分组链接（如 `↳ 更多工具`）；保存后 `shell.nss` 托管块内分别为 `Show` 不生成拦截、`Group` 生成 `move="..."`、`Hide` 生成 `vis=remove`。
- **对应源码与关键符号**：
  - `src/model.rs`：`MenuVisibility`
  - `src/nss_parser.rs`：`generate_managed_block`
  - `src/app.rs`：`ItemRowView`、`RowTarget`、`render_item_row`
- **前端 UI 入口 / 控件 ID**：`seg-m-{row_id}-0/1/2`（左栏）、`seg-o-{row_id}-0/1/2`（右栏）
- **Windows 实机行为 vs 非 Windows 回退**：UI 与 `.nss` 规则生成逻辑在双平台完全一致。
- **覆盖的单元测试**：`nss_parser::tests::managed_block_preserves_user_rules_and_is_idempotent`
- **当前真实状态**：`已完整接通`
- **复盘与修复定位提示**：若点击三态后 Diff 未更新，检查 `src/app.rs::render_item_row` 中 `on_click` 是否调用 `cx.notify()` 以及 `src/nss_parser.rs::generate_managed_block` 的 `match item.visibility`。

---

## F05 自定义子菜单分组（新建、重命名、删除、上下排序、归属切换）

- **任务书要求 / 验收标准**：支持自由新建、重命名、删除、上下排序自定义子菜单分组，并支持折叠项指定归属分组；删除分组时关联项自动安全退回 `Show`。
- **功能描述**：允许用户按自己习惯（如「更多工具」「图像与媒体」「开发工具」）建立二级子菜单文件夹，并自由调整顺序与归属，避免右键菜单无限拉长。
- **预期效果**：点击顶部「自定义子菜单分组」打开居中弹窗，可点击「新建分组」追加分组、点击 `↑` / `↓` 调整顺序、点击「重命名」修改名称、点击 `×` 删除分组（删后原本折叠在该组的项会自动恢复为 `显示`，不会变成孤儿项）。在左/右栏任意已折叠项下方点击 `↳ 分组名` 可循环切换归属分组，保存后 `shell.nss` 按 `order` 生成 `menu(...)` 定义与 `move="..."` 规则。
- **对应源码与关键符号**：
  - `src/model.rs`：`GroupDirection`、`CustomGroup`、`AppConfig::add_group`、`AppConfig::rename_group`、`AppConfig::delete_group`、`AppConfig::move_group`、`AppConfig::group_name`
  - `src/nss_parser.rs`：`generate_managed_block`（按 `order` 排序 `Vec<&CustomGroup>`）
  - `src/app.rs`：`ActiveDrawer::GroupsAndShortcuts`、`render_item_row`
- **前端 UI 入口 / 控件 ID**：`btn-groups`、`btn-add-group`、`grp-up-{idx}`、`grp-down-{idx}`、`grp-ren-{idx}`、`grp-del-{idx}`、`grp-pick-{row_id}`
- **Windows 实机行为 vs 非 Windows 回退**：两端一致。
- **覆盖的单元测试**：`model::tests::group_crud_and_reorder_preserve_consistency`
- **当前真实状态**：`部分接通`（增删/上下排序/归属切换已完整接通；「重命名」目前因沙盒无 GPUI `EntityInputHandler` IME 文本输入，暂以点击切换 `*` 标记演示调用 `rename_group`，后续在 Windows 上接通内联输入框即可输入任意名称）。
- **复盘与修复定位提示**：若分组顺序在 `.nss` 里不对，检查 `src/nss_parser.rs::generate_managed_block` 的 `sorted_groups.sort_by_key(|g| g.order)`。

---

## F06 Win11 顶部 5 按钮工具栏控制（剪切/复制/重命名/共享/删除）

- **任务书要求 / 验收标准**：提供独立开关控制 Win11 右键菜单顶部 5 按钮，生成对应 `this.is_top and find(...)` `.nss` 规则。
- **功能描述**：Win11 新版右键菜单顶部有一排图标按钮（剪切、复制、重命名、共享、删除），其中「共享」等按钮很多用户从不使用。这里允许逐个开关它们。
- **预期效果**：在控制栏点击「共享」等按钮可在启用（高亮边框）/隐藏（暗色）之间切换；隐藏后打开 Diff 预览可看到 `modify(where=this.is_top and find("share") and !key.shift() vis=remove)`，保存并在 Win11 实机生效后，顶部对应按钮被隐藏。
- **对应源码与关键符号**：
  - `src/model.rs`：`ToolbarAction`、`ToolbarConfig`、`ToolbarAction::nss_find_id`
  - `src/nss_parser.rs`：`generate_managed_block`
  - `src/app.rs`：`render_controls_bar`
- **前端 UI 入口 / 控件 ID**：`toolbar-btn-{idx}`（0..=4）
- **Windows 实机行为 vs 非 Windows 回退**：规则生成一致；实际视觉隐藏需在 Win11 + Nilesoft Shell 实机确认。
- **覆盖的单元测试**：`model::tests::toolbar_toggle_updates_individual_buttons`、`nss_parser::tests::managed_block_preserves_user_rules_and_is_idempotent`
- **当前真实状态**：`已完整接通`（待 Windows 实机验证）。
- **复盘与修复定位提示**：若 Win11 实机上某按钮未隐藏，检查本机 Nilesoft Shell 实际匹配的 `find()` ID 是否与 `ToolbarAction::nss_find_id` 一致。

---

## F07 Shift + 右键临时显示全部（`key.shift()`）

- **任务书要求 / 验收标准**：一键开关控制是否生成 `and !key.shift()` 绕过条件。
- **功能描述**：平时为了干净隐藏了很多菜单项，但偶尔需要临时调用某个隐藏功能时，只需按住键盘 `Shift` 再右键就能把全部隐藏项临时召唤出来，不用重新打开配置器修改。
- **预期效果**：控制栏开关默认显示 `[ON]`，此时生成的隐藏/折叠规则均带 `and !key.shift()`；点击切到 `[OFF]` 后，Diff 中的规则立刻去掉 `and !key.shift()`。
- **对应源码与关键符号**：
  - `src/model.rs`：`AppConfig::shift_show_all`
  - `src/nss_parser.rs`：`generate_managed_block`
  - `src/app.rs`：`render_controls_bar`
- **前端 UI 入口 / 控件 ID**：`toggle-shift-show-all`
- **Windows 实机行为 vs 非 Windows 回退**：规则生成一致；按住 `Shift` 右键实效待 Windows 实机确认。
- **覆盖的单元测试**：`nss_parser::tests::shift_show_all_disabled_omits_key_shift_guard`
- **当前真实状态**：`已完整接通`（待 Windows 实机验证）。
- **复盘与修复定位提示**：若按住 `Shift` 仍看不到隐藏项，检查 `src/nss_parser.rs::generate_managed_block` 中 `shift_guard` 拼接位置及 Nilesoft Shell 语法版本。

---

## F08 适用对象场景筛选（image / file / dir / desktop / 自定义扩展名）

- **任务书要求 / 验收标准**：支持切换全部、图片、文件、文件夹、桌面及自定义扩展名视图，并规范化扩展名（去前导点、转小写）。
- **功能描述**：右键点击图片、普通文件、文件夹或桌面空白处时出现的菜单并不相同。通过场景 Tab 可以只看当前关心场景下的菜单项，避免混在一起眼花缭乱。
- **预期效果**：顶部场景栏显示 `全部场景`、`图片`、`文件`、`文件夹`、`桌面` 以及 `config.custom_extensions` 中的 `.webp`、`.psd` 等 Tab。点击「图片」后，左栏仅保留适用于图片或 `All` 的项目（如「旋转」「设为桌面背景」），自动过滤掉「记事本编辑」等仅文件项。
- **对应源码与关键符号**：
  - `src/model.rs`：`SceneFilter`、`SceneFilter::to_nss_type`、`AppConfig::custom_extensions`
  - `src/scanner.rs`：`filter_main_items`、`matches_scene`
  - `src/app.rs`：`render_controls_bar`
- **前端 UI 入口 / 控件 ID**：`scene-tab-{idx}`
- **Windows 实机行为 vs 非 Windows 回退**：双平台完全一致。
- **覆盖的单元测试**：`model::tests::scene_filter_normalizes_custom_extension`、`scanner::tests::filters_by_scene_status_and_search_query`
- **当前真实状态**：`部分接通`（预置与 `config.json` 中自定义扩展名 Tab 切换已接通；UI 内新增/删除自定义扩展名的文本框待后续接入 GPUI 输入组件）。
- **复盘与修复定位提示**：若扩展名 Tab 过滤为空，检查对应 `MenuItem.scenes` 是否包含 `SceneFilter::CustomExt("webp")` 或 `SceneFilter::All`。

---

## F09 实时搜索与状态筛选（全部 / 已显示 / 已折叠 / 已隐藏 / 受保护）

- **任务书要求 / 验收标准**：支持按中英显示名、原始键名、分类实时过滤，以及按 5 种状态快速筛选。
- **功能描述**：当菜单项很多时，通过状态筛选按钮（如一键只看「受保护」或「已隐藏」）和关键词搜索快速定位目标项。
- **预期效果**：点击 `受保护` 后，左右栏立即只显示 `HKLM 受保护` 或带 `ProtectionInfo` 的项；点击 `已隐藏` 只显示处于 `Hide` 状态的项；后端搜索函数同时匹配中英文名、键名与分类（如搜索 `"Store"` 命中联想应用商店与 Microsoft Store 两项，搜索 `"Microsoft Store"` 精确命中 1 项）。
- **对应源码与关键符号**：
  - `src/model.rs`：`StatusFilter`
  - `src/scanner.rs`：`filter_main_items`、`filter_open_with`、`matches_status`
  - `src/app.rs`：`render_controls_bar`、`render_dual_columns`
- **前端 UI 入口 / 控件 ID**：`status-filter-{idx}`（0..=4）
- **Windows 实机行为 vs 非 Windows 回退**：双平台一致。
- **覆盖的单元测试**：`scanner::tests::filters_by_scene_status_and_search_query`
- **当前真实状态**：`部分接通`（状态筛选按钮与搜索后端过滤函数已完整接通；实时搜索文本输入框 UI 控件因无头沙盒限制尚未接入 GPUI `EntityInputHandler` / IME）。
- **复盘与修复定位提示**：接通 GPUI 输入框时，只需把用户输入文本同步写回 `self.search_query` 并调用 `cx.notify()`，即可直接驱动现有 `scanner::filter_main_items` / `filter_open_with`。

---

## F10 自定义快捷项（预置 3 项 + 新增 / 启停 / 删除）

- **任务书要求 / 验收标准**：预置「用 ViewRS 打开图片」「在终端打开」「用 VS Code 打开」，支持新增、启停、删除并生成 `item(...)` `.nss` 规则。
- **功能描述**：除了隐藏多余项，用户还希望在右键里加上自己高频使用的快捷工具（如一键用 ViewRS 看图、一键在终端打开当前文件夹、一键用 VS Code 打开文件）。
- **预期效果**：打开「自定义子菜单分组」弹窗下半部分可看到 3 条预置快捷项；点击「添加快捷项」新增一条，点击 `ON`/`OFF` 启停，点击 `×` 删除；启用的快捷项会在保存时写入 `shell.nss` 托管块为 `item(type="..." title="..." cmd="..." args="...")`。
- **对应源码与关键符号**：
  - `src/model.rs`：`CustomShortcut`、`CustomShortcut::presets`
  - `src/nss_parser.rs`：`generate_managed_block`
  - `src/app.rs`：`ActiveDrawer::GroupsAndShortcuts`
- **前端 UI 入口 / 控件 ID**：`btn-add-shortcut`、`sc-toggle-{idx}`、`sc-del-{idx}`
- **Windows 实机行为 vs 非 Windows 回退**：规则生成一致；实际命令拉起依赖 Windows 本机 `ViewRS.exe`、`wt.exe`、`code` 是否在 `PATH` 中。
- **覆盖的单元测试**：`model::tests::preset_shortcuts_include_viewrs_terminal_vscode`
- **当前真实状态**：`部分接通`（预置、新增、启停、删除与 `.nss` 生成全部接通；自定义标题/命令/参数的编辑输入框待后续接入 GPUI `EntityInputHandler`）。
- **复盘与修复定位提示**：若快捷项在 Windows 点击无反应，检查 `CustomShortcut::command` 是否需要绝对路径以及 `args` 经 `escape_nss_string` 转义后的引号。

---

## F11 `shell.nss` 托管块无损幂等读写与 Diff 预览（含 `HKCU` 变更计划）

- **任务书要求 / 验收标准**：仅修改 `// >>> OpenShellMenu BEGIN` ... `// <<< OpenShellMenu END` 之间内容，保留用户原有规则，特殊字符安全转义，重复应用幂等；预览弹窗同时展示 `.nss` 行差异与 `HKCU` 变更计划。
- **功能描述**：防止配置器一把覆写用户辛辛苦苦写好的 `shell.nss` 自定义脚本，并在真正保存前让人先看清楚“这次到底要改哪些行、会动哪些注册表”。
- **预期效果**：点击顶部「预览差异」展开居中弹窗，上方显示 `+X / -Y lines` 与增删预览行（蓝色 `+` 新增、红色 `-` 移除），下方显示 `HKCU 打开方式变更计划`（`HKCU:` / `Keep:` / 红色 `Protected (...)`）。连续保存两次配置未变时，`shell.nss` 输出字节完全一致。
- **对应源码与关键符号**：
  - `src/nss_parser.rs`：`BEGIN_MARKER`、`END_MARKER`、`DiffSummary`、`escape_nss_string`、`generate_managed_block`、`apply_managed_block`、`diff_summary`
  - `src/app.rs`：`ActiveDrawer::Diff`
- **前端 UI 入口 / 控件 ID**：`btn-diff`
- **Windows 实机行为 vs 非 Windows 回退**：双平台完全一致。
- **覆盖的单元测试**：`nss_parser::tests::managed_block_preserves_user_rules_and_is_idempotent`、`nss_parser::tests::escaping_handles_quotes_backslashes_and_newlines`、`nss_parser::tests::diff_summary_counts_added_and_removed_lines`
- **当前真实状态**：`已完整接通`
- **复盘与修复定位提示**：若用户原有规则被破坏，检查 `src/nss_parser.rs::apply_managed_block` 中 `BEGIN_MARKER` / `END_MARKER` 的匹配顺序。

---

## F12 自动快照备份与一键回滚

- **任务书要求 / 验收标准**：每次写入前自动备份 `shell.nss`、`hkcu_snapshot.json` 与 `meta.json` 至 `%LOCALAPPDATA%\OpenShellMenu\backups\`，使用原子文件写入，支持按时间倒序查看与一键回滚。
- **功能描述**：给每一次修改都系上“安全带”。万一改完后右键菜单不顺眼或异常，打开备份面板点一下「一键回滚」就能恢复到修改前的状态。
- **预期效果**：每次点击「保存并应用」都会在备份目录新建一个 `bak-YYYYMMDD-HHMMSS-mmm` 文件夹，内含 `shell.nss`、`hkcu_snapshot.json` 与 `meta.json`；点击顶部「备份与回滚」按最新到最旧列出快照，点击「一键回滚」立即恢复 `current_nss` 与对应的 `HKCU` OpenWith 可见性状态，并弹出回滚成功 Toast。
- **对应源码与关键符号**：
  - `src/backup.rs`：`BackupEntry`、`RestoredSnapshot`、`BackupError`、`default_backup_dir`、`create_backup`、`write_file_atomic`、`list_backups`、`restore_backup`
  - `src/app.rs`：`ActiveDrawer::Backups`、`perform_save_and_apply`
- **前端 UI 入口 / 控件 ID**：`btn-backups`、`restore-bak-{idx}`
- **Windows 实机行为 vs 非 Windows 回退**：Windows 落在 `%LOCALAPPDATA%\OpenShellMenu\backups`；非 Windows 落在 `~/.local/share/OpenShellMenu/backups`（或临时目录）。
- **覆盖的单元测试**：`backup::tests::create_list_and_restore_backup_roundtrip`
- **当前真实状态**：`已完整接通`（待 Windows 实机验证路径权限与回滚后重新应用效果）。
- **复盘与修复定位提示**：若回滚后未生效，优先检查 `src/backup.rs::restore_backup` 返回路径及回滚后是否需要再次点击「保存并应用」将恢复后的 `.nss` 推回 `Program Files`。

---

## F13 UAC 按需提权复制、`shell.exe -restart` 与「总是以管理员运行」开关

- **任务书要求 / 验收标准**：默认普通权限启动，保存时按需通过结构化参数调用 `Start-Process -Verb RunAs` 复制暂存文件并重启 `shell.exe -restart`（零 shell 字符串拼接）；设置页提供持久化「总是以管理员运行」开关。
- **功能描述**：大多数时候普通权限即可安全预览与管理用户级设置，只有在需要把生成的 `shell.nss` 写入受保护的 `Program Files\Nilesoft Shell\` 时才弹出一次 UAC 提权确认，避免日常启动就频繁弹盾牌。
- **预期效果**：在设置页切换「总是以管理员权限运行 [ON/OFF]」会写入 `config.json` 并在下次启动时保留；点击「保存并应用」时先原子写好 `staged_shell.nss`，再按需拉起 PowerShell `Start-Process -Verb RunAs` 复制到目标路径并执行 `shell.exe -restart`。含单引号等特殊字符的路径会被安全转义，绝不发生命令注入。
- **对应源码与关键符号**：
  - `src/elevate.rs`：`CommandSpec`、`build_elevated_apply_command`、`build_restart_shell_command`、`is_elevated`、`apply_with_optional_elevation`
  - `src/app.rs`：`perform_save_and_apply`、`ActiveDrawer::Settings`
- **前端 UI 入口 / 控件 ID**：`toggle-always-admin`、`btn-save-apply`
- **Windows 实机行为 vs 非 Windows 回退**：Windows 执行真实 `Command::status()`；非 Windows 返回模拟执行说明字符串，不触发外部进程。
- **覆盖的单元测试**：`elevate::tests::elevated_command_uses_discrete_args_and_escapes_single_quotes`、`elevate::tests::restart_command_passes_restart_flag_directly`
- **当前真实状态**：`待 Windows 实机验证`（`elevate::is_elevated()` 当前返回 `false` 占位，Windows 实机需补接 `OpenProcessToken` / `GetTokenInformation` 检测以免已提权时仍重复弹 UAC）。
- **复盘与修复定位提示**：若 UAC 弹出后未覆盖目标文件，检查 `src/elevate.rs::build_elevated_apply_command` 中 `inner_script` 与本机 Nilesoft Shell 实际安装目录（当前默认 `C:\Program Files\Nilesoft Shell\`）。

---

## F14 配置持久化与 JSON 导入/导出（含 `schema_version` 校验）

- **任务书要求 / 验收标准**：支持将完整配置导出为 JSON 并从磁盘读回，严格校验 `schema_version == 1`，损坏或版本不兼容的 JSON 返回类型化错误且不崩溃。
- **功能描述**：让用户可以把自己的右键菜单整理方案保存成一份配置文件，重装系统或换电脑时一键恢复。
- **预期效果**：启动时自动读取 `%LOCALAPPDATA%\OpenShellMenu\config.json`（不存在则用默认配置）；点击「保存并应用」或「导出配置」将完整 JSON 写入该路径并弹出导出成功 Toast；点击「导入配置」从磁盘重新读取并校验 `schema_version`，若文件内容损坏或版本号不匹配会弹出明确错误 Toast，不会导致程序闪退。
- **对应源码与关键符号**：
  - `src/config_io.rs`：`ConfigIoError`、`default_config_path`、`export_config_json`、`import_config_json`、`save_config_file`、`load_config_file`
  - `src/app.rs`：`OpenShellMenuApp::new`、`perform_save_and_apply`、`ActiveDrawer::Settings`
- **前端 UI 入口 / 控件 ID**：`btn-export-json`、`btn-import-json`
- **Windows 实机行为 vs 非 Windows 回退**：两端均执行真实文件读写。
- **覆盖的单元测试**：`config_io::tests::export_and_import_roundtrip_preserves_settings`、`config_io::tests::import_rejects_unsupported_schema_version`、`config_io::tests::import_rejects_malformed_json`
- **当前真实状态**：`已完整接通`（待 Windows 实机确认自定义文件选择对话框需求，当前固定读写 `default_config_path()`）。
- **复盘与修复定位提示**：若导入失败，查看 Toast 里的 `ConfigIoError` 详细信息（`UnsupportedSchema` 或 `Json`）。

---

## F15 中英双语切换（i18n）

- **任务书要求 / 验收标准**：全界面文案、状态标签、来源标签、顶部工具栏、材质选项、Toast 与受保护原因支持中英双语实时切换。
- **功能描述**：方便中文和英文用户使用，也便于对照英文技术资料排查 Nilesoft Shell 配置项。
- **预期效果**：在设置弹窗点击 `中文` 或 `English`，所有标题、双栏表头、场景 Tab、状态筛选、三态按钮、来源标签、提示文案与受保护警告原因立即同步切换，无需重启软件。
- **对应源码与关键符号**：
  - `src/i18n.rs`：`UiStrings`、`strings`、`visibility_label`、`source_label`、`status_filter_label`、`toolbar_action_label`、`surface_effect_label`
  - `src/app.rs`：`ActiveDrawer::Settings`
- **前端 UI 入口 / 控件 ID**：`set-lang-zh`、`set-lang-en`
- **Windows 实机行为 vs 非 Windows 回退**：双平台完全一致。
- **覆盖的单元测试**：`i18n::tests::bilingual_strings_are_non_empty_and_distinct`、`i18n::tests::enum_labels_cover_all_variants`
- **当前真实状态**：`已完整接通`
- **复盘与修复定位提示**：如发现个别英文模式下残留中文错误文本，检查 `src/app.rs::perform_save_and_apply` 中的 `format!("Backup failed: ...")` 等错误前缀并迁入 `UiStrings`。

---

## F16 Gemini 深浅双主题、可选亚克力/磨砂与 `imports/theme.nss` 导出

- **任务书要求 / 验收标准**：精准实现 Gemini 深色哑光（`#131314`/`#1E1F20`/`#2F3133`/`#8AB4F8`）与浅色极简（`#F8F9FA`/`#FFFFFF`/`#DADCE0`/`#1A73E8`）双主题，并提供可选 `Matte` / `Acrylic` / `LiquidGlass` 参数预览与 `imports/theme.nss` 文件导出。
- **功能描述**：默认提供护眼高对比的哑光深色界面（也能切到清爽浅色），喜欢 Win11 磨砂/亚克力或 Liquid Glass 层次感的用户还可以自选外观材质并同步导出到 Nilesoft Shell 主题文件。
- **预期效果**：在设置弹窗切换深色哑光 / 浅色极简，整个窗口配色立即切换；切换外观材质（哑光高对比 / 磨砂亚克力 / 液态玻璃层次感）时，下方实时预览对应的 `imports/theme.nss` 配置（`effect = 0` / `2` / `3`、`opacity`、`blur`）；点击「保存并应用」时同步原子写入备份目录下的 `imports/theme.nss`。
- **对应源码与关键符号**：
  - `src/theme.rs`：`ThemePalette`、`ThemePalette::dark_matte`、`ThemePalette::light_minimal`、`ThemePalette::for_mode`、`format_hex`、`render_theme_nss`
  - `src/app.rs`：`surface_bg`、`perform_save_and_apply`、`ActiveDrawer::Settings`
- **前端 UI 入口 / 控件 ID**：`set-theme-dark`、`set-theme-light`、`set-effect-{idx}`
- **Windows 实机行为 vs 非 Windows 回退**：双平台配置生成一致；实际毛玻璃/亚克力合成效果需在 Windows 11 + Nilesoft Shell 实机确认。
- **覆盖的单元测试**：`theme::tests::dark_matte_and_light_minimal_match_locked_hex_tokens`、`theme::tests::theme_nss_respects_matte_default_and_optional_liquid_glass`
- **当前真实状态**：`已完整接通`（待 Windows 实机验证视觉效果）。
- **复盘与修复定位提示**：若导出后的 `imports/theme.nss` 未被 Nilesoft Shell 载入，检查 `shell.nss` 中是否包含 `import 'imports/theme.nss'` 及 `perform_save_and_apply` 写入的目标目录。

---

## F17 Toast 定时自动消失 / 点击关闭与固定宽防抖

- **任务书要求 / 验收标准**：保存、回滚、重扫、导入导出与报错均通过 Toast 提示，支持定时自动消失（4 秒）与点击立即关闭；三态按钮、顶部按钮与主操作按钮使用固定宽度防抖。
- **功能描述**：让用户在每次操作后都能立刻收到清晰反馈，既不会一直挡住界面，也不会因为中英文文字长短不一导致按钮左右跳动。
- **预期效果**：右下角弹出带强调色描边的提示框，点击可立即消失；超过 4 秒在下次渲染时自动清除。切换中英文或三态时，`显示/折叠/隐藏` 三段控件（总宽 `168px`，单项 `52px`）与「保存并应用」（`116px`）宽度保持稳定不抖动。
- **对应源码与关键符号**：
  - `src/app.rs`：`ToastNotice`、`OpenShellMenuApp::show_toast`、`OpenShellMenuApp::prune_expired_toast`、`render`
- **前端 UI 入口 / 控件 ID**：`toast-dismiss`
- **Windows 实机行为 vs 非 Windows 回退**：双平台一致。
- **覆盖的单元测试**：暂无（纯 UI 定时器与布局逻辑，待 Windows 实机目视验收）。
- **当前真实状态**：`已完整接通`（待 Windows 实机确认静态无交互时的定时重绘是否需追加 `cx.spawn` 4 秒唤醒定时器）。
- **复盘与修复定位提示**：若 Toast 在用户完全不移动鼠标时未在 4 秒准时自动消失，可在 `show_toast` 内补加 GPUI `cx.spawn` 异步延迟 `4s` 后触发 `cx.notify()`。

---

## 待办修复优先级清单（P0 / P1 / P2）

### P0（Windows 实机编译与核心验收）
- [ ] 在 Windows 11 本机执行 `cargo build --release`，修复任何仅在 `cfg(windows)` / GPUI 0.3.0 实机编译时暴露的细节差异。
- [ ] 按 `TESTING.md` 逐项验证 `HKCR\*\shell`、`HKCU\...\OpenWithList` 写入、`shell.nss` 托管块、`Start-Process -Verb RunAs` 提权复制、`shell.exe -restart` 及 `imports/theme.nss` 效果。
- [ ] 确认本机 Windows 构建号与 Nilesoft Shell 版本（留意 Win11 26H2 + v1.9.18 兼容 issue `#858`/`#859`）。
- [ ] 在 `src/elevate.rs::is_elevated` 中补充真实 Windows 令牌提权检测（`#[cfg(windows)]`），避免已以管理员启动时重复弹 UAC。

### P1（体验增强与交互补强）
- [ ] 接入 GPUI `EntityInputHandler` / IME 文本输入框，分别用于：实时搜索框（接通 `self.search_query`）、分组自定义名称编辑（替换当前 `*` 切换）、自定义扩展名增删输入、快捷项标题/命令/参数编辑。
- [ ] 在 `src/scanner.rs::scan_windows` 中补接 AppX 包动态枚举与更多常见扩展名（`.jpg`、`.webp` 等）的 `OpenWithList` / `OpenWithProgids` 扫描。
- [ ] 在 `src/app.rs::show_toast` 补充 4 秒 `cx.spawn` 自动刷新唤醒，确保界面静止时也能准时收起 Toast。
- [ ] 为 JSON 导入/导出补接系统原生文件选择对话框（允许用户自由选择备份/配置路径）。

### P2（发布前合规收尾）
- [ ] 公开仓库/发布前核对并替换根目录 `LICENSE` 中的 `MITNC-1.0` 官方协议原文。
- [ ] 视需求在 `build.rs` 中接入 `winres` 编译 `assets/icon.ico` 到 Windows 可执行文件资源段。


---

## 本次真机复盘修复与图标说明

- 已完成 P0-1 ~ P0-4、P1-5 ~ P1-11 与 P2-1 ~ P2-6 全部修复，核心库单元测试由 25 项扩充至 **35/35 全绿**。
- 界面文案已按「Avoid unnecessary secondary labels and descriptions. Let the layout do the explaining」精简，仅保留标题、控件名、`Protected` 风险提示与错误 Toast。
- 图标说明：`https://www.morphicons.com/`（`guillermolg00/morphicons`）是面向 React/Vue/Svelte/React Native 的 JS/TS 弹簧变形动效库，并非独立静态 SVG 图标包。Rust + GPUI 无法直接引入 JS 运行时，因此继续保留本地内联 Lucide 风格静态 SVG 图标。


### F01 只读扫描来源补充（已接入）
- **桌面空白处 (`Directory\Background\shell`)**：只读枚举 `HKCU\Software\Classes\Directory\Background\shell`（可写分级）与 `HKLM\SOFTWARE\Classes\Directory\Background\shell`（只读受保护），归入 `Desktop` 场景。
- **文件夹右键 (`Directory\shell`)**：只读枚举 `HKCU\Software\Classes\Directory\shell`（可写分级）与 `HKLM\SOFTWARE\Classes\Directory\shell`（只读受保护），归入 `Dir` 场景。
- **COM 右键扩展 (`shellex\ContextMenuHandlers`)**：只读枚举 `*`、`Directory`、`Directory\Background` 下的 `shellex\ContextMenuHandlers`（`HKCU` 与 `HKLM` 均只读识别并标注 `COM 只读`），通过纯函数 `is_clsid_or_blank_noise` 过滤空名与纯 CLSID（`{...}`）噪声，通过 `merge_menu_item` 跨场景合并去重；隐藏统一走 `shell.nss` 规则，绝不删改任何 COM 注册表键。
- **AppX 包扫描**：保持为后续可选扩展项，本轮未改动。
- **最新单元测试**：由 35 项扩充至 **38/38 全绿**（新增 `clsid_and_blank_noise_are_filtered_out`、`build_shell_menu_item_grades_hkcu_hklm_and_com_handlers`、`merge_menu_item_deduplicates_and_merges_scenes`）。


### 第二轮 Windows 双审查者 11 条修复补充
- 已全部修复 `main.rs` `open_window` `Task` 解包、`MRU` 基线防覆盖、UAC 失败零副作用保存顺序、`ensure_diff_loaded` 真实快照传入、`mark_config_dirty()` 全覆盖、回滚持久化 `config.json`、单次生成托管块与警告回传、Toast 异步定时消失、精简改名提示、`OpenWith` 重扫去重合并以及 `OpenWithProgids` 不可逆删除防护。
- 核心库单元测试由 38 项扩充至 **41/41 全绿**（新增 `merge_mru_snapshots_preserves_hidden_baseline_across_subsequent_saves`、`open_with_progids_hide_is_protected_to_prevent_irreversible_delete`、`merge_open_with_entries_dedups_by_ext_and_raw_name_and_preserves_state`）。


### 第三轮与第四轮修复补充（已落地，45/45 单测全绿）
- **第三轮 7 条修复**：补齐 `show_error_toast` 参数 `cx`、`mark_config_dirty` 改为调用 `invalidate_diff_cache` 消除递归、`plan_mru_restore` 字母槽冲突改选 `a..=z` 空闲槽位、回滚先写回 `shell.nss` 再恢复 `HKCU` 与 `config.json`、双语 `saved_with_warnings_label` / `item_source_label`（区分 `HKCU COM（只读）`）及部分成功状态同步。
- **第四轮 9 项精修**：
  1. 回滚前自动调用 `backup::create_backup_with_mru` 保存当前真实 `shell.nss` + `HKCU` 快照（`auto-before-rollback`）。
  2. `src/openwith_reg.rs` 新增 `RemoveHkcuNoOpenWithOverride`，支持在 `Show`/`Group` 下撤销非商店 `HKLM` 项此前写入的 `HKCU` `NoOpenWith` 覆盖（键或值不存在时安全跳过）。
  3. `perform_save_and_apply` 与回滚路径中的 `capture_open_with_list_snapshots`、`apply_hkcu_plan`、`restore_open_with_list_snapshot` 全部下沉至 `cx.background_executor().spawn(...)`。
  4. `src/backup.rs` 新增 `MAX_BACKUPS = 20` 与 `prune_old_backups`，每次创建新备份后自动清理最旧快照（删除失败不阻断保存）。
  5. `src/nss_parser.rs` 新增 `strip_duplicate_managed_blocks`，替换首个托管块后清理后续重复托管块并保留块间用户规则。
  6. `src/app.rs` + `src/i18n.rs` 在 Diff 预览超过 48 行时底部显示双语截断提示（`… 其余 N 行已省略` / `… N more lines omitted`）。
  7. 对真正 `Protected` 的 OpenWith 行（如商店注入 / `OpenWithProgids`）降低 `Hide` 按钮可用性并屏蔽点击，避免无效操作误导。
  8. `src/scanner.rs::is_clsid_or_blank_noise` 过滤空花括号 `"{}"` 与纯空白括号 `"{   }"`。
  9. `src/elevate.rs` 在 `is_elevated() == true` 时即使开启 `always_run_as_admin` 也直接本地原子复制，避免重复弹出 PowerShell 提权窗口。
- **留待 v0.2.0 规划项**：原生系统文件选择对话框（JSON 导入/导出路径选择）、扩展更多文件扩展名 `OpenWith` 扫描、重扫时标记失效项（不静默硬删）、AppX 动态包枚举与内联 IME 文本输入框。
- **最新单元测试**：由 41/42 项扩充至 **45/45 全绿**（本轮新增 `non_store_hklm_show_and_group_revoke_no_open_with_override`、`create_backup_prunes_oldest_entries_beyond_max_backups`、`duplicate_managed_blocks_are_collapsed_preserving_user_rules_between_them` 并扩展 `clsid_and_blank_noise_are_filtered_out`）。


### Windows 11 真机首跑反馈与单列可折叠树重构
- **布局根因定位**：顶栏「设置」点击后已出现蓝色激活边框，证实事件正常触发；真正根因是旧双栏左列缺少 `min_w_0()` 且每张 `HKLM` 卡片带两行长警告文案，撑爆左栏并把「打开方式」右栏和 380px 居中弹窗全部挤出窗口可视区。
- **单列可折叠树形重构 (`src/app.rs`)**：
  - 工作区父容器加 `flex().flex_row().flex_1().w_full().min_w_0().min_h_0().overflow_hidden()`；右侧 380px 弹窗加 `flex_none()`。
  - 主列表重构为 `.flex_1().min_w_0().min_h_0().overflow_y_scroll()` 单列可折叠树，含三个顶层可折叠节点：**顶部工具栏 (5)**（默认折叠）、**主右键菜单 (N)**（默认展开，内含顶层 `Show`/`Hide` 项与可折叠自定义分组子树）、**打开方式 › (N)**（默认展开）。
  - 根容器加 `.relative()`、Toast 加 `.max_w(px(460.0))`，确保提示始终锚定在窗口右下角可视区内。
- **去过度警告 (`src/app.rs`、`src/i18n.rs`、`src/scanner.rs`)**：
  - 主右键菜单项均通过 `shell.nss` 托管块自由控制显示/折叠/隐藏，已移除吓人的橙色边框与两行长警告，改为中性卡片边框 + 极简来源短标（`HKLM` / `HKCU` / `COM` / `shell.nss`）。
  - 仅右栏 `打开方式 ›` 中真正不可逆/受保护的条目（如商店注入、`OpenWithProgids`、纯中文/空键段）保留简洁 `受保护` / `Protected` 红/橙标并禁用 `Hide` 按钮。
  - `StatusFilter::Protected` 筛选口径同步对齐为仅匹配上述真正受保护的 `OpenWith` 项。
- **正式透明底图标 (`assets/icon.png`、`assets/icon.ico`、`build.rs`、`Cargo.toml`、`src/app.rs`)**：
  - 从用户提供的透明底源图紧致居中裁切（占画布 89.1%）导出 `512×512 RGBA` `assets/icon.png` 与 7 帧 `16/24/32/48/64/128/256` `assets/icon.ico`。
  - `Cargo.toml` 增加 Windows-only build-dependency `winres = "0.1"`，`build.rs` 在 Windows 构建时将 `assets/icon.ico` 编入可执行文件图标资源。
  - 顶栏左上角嵌入 `img("assets/icon.png").w(px(20.0)).h(px(20.0)).object_fit(ObjectFit::Contain)`。
