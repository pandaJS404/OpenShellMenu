<div align="center">

<img src="docs/images/hero-banner.jpg" alt="OpenShellMenu Banner" width="100%" />

# OpenShellMenu

**純原生的 Windows 11 右鍵選單視覺化管理工具**  
基於 **Rust + GPUI (`=0.3.0`)** 建置 · 零 Explorer DLL 注入 · 零第三方 Hook 引擎 · Windows Shell API 即時讀取

[![CI](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml/badge.svg)](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/pandaJS404/OpenShellMenu?display_name=tag&color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Downloads](https://img.shields.io/github/downloads/pandaJS404/OpenShellMenu/total?color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?logo=windows11&logoColor=white)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Unsafe](https://img.shields.io/badge/main%20crate-forbid(unsafe)-2E7D32)](#架構設計)
[![License](https://img.shields.io/badge/license-MITNC--1.0-blue)](LICENSE)

[**简体中文**](README.md) · [**繁體中文**](README.zh-TW.md) · [**English**](README.en.md) · [**日本語**](README.ja.md)

[**快速下載**](https://github.com/pandaJS404/OpenShellMenu/releases/latest) · [**介面預覽**](#介面預覽) · [**架構設計**](#架構設計) · [**本機建置**](#本機建置與測試)

</div>

---

## 為什麼選擇 OpenShellMenu？

| 面向 | 傳統 Hook 引擎方案 | **OpenShellMenu（純原生）** |
| --- | --- | --- |
| Explorer 注入 / DLL Hook | 需要注入 `explorer.exe`，系統更新易當機 | **零注入、零 Hook**，完全採用 Windows 原生機制 |
| Win11 現代選單樣式 | 往往直接取代 Win11 選單與 Fluent 圖示 | **完整保留 Win11 原生現代選單與「顯示其他選項」** |
| 選單讀取方式 | 依賴靜態猜測路徑或寫死軟體白名單 | **獨立行程呼叫 Shell API 即時讀取**，換電腦通用 |
| 權限與安全邊界 | 常駐高權限或大量修改 `HKLM` | **一般使用者權限執行**，`HKLM` 僅於必要時按需單次 UAC |
| 備份與還原 | 多需手動匯出登錄檔 | **自動完整快照 + 變更摘要 + 一鍵還原 / 刪除 / 清空** |

---

## 介面預覽

> 以下均為 Windows 11 實機執行截圖。首次啟動自動跟隨系統深/淺色模式，支援 **中文 / English** 一鍵切換。

### 淺色極簡模式 · 資料夾主選單與跨場景同步標示

<p align="center">
  <img src="docs/images/preview-light.png" alt="OpenShellMenu 淺色極簡模式實機截圖" width="100%" />
</p>

### 深色霧面模式 · 「顯示其他選項」經典二級選單

<p align="center">
  <img src="docs/images/preview-dark.png" alt="OpenShellMenu 深色霧面模式經典選單實機截圖" width="100%" />
</p>

### 「開啟檔案」依副檔名分組篩選（`SHAssocEnumHandlers` 即時核驗）

<p align="center">
  <img src="docs/images/preview-openwith.png" alt="OpenShellMenu 開啟檔案依副檔名分組實機截圖" width="100%" />
</p>

### 完整備份還原與設定 / 檢查更新

| 完整備份快照與防誤觸刪除 | 主題切換、系統工具與 7 天節流檢查更新 |
| :---: | :---: |
| <img src="docs/images/preview-backups.png" alt="OpenShellMenu 備份與還原視窗實機截圖" width="100%" /> | <img src="docs/images/preview-settings.png" alt="OpenShellMenu 設定與檢查更新視窗實機截圖" width="100%" /> |

---

## 核心特色

- **雙層即時預覽**：支援 **`桌面`**、**`資料夾`**、**`檔案`**、**`圖片`** 與 **`+ 自訂副檔名`**（如 `.webp`、`.psd`、`.docx`），一鍵切換主選單與「顯示其他選項」經典選單。
- **Shell API 即時偵測（跨電腦通用）**：透過 `IContextMenu::QueryContextMenu`、`IShellExtInit`（完整 `IDataObject`）與 `IExplorerCommand::GetTitle/GetState` 即時讀取真實項目、順序、可見狀態與在地化名稱；內建單一 CLSID 當機隔離與自動續跑。
- **四大原生管理能力**：
  - **AppX / COM 擴充**：透過 `HKCU\...\Shell Extensions\Blocked` 免提權封鎖/還原。
  - **經典 `shell` 命令**：透過 `HKCU\Software\Classes\<scope>\shell\<verb>\LegacyDisable` **依場景獨立控制**（例如僅在桌面隱藏 `Git Bash` 而不影響資料夾）；還原 `HKLM` 系統預設隱藏項目時按需觸發單次 UAC。
  - **「新增」子選單（`ShellNew`）**：行內展開，採用 `ShellNew` ↔ `ShellNew.osm_disabled` 可逆重新命名。
  - **「開啟檔案」子選單（`OpenWithList`）**：內建 22 種常見副檔名並支援 `+` 動態新增，基於真實 MRU 快照安全隱藏與精準還原。
- **防誤觸與透明提示**：自動擷取並快取 Windows 真實圖示、右側獨立圖示按鈕、共用 CLSID 項目自動顯示同步徽章並即時提示影響範圍。
- **完整備份與差異預覽**：套用前逐筆檢視預計寫入的登錄機碼；僅在有實際變更時建立含 `native_state.json` 與可讀摘要的快照，支援**一鍵還原**、**單筆刪除**與**一鍵清空**。

---

## 架構設計

```mermaid
flowchart LR
    UI["OpenShellMenu.exe<br/>(Rust + GPUI · #![forbid(unsafe_code)])"]
    CFG["config.json &amp; backups/<br/>(%LOCALAPPDATA%\\OpenShellMenu)"]
    PROBE["osm-probe.exe<br/>(獨立隔離 COM / Shell 偵測行程)"]
    SHELL["Windows 11 Shell API<br/>IContextMenu · IExplorerCommand"]
    HKCU["HKCU 登錄檔 (免提權)<br/>Blocked · LegacyDisable · OpenWithList"]
    HKLM["HKLM 登錄檔 (按需單次 UAC)<br/>ShellNew · 還原系統預設隱藏項目"]

    UI <-->|"設定 / 完整快照"| CFG
    UI -->|"--batch-scene (JSON 管道 + 當機續跑)"| PROBE
    PROBE -->|"Medium IL 同級啟用"| SHELL
    UI -->|"差異預覽後安全寫入"| HKCU
    UI -.->|"僅於使用者明確操作時"| HKLM
```

---

## 下載與使用

前往 [**Releases 頁面**](https://github.com/pandaJS404/OpenShellMenu/releases/latest) 下載：

- **可攜版**（推薦）：`OpenShellMenu-v*-win-x64-portable.zip` — 解壓縮後保持 `OpenShellMenu.exe` 與 `osm-probe.exe` 位於同一目錄，**以一般使用者權限直接執行**。
- **安裝版**：`OpenShellMenu-v*-Setup-x64.exe`（由 Release 流水線自動建置）。
- **校驗檔**：`SHA256SUMS.txt`。

> 💡 **提示**：請勿將主程式設為「以系統管理員身分執行」。Windows 11 新版 AppX `PackagedCom` 擴充註冊於一般使用者權杖下，與 `explorer.exe` 同權限才能完整讀取。

---

## 本機建置與測試

```powershell
# 1. 建置獨立偵測子行程
cargo build --release --manifest-path probe-helper\Cargo.toml

# 2. 格式檢查、Clippy 嚴格模式與全部單元測試
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --lib --no-default-features

# 3. 建置主程式 (Release) 並與 osm-probe.exe 同目錄執行
cargo build --release
Copy-Item -LiteralPath probe-helper\target\release\osm-probe.exe -Destination target\release\osm-probe.exe -Force
.\target\release\openshellmenu.exe
```

---

## 原生機制邊界說明

1. **共用 CLSID 的 AppX / COM 項目跨場景同步**：Windows 原生 `Shell Extensions\Blocked` 依 CLSID 全域生效；若同一擴充於資料夾、檔案、圖片共用同一 CLSID，隱藏後將同步生效（介面會標示同步數量並提示影響範圍）。經典 `shell` 項目則可依場景完全獨立控制。
2. **「顯示其他選項」內的部分 AppX 項目**：Windows 11 經典選單（`CDefFolderMenu`）會忽略 `HKCU\...\Blocked` 對部分 `PackagedCom` 項目的攔截，因此僅可於主選單隱藏，在經典選單預覽中會如實顯示為鎖定狀態。

---

## 參與貢獻與文件

- [更新日誌 (CHANGELOG.md)](CHANGELOG.md)
- [貢獻指南 (CONTRIBUTING.md)](CONTRIBUTING.md)
- [安全性政策 (SECURITY.md)](SECURITY.md)
- [行為準則 (CODE_OF_CONDUCT.md)](CODE_OF_CONDUCT.md)
- [實機驗收清單 (TESTING.md)](TESTING.md)
- [第三方授權聲明 (docs/THIRD_PARTY_NOTICES.md)](docs/THIRD_PARTY_NOTICES.md)

## 授權條款

本專案採用 `MITNC-1.0` 授權，詳見 [LICENSE](LICENSE)。
