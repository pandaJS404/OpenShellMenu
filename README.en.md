<div align="center">

<img src="docs/images/hero-banner.jpg" alt="OpenShellMenu Banner" width="100%" />

# OpenShellMenu

**A pure native Windows 11 context-menu manager built with Rust + GPUI (`=0.3.0`).**  
Zero Explorer DLL injection · Zero third-party hook engines · Live Windows Shell API probing

[![CI](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml/badge.svg)](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/pandaJS404/OpenShellMenu?display_name=tag&color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Downloads](https://img.shields.io/github/downloads/pandaJS404/OpenShellMenu/total?color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?logo=windows11&logoColor=white)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Unsafe](https://img.shields.io/badge/main%20crate-forbid(unsafe)-2E7D32)](#architecture)
[![License](https://img.shields.io/badge/license-MITNC--1.0-blue)](LICENSE)

[**简体中文**](README.md) · [**繁體中文**](README.zh-TW.md) · [**English**](README.en.md) · [**日本語**](README.ja.md)

[**Download**](https://github.com/pandaJS404/OpenShellMenu/releases/latest) · [**Previews**](#ui-preview) · [**Architecture**](#architecture) · [**Build**](#build-from-source)

</div>

---

## Why OpenShellMenu?

| Aspect | Traditional Hook-Engine Tools | **OpenShellMenu (Pure Native)** |
| --- | --- | --- |
| Explorer Injection / DLL Hook | Injects into `explorer.exe`; fragile on OS updates | **Zero injection, zero hooks** — 100% native Windows mechanisms |
| Windows 11 Modern Menu | Often replaces Win11 menu and Fluent icons | **Preserves the native Win11 modern menu & *Show more options*** |
| Menu Discovery | Static registry guesses or hardcoded allowlists | **Live out-of-process Shell API probing**, works on any PC |
| Privileges & Safety | Always-elevated or broad `HKLM` edits | **Standard-user runtime**; on-demand single UAC only for `HKLM` |
| Backup & Rollback | Manual `.reg` exports | **Auto full snapshots + summaries + one-click rollback / delete / clear** |

---

## UI Preview

> All screenshots below are captured directly from the live Windows 11 app. Automatically follows Windows Light/Dark mode on first launch and supports **Chinese / English** UI switching.

### Light Minimal · Folder Primary Menu & Cross-Scene Sync Badges

<p align="center">
  <img src="docs/images/preview-light.png" alt="OpenShellMenu Light Minimal real screenshot (Folder primary menu and anti-misclick actions)" width="100%" />
</p>

### Dark Matte · Classic *Show more options* Secondary Menu

<p align="center">
  <img src="docs/images/preview-dark.png" alt="OpenShellMenu Dark Matte real screenshot (Folder Show more options classic menu)" width="100%" />
</p>

### *Open with* Grouped by Extension (Verified via `SHAssocEnumHandlers`)

<p align="center">
  <img src="docs/images/preview-openwith.png" alt="OpenShellMenu Open With grouped by extension real screenshot" width="100%" />
</p>

### Backup Rollback & Settings / Update Checker

| Full Snapshots & Two-Step Safe Delete | Theme, Language, Explorer Tools & 7-Day Update Check |
| :---: | :---: |
| <img src="docs/images/preview-backups.png" alt="OpenShellMenu Backups modal real screenshot" width="100%" /> | <img src="docs/images/preview-settings.png" alt="OpenShellMenu Dark Settings and Update Checker modal real screenshot" width="100%" /> |

---

## Key Features

- **Dual-layer live preview**: Covers **`Desktop`**, **`Folder`**, **`File`**, **`Image`**, and **`+ Custom Extensions`** (e.g. `.webp`, `.psd`, `.docx`), switching seamlessly between the modern primary menu and classic *Show more options*.
- **Live Shell API probing (portable across PCs)**: Calls `IContextMenu::QueryContextMenu`, `IShellExtInit` (with full `IDataObject`), and `IExplorerCommand::GetTitle/GetState` out of process to discover real items, ordering, visibility, and localized titles — with per-CLSID crash isolation and automatic continuation.
- **Four native management layers**:
  - **AppX / COM extensions**: Non-elevated block/unblock via `HKCU\...\Shell Extensions\Blocked`.
  - **Classic `shell` verbs**: **Per-scene independent** `HKCU\Software\Classes\<scope>\shell\<verb>\LegacyDisable` (e.g. hide *Git Bash* on Desktop without affecting Folder). Restoring `HKLM`-locked default-hidden verbs prompts a single on-demand UAC.
  - ***New* submenu (`ShellNew`)**: Expand inline and reversibly toggle via `ShellNew` ↔ `ShellNew.osm_disabled`.
  - ***Open with* submenu (`OpenWithList`)**: Ships with 22 common extensions plus dynamic `+` additions, backed by real MRU snapshots for lossless hide/restore.
- **Anti-misclick UX & transparency**: Cached real Windows app icons, dedicated right-side icon toggle buttons, `N scenes` sync badges on shared-CLSID items, and instant scope notifications on every toggle.
- **Full backups & diff preview**: Inspect every planned registry change before applying. Snapshots (with `native_state.json` and human-readable summaries) are only created when real changes exist, supporting **rollback**, **single delete**, and **clear all**.

---

## Architecture

OpenShellMenu strictly separates the **GUI/config layer** from **Win32/COM calls**: the main crate enforces `#![forbid(unsafe_code)]`, while all third-party shell-extension activation runs inside the isolated `osm-probe.exe` child process.

```mermaid
flowchart LR
    UI["OpenShellMenu.exe<br/>(Rust + GPUI · #![forbid(unsafe_code)])"]
    CFG["config.json &amp; backups/<br/>(%LOCALAPPDATA%\\OpenShellMenu)"]
    PROBE["osm-probe.exe<br/>(Isolated COM / Shell Probe Worker)"]
    SHELL["Windows 11 Shell API<br/>IContextMenu · IExplorerCommand"]
    HKCU["HKCU Registry (Standard User)<br/>Blocked · LegacyDisable · OpenWithList"]
    HKLM["HKLM Registry (On-Demand Single UAC)<br/>ShellNew · Restore System-Hidden Verbs"]

    UI <-->|"Config / Full Snapshots"| CFG
    UI -->|"--batch-scene (JSON pipe + crash recovery)"| PROBE
    PROBE -->|"Medium IL activation"| SHELL
    UI -->|"Apply after diff preview"| HKCU
    UI -.->|"Only on explicit user action"| HKLM
```

### Project Layout

```text
OpenShellMenu/
├── src/                        # Main app (#![forbid(unsafe_code)])
│   ├── main.rs                 # GPUI entry point (runs at standard user IL)
│   ├── app.rs                  # Dual-card Studio UI, modals, async orchestration
│   ├── studio_view.rs          # Pure view-model (layering, dedup, sort, CLSID scope)
│   ├── scanner.rs              # Registry / AppX / ProgID scanner & osm-probe runner
│   ├── blocked_reg.rs          # HKCU Blocked & classic shell LegacyDisable manager
│   ├── shell_new_reg.rs        # Reversible ShellNew rename planner/executor
│   ├── openwith_reg.rs         # HKCU OpenWithList MRU snapshots & restore
│   ├── backup.rs               # Full snapshots, summaries, rollback, delete & clear
│   ├── config_io.rs            # Atomic config.json persistence & import/export
│   ├── elevate.rs              # On-demand single UAC & Explorer refresh
│   └── model.rs / theme.rs / i18n.rs
├── probe-helper/               # Isolated Win32 Shell / COM worker (osm-probe.exe)
├── .github/                    # CI / Release workflows & Issue/PR templates
├── installer/OpenShellMenu.iss # Inno Setup Windows installer script
├── assets/                     # App icon and inline monochrome SVG icons
└── docs/                       # Visual previews, specs, and third-party notices
```

---

## Download & Usage

Download from the [**Releases page**](https://github.com/pandaJS404/OpenShellMenu/releases/latest):

- **Portable** (recommended): `OpenShellMenu-v*-win-x64-portable.zip` — extract keeping `OpenShellMenu.exe` and `osm-probe.exe` side by side, then launch as a **standard user**.
- **Installer**: `OpenShellMenu-v*-Setup-x64.exe` (built automatically by the Release workflow).
- **Checksums**: `SHA256SUMS.txt`.

> 💡 **Tip**: Do not set `OpenShellMenu.exe` to *Run as administrator*. Windows 11 per-user AppX `PackagedCom` extensions (Bandizip, Terminal, Photos, Paint, VS Code, etc.) activate under a standard-user token matching `explorer.exe`.

---

## Build from Source

### Prerequisites

- Windows 11 (x64)
- Rust toolchain (`rustup` + MSVC Build Tools)

```powershell
# 1. Build the isolated probe helper
cargo build --release --manifest-path probe-helper\Cargo.toml

# 2. Check formatting, Clippy (warnings denied), and run unit tests
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --lib --no-default-features

# 3. Build the release binary and run with osm-probe.exe alongside it
cargo build --release
Copy-Item -LiteralPath probe-helper\target\release\osm-probe.exe -Destination target\release\osm-probe.exe -Force
.\target\release\openshellmenu.exe
```

---

## Native Windows 11 Limitations

1. **Shared-CLSID AppX / COM items sync across scenes**: Windows's native `Shell Extensions\Blocked` list operates globally per CLSID. If an extension registers the same CLSID for Folder, File, and Image, hiding it applies to all of them (the UI displays an `N scenes` badge and shows the exact affected scope). Classic `shell` verbs remain strictly per-scene.
2. **AppX items inside *Show more options***: Windows 11's classic menu (`CDefFolderMenu`) bypasses `HKCU\...\Blocked` for certain `PackagedCom` verbs, so those entries can only be hidden on the primary modern menu and are honestly shown as locked inside *Show more options*.

---

## Community & Docs

- [Changelog (CHANGELOG.md)](CHANGELOG.md)
- [Contributing Guide (CONTRIBUTING.md)](CONTRIBUTING.md)
- [Security Policy (SECURITY.md)](SECURITY.md)
- [Code of Conduct (CODE_OF_CONDUCT.md)](CODE_OF_CONDUCT.md)
- [Manual QA Checklist (TESTING.md)](TESTING.md)
- [Third-Party Notices (docs/THIRD_PARTY_NOTICES.md)](docs/THIRD_PARTY_NOTICES.md)

## License

Licensed under `MITNC-1.0`. See [LICENSE](LICENSE).
