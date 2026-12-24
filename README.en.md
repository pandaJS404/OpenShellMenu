<div align="center">

<img src="docs/images/hero-banner.jpg" alt="OpenShellMenu Banner" width="100%" />

# OpenShellMenu

**Pure native Windows 11 context-menu manager built with Rust + GPUI (`=0.3.0`).**  
Zero Explorer DLL injection · Zero third-party hook engines · Live Shell API probing

[![CI](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml/badge.svg)](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/pandaJS404/OpenShellMenu?display_name=tag&color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Downloads](https://img.shields.io/github/downloads/pandaJS404/OpenShellMenu/total?color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?logo=windows11&logoColor=white)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![License](https://img.shields.io/badge/license-MITNC--1.0-blue)](LICENSE)

[**Download**](https://github.com/pandaJS404/OpenShellMenu/releases/latest) · [**简体中文**](README.md) · [**Contributing**](CONTRIBUTING.md) · [**Security**](SECURITY.md)

</div>

## Features

- **Native & lossless**: Preserves the Windows 11 modern context menu and *Show more options* without hooking `explorer.exe`.
- **Out-of-process live probing (`osm-probe.exe`)**: Calls `IContextMenu::QueryContextMenu`, `IShellExtInit` (with full `IDataObject`), and `IExplorerCommand::GetTitle/GetState` with per-CLSID crash recovery while keeping the main crate strictly `#![forbid(unsafe_code)]`.
- **Full scene coverage**: `Desktop`, `Folder`, `File`, `Image`, and dynamic `+` custom extensions (with ProgID & `OpenWithList` discovery).
- **Four native management layers**:
  - `HKCU\...\Shell Extensions\Blocked` for AppX / COM extensions (no elevation required).
  - Per-scene classic `shell` verb `LegacyDisable` overrides (on-demand single UAC only when restoring `HKLM`-locked verbs).
  - Reversible `ShellNew` ↔ `ShellNew.osm_disabled` renames for the *New* submenu.
  - Snapshot-backed `HKCU\...\OpenWithList` MRU management for *Open with*.
- **Full backups & diffs**: Preview exact registry changes before saving, auto-snapshot with human-readable summaries, one-click rollback, single delete, and clear all.
- **Themes & i18n**: Follows Windows Light/Dark mode on startup with Simplified Chinese and English UI.

## Quick Build

```powershell
cargo build --release --manifest-path probe-helper\Cargo.toml
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --lib --no-default-features
cargo build --release
Copy-Item -LiteralPath probe-helper\target\release\osm-probe.exe -Destination target\release\osm-probe.exe -Force
.\target\release\openshellmenu.exe
```

## License

Licensed under `MITNC-1.0` (`LICENSE`). See [docs/THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md).
