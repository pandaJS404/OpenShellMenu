<div align="center">

<img src="docs/images/hero-banner.jpg" alt="OpenShellMenu Banner" width="100%" />

# OpenShellMenu

**纯原生的 Windows 11 右键菜单可视化管理工具**  
基于 **Rust + GPUI (`=0.3.0`)** 构建 · 零 Explorer DLL 注入 · 零第三方 Hook 引擎 · Windows Shell API 实时读取

[![CI](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml/badge.svg)](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/pandaJS404/OpenShellMenu?display_name=tag&color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Downloads](https://img.shields.io/github/downloads/pandaJS404/OpenShellMenu/total?color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?logo=windows11&logoColor=white)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Unsafe](https://img.shields.io/badge/main%20crate-forbid(unsafe)-2E7D32)](#架构设计)
[![License](https://img.shields.io/badge/license-MITNC--1.0-blue)](LICENSE)

[**简体中文**](README.md) · [**繁體中文**](README.zh-TW.md) · [**English**](README.en.md) · [**日本語**](README.ja.md)

[**快速下载**](https://github.com/pandaJS404/OpenShellMenu/releases/latest) · [**界面预览**](#界面预览) · [**架构设计**](#架构设计) · [**本地构建**](#本地构建与测试)

</div>

---

## 为什么选择 OpenShellMenu？

| 维度 | 传统 Hook 引擎方案 | **OpenShellMenu（纯原生）** |
| --- | --- | --- |
| Explorer 注入 / DLL Hook | 需要注入 `explorer.exe`，系统更新易崩溃 | **零注入、零 Hook**，完全使用 Windows 原生机制 |
| Win11 现代菜单样式 | 往往直接替换掉 Win11 菜单与 Fluent 图标 | **完整保留 Win11 原生现代菜单与「显示更多选项」** |
| 菜单读取方式 | 依赖静态猜路径或写死软件白名单 | **独立进程调用 Shell API 实时读取**，换电脑通用 |
| 权限与安全边界 | 常驻高权限或改动 `HKLM` | **普通用户权限运行**，`HKLM` 仅在显式需要时单次 UAC |
| 备份与回滚 | 多为手工备份注册表 | **自动完整快照 + 变更摘要 + 一键回滚 / 删除 / 清空** |

---

## 界面预览

> 以下均为 Windows 11 实机运行截图。首次启动自动跟随系统深/浅色模式，支持 **中文 / English** 一键切换。

### 浅色极简模式 · 文件夹一级菜单与跨场景同步标识

<p align="center">
  <img src="docs/images/preview-light.png" alt="OpenShellMenu 浅色极简模式实机截图（文件夹一级菜单与防误触操作）" width="100%" />
</p>

### 深色哑光模式 · 「显示更多选项」经典二级菜单

<p align="center">
  <img src="docs/images/preview-dark.png" alt="OpenShellMenu 深色哑光模式实机截图（文件夹显示更多选项经典菜单）" width="100%" />
</p>

### 「打开方式」按扩展名分组筛选（真实 `SHAssocEnumHandlers` 核验）

<p align="center">
  <img src="docs/images/preview-openwith.png" alt="OpenShellMenu 文件打开方式按扩展名分组管理实机截图" width="100%" />
</p>

### 备份回滚与设置 / 检查更新

| 完整备份快照与防误触删除 | 外观切换、系统工具与 7 天节流检查更新 |
| :---: | :---: |
| <img src="docs/images/preview-backups.png" alt="OpenShellMenu 备份与一键回滚弹窗实机截图" width="100%" /> | <img src="docs/images/preview-settings.png" alt="OpenShellMenu 深色设置与检查更新弹窗实机截图" width="100%" /> |

---

## 核心特性

- **双层仿真预览**：支持 **`桌面`**、**`文件夹`**、**`文件`**、**`图片`** 及 **`+ 自定义扩展名`**（如 `.webp`、`.psd`、`.docx`），一键切换一级现代菜单与「显示更多选项」经典菜单。
- **实时 Shell API 探测（换电脑通用）**：自动调用 `IContextMenu::QueryContextMenu`、`IShellExtInit`（完整 `IDataObject`）和 `IExplorerCommand::GetTitle/GetState`，精准读取当前电脑的真实菜单条目、分组顺位、可见状态与本地化名称；内置单 CLSID 崩溃隔离与自动续跑。
- **四类原生管理能力全覆盖**：
  - **AppX / COM 扩展**：通过 `HKCU\...\Shell Extensions\Blocked` 免提权屏蔽/恢复。
  - **经典 `shell` 命令**：通过 `HKCU\Software\Classes\<scope>\shell\<verb>\LegacyDisable` **按场景独立控制**（例如只在桌面隐藏 `Git Bash` 而不影响文件夹）；恢复 `HKLM` 默认隐藏项时按需单次 UAC。
  - **「新建」子菜单（`ShellNew`）**：行内展开，采用 `ShellNew` ↔ `ShellNew.osm_disabled` 可逆重命名。
  - **「打开方式」子菜单（`OpenWithList`）**：内置 22 种常见扩展名并支持 `+` 动态添加，基于真实 MRU 快照安全隐藏与精准还原。
- **防误触与透明提示**：真实 Windows 应用图标提取缓存、右侧独立操作图标按钮、共享 CLSID 项自动显示 `N场景同步` 徽章并在操作时弹窗提示影响范围。
- **完整备份与差异预览**：应用前可逐条核对即将写入的注册表键值；仅在存在真实变更时创建含 `native_state.json` 与可读摘要的快照，支持按时间倒序浏览、**一键回滚**、**单条删除**与**一键清空**。

---

## 架构设计

OpenShellMenu 将**界面与配置逻辑**与**Win32 / COM 调用**彻底分离：主程序强制 `#![forbid(unsafe_code)]`，所有可能接触第三方 Shell 扩展 DLL 的操作都隔离在独立的 `osm-probe.exe` 子进程中。

```mermaid
flowchart LR
    UI["OpenShellMenu.exe<br/>(Rust + GPUI · #![forbid(unsafe_code)])"]
    CFG["config.json &amp; backups/<br/>(%LOCALAPPDATA%\\OpenShellMenu)"]
    PROBE["osm-probe.exe<br/>(独立隔离 COM / Shell 探测进程)"]
    SHELL["Windows 11 Shell API<br/>IContextMenu · IExplorerCommand"]
    HKCU["HKCU 注册表 (免提权)<br/>Blocked · LegacyDisable · OpenWithList"]
    HKLM["HKLM 注册表 (按需单次 UAC)<br/>ShellNew · 恢复系统默认隐藏项"]

    UI <-->|"配置 / 完整快照"| CFG
    UI -->|"--batch-scene (JSON 管道 + 崩溃续跑)"| PROBE
    PROBE -->|"Medium IL 同级激活"| SHELL
    UI -->|"差异预览后安全写入"| HKCU
    UI -.->|"仅用户显式恢复/禁用时"| HKLM
```

### 目录结构

```text
OpenShellMenu/
├── src/                        # 主程序（#![forbid(unsafe_code)]）
│   ├── main.rs                 # GPUI 入口（普通用户权限启动，与 explorer.exe 同级）
│   ├── app.rs                  # 双卡片 Studio UI、弹窗与异步任务调度
│   ├── studio_view.rs          # 纯函数视图模型（分层、去重、排序、跨场景 CLSID 分析）
│   ├── scanner.rs              # 注册表 / AppX / 自定义 ProgID 扫描与 osm-probe 调度
│   ├── blocked_reg.rs          # HKCU Blocked 与经典 shell LegacyDisable 管理
│   ├── shell_new_reg.rs        # 「新建」ShellNew 可逆重命名管理
│   ├── openwith_reg.rs         # HKCU OpenWithList MRU 快照与可逆隐藏/还原
│   ├── backup.rs               # 完整快照、变更摘要、回滚、删除与清空
│   ├── config_io.rs            # config.json 原子读写与导入导出
│   ├── elevate.rs              # 按需单次 UAC 与 Explorer 刷新
│   └── model.rs / theme.rs / i18n.rs
├── probe-helper/               # 独立隔离探测子进程（osm-probe.exe）
├── .github/                    # CI / Release 自动打包流水线与 Issue/PR 模板
├── installer/OpenShellMenu.iss # Inno Setup Windows 安装包脚本
├── assets/                     # 应用图标与 Lucide 风格 SVG 资源
└── docs/                       # 预览图、任务书与第三方许可声明
```

---

## 下载与使用

前往 [**Releases 页面**](https://github.com/pandaJS404/OpenShellMenu/releases/latest) 下载：

- **便携版**（推荐）：`OpenShellMenu-v*-win-x64-portable.zip` — 解压后保持 `OpenShellMenu.exe` 与 `osm-probe.exe` 位于同一目录，**直接以普通用户权限双击运行**。
- **安装版**：`OpenShellMenu-v*-Setup-x64.exe`（由 Release 流水线自动构建）。
- **校验文件**：`SHA256SUMS.txt`。

> 💡 **提示**：请勿将主程序设置为「始终以管理员身份运行」。Windows 11 的新版 AppX 右键扩展（如 Bandizip、终端、照片、画图、VS Code 等）注册在普通用户令牌下，保持与 `explorer.exe` 同权限才能完整读取。

---

## 本地构建与测试

### 环境要求

- Windows 11 (x64)
- Rust 工具链（`rustup` + MSVC Build Tools）

```powershell
# 1. 编译隔离探测子进程
cargo build --release --manifest-path probe-helper\Cargo.toml

# 2. 格式检查、Clippy 严格模式与全部单元测试
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --lib --no-default-features

# 3. 编译主程序（Release）并同目录运行
cargo build --release
Copy-Item -LiteralPath probe-helper\target\release\osm-probe.exe -Destination target\release\osm-probe.exe -Force
.\target\release\openshellmenu.exe
```

---

## 原生机制边界说明

1. **共享 CLSID 的 AppX / COM 项跨场景同步**：Windows 原生 `Shell Extensions\Blocked` 按 CLSID 全局生效。如果同一扩展在文件夹、文件、图片共用同一个 CLSID，隐藏后会同步生效（界面会标注 `N场景同步` 并提示影响范围）。经典 `shell` 项则完全按场景独立控制。
2. **「显示更多选项」中的部分 AppX 项**：Windows 11 经典菜单（`CDefFolderMenu`）会忽略 `HKCU\...\Blocked` 对部分 `PackagedCom` 项的拦截，因此这些项仅在一级菜单可隐藏，在经典菜单预览中会如实显示为锁定状态。

---

## 参与贡献与文档

- [更新日志 (CHANGELOG.md)](CHANGELOG.md)
- [贡献指南 (CONTRIBUTING.md)](CONTRIBUTING.md)
- [安全策略 (SECURITY.md)](SECURITY.md)
- [行为准则 (CODE_OF_CONDUCT.md)](CODE_OF_CONDUCT.md)
- [实机验收清单 (TESTING.md)](TESTING.md)
- [第三方声明 (docs/THIRD_PARTY_NOTICES.md)](docs/THIRD_PARTY_NOTICES.md)

## 许可协议

本项目采用 `MITNC-1.0` 协议开源，详见 [LICENSE](LICENSE)。
