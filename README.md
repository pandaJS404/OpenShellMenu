# OpenShellMenu

> 纯原生的 Windows 11 右键菜单可视化管理工具，基于 **Rust + GPUI (`=0.3.0`)** 构建。  
> **零 Explorer DLL 注入、零第三方 Hook 引擎、主程序 `#![forbid(unsafe_code)]`**，直接读取并无损管理 Windows 11 原生右键菜单（一级现代菜单 +「显示更多选项」经典菜单）。

## 核心特性

- **纯原生无损管理，完整保留 Win11 现代菜单**
  - **AppX / COM 扩展**：通过 `HKCU\Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked` 原生屏蔽/恢复，**无需管理员权限**。
  - **经典 `shell` 命令**：通过 `HKCU\Software\Classes\<scope>\shell\<verb>\LegacyDisable` 按场景独立隐藏/恢复（例如仅在「桌面」隐藏 `Git Bash` 而不影响「文件夹」）；恢复 `HKLM` 系统默认隐藏项时按需触发单次 UAC。
  - **「新建」子菜单（`ShellNew`）**：行内展开编辑，采用可逆重命名（`ShellNew` ↔ `ShellNew.osm_disabled`），仅在变更 `HKLM` 项时按需单次 UAC。
  - **「打开方式」子菜单（`OpenWithList`）**：内置 22 种常见扩展名并支持 `+` 动态添加任意扩展名，通过真实 MRU 快照安全隐藏与精准还原，绝不破坏 `HKLM` 或卸载预装软件。

- **Windows Shell API 实时读取（换电脑通用）**
  - 所有 Win32 / COM 调用隔离在独立子进程 **`osm-probe.exe`** 中运行（主 GUI 进程保持零 `unsafe`），单扩展崩溃自动跳过续跑，绝不拖垮主界面。
  - 通过 `IContextMenu::QueryContextMenu`、`IShellExtInit`（完整 `IDataObject`）与 `IExplorerCommand::GetTitle/GetState`，按场景实时读取当前电脑的真实菜单条目、分组顺位、可见状态与本地化名称，不依赖特定电脑软件白名单。

- **双卡片仿真预览与防误触交互**
  - 覆盖 **`桌面`**、**`文件夹`**、**`文件`**、**`图片`** 与 **`+ 自定义扩展名`**（如 `.webp`、`.psd`、`.docx` 等），支持一级菜单与「显示更多选项」自由切换。
  - 自动提取并缓存 Windows 真实应用图标，行右侧提供独立操作图标按钮防止误点；对受 Windows CLSID 机制限制会跨场景同步生效的扩展自动标注同步范围并即时提示。

- **差异预览、完整备份与一键回滚**
  - 每次应用前可在「差异预览」中逐条核对即将写入的注册表变更。
  - 存在真实变更时自动在 `%LOCALAPPDATA%\OpenShellMenu\backups\` 创建完整快照（记录本地时间与变更摘要），支持**一键回滚**、**单条删除**与**一键清空**。

- **现代桌面体验**
  - 首次启动自动跟随 Windows 深/浅色模式（Gemini Dark Matte / Light Minimal），支持中文 / English 双语切换与 JSON 配置导入导出。

---

## 目录结构

```text
OpenShellMenu/
├── src/                    # 主程序（#![forbid(unsafe_code)]）
│   ├── main.rs             # GPUI 桌面应用入口（普通用户权限启动，与 explorer.exe 同级）
│   ├── app.rs              # 双卡片 Studio UI、弹窗（差异预览/备份/设置）与异步任务调度
│   ├── studio_view.rs      # 纯函数视图模型（一级/经典分层、去重、排序、跨场景 CLSID 分析）
│   ├── scanner.rs          # 注册表/AppX/自定义 ProgID 扫描、图标提取与 osm-probe 调度
│   ├── blocked_reg.rs      # HKCU Shell Extensions\Blocked 与经典 shell LegacyDisable 管理
│   ├── shell_new_reg.rs    # 「新建」ShellNew 可逆重命名规划与应用
│   ├── openwith_reg.rs     # HKCU OpenWithList MRU 快照与可逆隐藏/还原
│   ├── backup.rs           # 完整快照存储、变更摘要、回滚、单条删除与清空
│   ├── config_io.rs        # config.json 原子读写与导入导出
│   ├── elevate.rs          # 按需单次 UAC 执行器与 Explorer 刷新
│   ├── model.rs / theme.rs / i18n.rs
├── probe-helper/           # 独立隔离的 Win32 Shell / COM 实时探测子进程（osm-probe.exe）
├── assets/                 # 应用图标与内联 SVG 资源
├── installer/              # Inno Setup 安装脚本（OpenShellMenu.iss）
└── docs/                   # 规格说明与第三方许可声明
```

---

## 本地构建与测试

### 环境要求

- Windows 11（x64）
- Rust 工具链（`rustup` + MSVC Build Tools）

### 1. 编译隔离探测组件 `osm-probe.exe`

```powershell
cargo build --release --manifest-path probe-helper\Cargo.toml
```

### 2. 运行全部单元测试与 Clippy 检查

```powershell
cargo clippy --all-targets -- -D warnings
cargo test --lib --no-default-features
```

### 3. 编译主程序（Release）并同目录运行

```powershell
cargo build --release
Copy-Item -LiteralPath probe-helper\target\release\osm-probe.exe -Destination target\release\osm-probe.exe -Force
.\target\release\openshellmenu.exe
```

> 运行时请确保 `osm-probe.exe` 与主程序位于同一目录，且**以普通用户权限启动**（与 `explorer.exe` 同级，才能完整激活和探测用户态 AppX `PackagedCom` 扩展；涉及 `HKLM` 的变更会在保存时按需弹出单次 UAC）。

---

## 原生机制边界说明

OpenShellMenu 坚持纯原生、不 Hook 资源管理器的设计，因此所有界面状态均严格与 Windows 11 真实行为保持一致：

1. **共享 CLSID 的 AppX / COM 项跨场景同步**：Windows 原生 `Shell Extensions\Blocked` 按 CLSID 生效，若同一扩展在文件夹、文件、图片共用同一个 CLSID，隐藏后会同步生效（界面会标注如 `3场景同步` 并提示影响范围）。经典 `shell` 项则按场景独立控制。
2. **「显示更多选项」中的部分 AppX 项不可单独隐藏**：Windows 11 的经典菜单（`CDefFolderMenu`）会忽略 `HKCU\...\Blocked` 对部分 `PackagedCom` 项的拦截，因此这些项仅在一级菜单可隐藏，进入「显示更多选项」时会如实显示为锁定状态。

---

## 许可协议

本项目采用 `MITNC-1.0` 协议开源，详见 [LICENSE](LICENSE) 与 [docs/THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md)。
