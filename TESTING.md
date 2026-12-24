# OpenShellMenu v0.1.0 — Windows 11 实机验收清单

以下清单用于在 Windows 11 实机上逐项验证纯原生架构的全部功能：

## 1. 启动权限与实时探测 (`src/main.rs` & `probe-helper/`)
- [ ] 直接以**普通用户权限**双击 `OpenShellMenu.exe` 启动（不应主动弹出 UAC）。
- [ ] 确认同目录存在 `osm-probe.exe`，启动后数秒内完成 `桌面` / `文件夹` / `文件` / `图片` 4 个场景的实时探测。
- [ ] 确认界面首次启动自动跟随 Windows 深/浅色主题，无暗→亮闪烁。

## 2. 场景与双层菜单准确性 (`src/scanner.rs` & `src/studio_view.rs`)
- [ ] **桌面**：一级菜单含 `查看`、`排序方式`、`刷新`、`撤销`、`新建`、`显示设置`、`个性化` 及当前系统可见 AppX 扩展；「显示更多选项」无重复项。
- [ ] **文件夹**：一级菜单与真实资源管理器一致；点击「显示更多选项」可见 `授予访问权限`（而非 `共享`），`重命名` 位于 `属性` 之前。
- [ ] **文件 & 图片**：一级菜单可展开「打开方式 ›」直接编辑；「显示更多选项」可见 `共享`（而非 `授予访问权限`）、文件类型专属项（如 `ImageResizer`、第三方编辑器等）。
- [ ] **`+` 自定义扩展名**：新增任意扩展名（如 `.psd`、`.docx`）后自动扫描 ProgID 与 `OpenWithList` 并执行实时探测。

## 3. 原生隐藏/恢复与跨场景范围提示 (`src/blocked_reg.rs` & `src/shell_new_reg.rs`)
- [ ] **AppX / COM 扩展**：点击右侧图标隐藏/恢复后检查「差异预览」中 `HKCU\...\Shell Extensions\Blocked` 计划；跨场景共享 CLSID 项应显示「`N场景同步`」并在顶部 Toast 提示同步范围。
- [ ] **经典 `shell` 项**：在「桌面」隐藏 `Git Bash` 等项后，确认不影响「文件夹」同名项。
- [ ] **「新建」子菜单**：展开「新建 ›」隐藏/恢复某项后，仅在变更涉及 `HKLM` 时触发单次 UAC（可逆重命名 `ShellNew` ↔ `ShellNew.osm_disabled`）。
- [ ] **「打开方式」子菜单**：隐藏/恢复 `HKCU` `OpenWithList` 条目并验证可精准还原。

## 4. 备份、回滚与清理 (`src/backup.rs`)
- [ ] 保存无变更时不产生重复空快照。
- [ ] 存在真实变更时在 `%LOCALAPPDATA%\OpenShellMenu\backups\` 生成含 `native_state.json` 的完整快照。
- [ ] 备份弹窗按本地时间倒序显示变更摘要，支持滚动浏览、「回滚」、「删除」单条与「清空全部」。

## 5. UI 交互与主题 (`src/app.rs` & `src/theme.rs`)
- [ ] 切换深色哑光（Dark Matte）/ 浅色极简（Light Minimal）及中文 / English 双语显示正常。
- [ ] JSON 导入导出可用，错误 JSON 提示明确且不破坏现有配置。
