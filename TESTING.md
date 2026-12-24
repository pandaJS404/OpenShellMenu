# OpenShellMenu v0.1.0 — Windows 实机验证清单

以下项目无法在无头 Linux 沙盒中完成真实系统级验证，需在 Windows 11 + Nilesoft Shell 实机上逐项确认：

## 1. 注册表与 AppX 扫描 (`src/scanner.rs`)
- [ ] 读取 `HKCR\*\shell` 与 `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.png\OpenWithList`，确认无权限报错、无崩溃。
- [ ] 核对常见项（打开、打开方式、AI 操作、Bandizip、PowerRename、Code、ViewRS、WorkBuddy、画图、截图工具、照片、商店项）的中文/英文友好名显示。
- [ ] 确认联想应用商店注入项与 Microsoft Store 查询项显示为 `HKLM 受保护` 并附带红色原因说明。

## 2. 安全 `HKCU` OpenWith 写入 (`src/openwith_reg.rs`)
- [ ] 隐藏/恢复一个 `HKCU` 项（如 `SnippingTool.exe`），确认资源管理器右键「打开方式 →」实际生效且可一键恢复。
- [ ] 验证整个流程前后 `HKLM` 无任何写入，且联想软件未被卸载。

## 3. Nilesoft Shell 托管块与重启 (`src/nss_parser.rs` & `src/elevate.rs`)
- [ ] 在原有 `shell.nss` 含自定义规则时点击「保存并应用」，确认 `// >>> OpenShellMenu BEGIN` ... `// <<< OpenShellMenu END` 之外的规则原样保留。
- [ ] 验证 `Shift + 右键` 临时显示全部隐藏项开关生效。
- [ ] 验证顶部 5 按钮（剪切/复制/重命名/共享/删除）单独隐藏/恢复生效。
- [ ] 验证目标位于 `C:\Program Files\Nilesoft Shell\` 时按需触发 UAC 提权复制并正确调用 `shell.exe -restart`。
- [ ] 在设置中开启「总是以管理员权限运行」后验证重新启动行为。

## 4. 备份与一键回滚 (`src/backup.rs`)
- [ ] 检查 `%LOCALAPPDATA%\OpenShellMenu\backups\` 下是否生成 `shell.nss`、`hkcu_snapshot.json` 与 `meta.json`。
- [ ] 在「备份与回滚」面板执行一键回滚，确认配置与 `.nss` 内容完整恢复。

## 5. GPUI 界面与视觉体验 (`src/app.rs` & `src/theme.rs`)
- [ ] 深色哑光 (`#131314`/`#1E1F20`/`#2F3133`/`#8AB4F8`) 与浅色极简 (`#F8F9FA`/`#FFFFFF`/`#DADCE0`/`#1A73E8`) 对比度与可读性检查。
- [ ] 切换外观材质（哑光 / 磨砂亚克力 / 液态玻璃层次感），检查 `imports/theme.nss` 参数预览。
- [ ] 切换中文/英文、场景 Tab、状态筛选、固定宽三态按钮（显示/折叠/隐藏）无抖动。
- [ ] Toast 提示自动消失与点击关闭。
- [ ] Windows 任务栏/窗口图标 `assets/icon.ico` 透明底边缘清晰度。
