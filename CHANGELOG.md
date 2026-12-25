# 更新日志 / Changelog

All notable changes to **OpenShellMenu** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/lang/zh-CN/).

## [0.1.5] - 2026-12-25

### 新增 / Added
- **应用内一键下载更新与独立更新说明弹窗**：发现新版本时直接弹出居中的更新说明弹窗（展示版本号对比与完整可滚动更新日志，支持在 GitHub API 限流时自动拉取 `CHANGELOG.md` 兜底）；点击「立即下载并更新」可在应用内流式下载（实时进度条）并校验 `SHA256SUMS.txt`，自动识别安装版（静默覆盖升级）与便携版（解压热替换），完成后自动重启新版。
- **启动 1 分钟后自动检查更新**：改为每次打开软件 60 秒后静默检查一次更新（零启动拖慢），保留设置页「检查更新」手动立即触发。

### 修复 / Fixed
- **彻底根治「打开方式」读取不一致、隐藏不生效与跨会话恢复失效**：
  - 扫描源直接对齐 Windows Shell 真实的 `SHAssocEnumHandlers` 推荐列表，补齐通过 `OpenWithProgids` / AppX 注册的程序（如画图、截图工具、WorkBuddy 等）及真实图标，自动清理无效的 `PickerHost.exe` 系统内部残留。
  - 在 `config.json` 持久化 `open_with_mru_baselines` 恢复基线，修复重开软件后无法恢复历史隐藏项的问题；链式推演同扩展名批量隐藏/恢复的 `MRUList`，杜绝盘符槽位互相覆盖。
  - 新增可逆的 `HKCU\Software\Classes\<ProgID>\NoOpenWith` 关联覆盖（零 UAC、不破坏默认双击打开）与 `osm-probe.exe --notify-assoc`（`SHChangeNotify(SHCNE_ASSOCCHANGED)`）立即刷新资源管理器缓存。
- **彻底修复「发送到（SendTo）」等系统内置项关闭不生效**：针对 Windows 11 `shell32.dll` 豁免 `Shell Extensions\Blocked` 的内置 `HKLM` COM 处理器（如 `SendTo`、`CopyAsPathMenu`、`Open With`、`PintoStartScreen`），自动在当前用户 `HKCU` 写入/清除零 UAC 可逆的 `-{CLSID}` 覆盖键，隐藏、恢复与备份回滚即时生效。
- **修复桌面显卡控制面板等 `IObjectWithSite` 扩展漏检**：`osm-probe.exe` 探测桌面背景时通过 `IShellWindows::FindWindowSW(SWC_DESKTOP)` 向 `IExplorerCommand` 传入真实的桌面站点对象，完整识别如 `AMD Software: Adrenalin Edition` 等桌面专属扩展及其真实标题。
- **修复差异预览内部 ID 与顶部快捷栏「共享」同步**：差异预览中将 `OpenWith` 关联覆盖解析为真实扩展名与应用名并自动去重；文件/图片顶部快捷栏实时联动 `ModernSharing` 隐藏状态。

### 改进 / Changed
- **许可证与代码质量**：统一采用标准 `MIT License`；按 Google Rust 风格规范完成全仓库体检，所有子进程加入显式超时保护，临时 PowerShell 脚本改为 UTF-8 BOM 唯一命名文件。

## [0.1.4] - 2026-12-24

### 性能优化 / Performance
- **彻底消除主线程每帧磁盘 I/O**：移除图标渲染路径中的高频 `is_file()` 系统调用，改为后台启动扫描时一次性校验失效缓存，悬停、滚动与切换标签更跟手。
- **首帧零阻塞启动**：移除 `OpenShellMenuApp::new()` 在首帧显示前的同步全量注册表遍历（`Blocked` / 经典动词 / `ShellNew`），统一交由后台线程异步加载且避免重复读取。
- **保存与回滚快照异步化**：将「保存并应用」与「备份回滚」中的 `HKCU` 快照抓取移至后台线程，点击操作即时响应。

### 改进 / Changed
- **自动检查更新改为最多每 7 天一次**：在 `config.json` 中持久化 `last_update_check_ts`，7 天内启动不再拉起后台检查进程或发起网络请求；「设置」里的手动「检查更新」仍随时可用。
- **四语言 README 全面换装真机实拍截图**：移除 SVG 示意稿，替换为 5 张 150% HiDPI Windows 11 实机界面截图。

## [0.1.3] - 2026-12-24

### 新增 / Added
- **版本号展示与检查更新**：顶部标题栏新增当前版本标识（点击直达「设置」）；启动扫描完成后后台静默检查 GitHub 最新版本，发现新版本时在标题栏显示轻量提醒胶囊。
- **「设置」弹窗内置更新卡片与抗限流双通道**：支持手动「检查更新」、查看新版本更新说明预览与一键跳转下载安装包/发行页；当 `api.github.com` 在共享代理 IP 下触发匿名限流时，自动降级到免限流的 `github.com/.../releases/latest` JSON 通道。

### 改进 / Changed
- **备份删除与清空全部加入二次确认**：在备份弹窗点击单条「删除」或顶部「清空全部」时，改为原位展开「取消」与红色「确认删除 / 确认清空 (N)」防误触操作，关闭弹窗或切换操作时自动重置确认状态。
- **自动发布版本更新说明**：升级 `.github/workflows/release.yml`，发版时自动提取 `CHANGELOG.md` 对应版本说明与下载指引写入 GitHub Release。

## [0.1.2] - 2026-12-24

### 改进 / Changed
- **「打开方式」按扩展名分组筛选**：在「文件」「图片」多格式场景中展开「打开方式」时，不再将所有扩展名平铺混为一长串，改为紧凑的扩展名标签栏（默认定位 `.docx` / `.jpg`），一次只展示并编辑单个格式；顶部标签显示 `N 种格式`，搜索时仍支持跨格式检索。
- **「文件」与「图片」扩展名彻底拆分**：图片扩展名（`.png` / `.jpg` / `.jpeg` / `.webp` / `.bmp` / `.gif` 等）归属「图片」标签，不再混入「文件」标签重复计数。

### 修复 / Fixed
- **过滤 Windows 实际不显示的 `OpenWithList` 历史残留**：`osm-probe.exe` 新增 `--open-with` 模式，通过 Windows 原生 `SHAssocEnumHandlers(..., ASSOC_FILTER_RECOMMENDED)` 实时核验各扩展名真正生效的推荐应用，自动过滤已被系统屏蔽或失效的残留记录（如 `.docx` 中的 `chrome.exe`、`SuggestAssist.exe` 等），并自动获取系统本地化应用名称；启动与重新扫描时同步清理旧配置中失效的显示项，同时严格保留用户已隐藏的项目以便随时恢复。

## [0.1.1] - 2026-12-24

### 修复 / Fixed
- **移除 Release 版黑色控制台窗口**：主程序 `src/main.rs` 启用 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`，验证 PE 子系统为 `WINDOWS_GUI (2)`。
- **修复云端 CI 纯净环境测试失败**：将本机特定软件断言移至可选环境变量 `OSM_STRICT_LOCAL_APPS=1`，移除 `Cargo.toml` 冗余 `homepage` 警告。

### 改进 / Changed
- **安装向导默认简体中文与桌面图标**：内置官方 `ChineseSimplified.isl`（UTF-8 BOM），设置 `ShowLanguageDialog=no` 与 `LanguageDetectionMethod=none`，默认勾选「创建桌面快捷方式(&D)」，并通过 `runasoriginaluser` 确保安装后以普通用户权限启动。
- **清理构建脚本并补齐版本信息**：移除 `build.rs` 中废弃的 `engine/` 复制逻辑，写入 Windows PE `ProductName` / `FileDescription` / `CompanyName`。
- **完善多语言文档**：新增 `README.zh-TW.md` 与 `README.ja.md`，并升级 `README.en.md` 与 `README.md` 为完整四语言版本。

## [0.1.0] - 2026-12-24

### 新增 / Added
- **纯原生 Windows 11 右键菜单管理器**：基于 Rust + GPUI (`=0.3.0`) 构建，零 Explorer DLL 注入、零第三方 Hook 引擎，主程序严格 `#![forbid(unsafe_code)]`。
- **隔离实时探测进程 `osm-probe.exe`**：独立子进程调用 `IContextMenu::QueryContextMenu`、`IShellExtInit`（完整 `IDataObject`）和 `IExplorerCommand::GetTitle/GetState`，按场景实时读取当前电脑的真实菜单、顺位与本地化名称，并支持单 CLSID 崩溃自动跳过续跑。
- **全场景双卡片 Studio 预览**：覆盖 `桌面`、`文件夹`、`文件`、`图片` 及 `+ 自定义扩展名`（动态解析 ProgID 与 `OpenWithList`），支持一级现代菜单与「显示更多选项」经典菜单无缝切换。
- **防误触交互与真实图标**：自动提取并缓存 Windows 应用图标，行右侧提供独立操作图标按钮；跨场景共享 CLSID 扩展自动显示 `N场景同步` 标签并在操作时提示同步影响范围。
- **可逆原生管理能力**：
  - `HKCU\...\Shell Extensions\Blocked`（免提权屏蔽/恢复 AppX 与 COM 扩展）
  - 经典 `shell` 项按场景独立 `LegacyDisable`（恢复 `HKLM` 默认隐藏项时按需单次 UAC）
  - 「新建」子菜单（`ShellNew` ↔ `ShellNew.osm_disabled` 可逆重命名）
  - 「打开方式」子菜单（`OpenWithList` 真实 MRU 快照与精准还原）
- **完整备份与回滚管理**：变更前自动生成含 `native_state.json` 与中/英文摘要的完整快照，支持本地时间倒序展示、一键回滚、单条删除与一键清空。
- **外观与国际化**：启动自动跟随 Windows 深/浅色模式（Dark Matte / Light Minimal），支持中文 / English 双语切换与 JSON 配置导入导出。
