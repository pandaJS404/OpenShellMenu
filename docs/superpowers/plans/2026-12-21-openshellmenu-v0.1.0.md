# OpenShellMenu v0.1.0 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans / TDD workflow to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build and deliver **OpenShellMenu v0.1.0**, a native Rust + GPUI (`=0.3.0`) desktop visual configurator for Nilesoft Shell and the Windows user-level `OpenWith` context menu, strictly adhering to the Google Rust Style Guide, Gemini Frontend Design, and Liquid Glass UI v2 surface options, passing 3 full self-check rounds.

**Architecture:** Clean split between a platform-agnostic, thoroughly unit-tested core library (`src/lib.rs` exposing `model`, `i18n`, `theme`, `scanner`, `openwith_reg`, `nss_parser`, `backup`, `elevate`, `config_io`) and the native GPUI 0.3.0 desktop application binary (`src/main.rs`, `src/app.rs`, `src/assets.rs`). On Windows, `scanner`, `openwith_reg`, `backup`, and `elevate` interact with `HKCU` (read-only on `HKCR`/`HKLM`), AppX metadata, `%LOCALAPPDATA%\OpenShellMenu\backups\`, and `Start-Process -Verb RunAs` without shell string interpolation. On non-Windows hosts, deterministic demo datasets and simulated safe actions enable full test coverage and preview.

**Tech Stack:** Rust (edition 2021, zero `unsafe`), `gpui = "=0.3.0"`, `gpui_platform = "=0.3.0"`, `serde`, `serde_json`, `chrono`, `thiserror` (Windows: `winreg`, `windows-sys` under `[target.'cfg(windows)'.dependencies]`).

## Global Constraints

- Project name: `OpenShellMenu` v0.1.0
- License: `MITNC-1.0` (`LICENSE` at repo root + `license-file = "LICENSE"` in `Cargo.toml`, with note to verify official text before public release)
- Exact GPUI pins: `gpui = "=0.3.0"`, `gpui_platform = "=0.3.0"`
- Zero `unsafe` code (`#![forbid(unsafe_code)]`)
- Strict `user:google-rust-style-guide`: no glob imports (`use foo::*`), module-granularity imports (`imports_granularity = Module`), `expect("reason")` instead of bare `unwrap()`, doc comments on public APIs (`///`/`//!`), `#[must_use]` on pure/error-returning functions
- Zero shell string concatenation in `elevate.rs` (structured argument passing via `std::process::Command::args`)
- Never modify `HKLM` and never uninstall any Lenovo software; flag un-overridable `HKLM`/Lenovo Store items as `Protected`
- Dual theme: Gemini Dark Matte (`#131314` / `#1E1F20` / `#2F3133` / `#8AB4F8`) & Light Minimal (`#F8F9FA` / `#FFFFFF` / `#DADCE0` / `#1A73E8`), plus optional `liquid-glass-ui-v2` frosted/acrylic `effect` config parameters (`theme.rs` / `imports/theme.nss`)
- Bilingual UI (`zh-CN` / `en-US`)
- Clean source archive output: `OpenShellMenu-v0.1.0-src.zip` (excluding `target/`)

## Review Focus

1. **Managed block idempotency & preservation**: Running `nss_parser::apply_managed_block` twice with identical state must yield byte-identical output and never alter user rules outside `// >>> OpenShellMenu BEGIN` ... `// <<< OpenShellMenu END`.
2. **Special character escaping in NSS**: Menu titles, paths, and custom extension filters containing `"`, `\`, or newlines must be escaped cleanly without breaking Nilesoft Shell syntax.
3. **HKLM/Lenovo protection invariant**: `openwith_reg` must refuse direct deletion/modification of `HKLM` entries, only generating reversible `HKCU` override rules when safe and returning `Protected` with source + reason otherwise.
4. **Corrupt/incompatible config JSON & backup rollback**: `config_io::import_config` must reject unsupported `schema_version` or malformed JSON without panicking, and `backup::restore_backup` must atomically restore prior `.nss` and `HKCU` snapshot contents.
5. **Argument-safe elevation & fixed-width anti-jitter**: `elevate::build_runas_args` must pass arguments cleanly without concatenating unescaped paths into shell commands, and GPUI action rows must use fixed widths for status toggles and toast dismissal.

---

### Task 1: Project Scaffolding, License, Icons & Core Data Model

**Files:**
- Create: `OpenShellMenu/Cargo.toml`
- Create: `OpenShellMenu/rustfmt.toml`
- Create: `OpenShellMenu/build.rs`
- Create: `OpenShellMenu/LICENSE`
- Create: `OpenShellMenu/assets/icon.svg` (+ `icon.png`, `icon.ico` via Python PIL)
- Create: `OpenShellMenu/src/lib.rs`
- Create: `OpenShellMenu/src/model.rs`

- [ ] Write `model.rs` types (`MenuState`, `MenuItem`, `MenuSource`, `CustomGroup`, `ToolbarButton`, `SceneKind`, `CustomShortcut`, `GlassEffectMode`, `ThemeMode`, `Language`, `AppConfig`, `OpenWithEntry`, `ProtectionStatus`) with `serde`, `Default`, `#[must_use]`, and doc comments.
- [ ] Write unit tests for `model.rs` invariants and run them to verify RED/GREEN.

### Task 2: Bilingual Dictionary (`src/i18n.rs`) & Theme/Glass Tokens (`src/theme.rs`)

**Files:**
- Create: `OpenShellMenu/src/i18n.rs`
- Create: `OpenShellMenu/src/theme.rs`

- [ ] Write failing unit tests for `i18n` (all key strings non-empty in both `ZhCn` and `EnUs`, toggle labels, protected warnings, toast texts).
- [ ] Write failing unit tests for `theme` (exact Gemini Dark Matte & Light Minimal hex tokens, `liquid-glass-ui-v2` acrylic/matte NSS export generation with boundary guards).
- [ ] Implement `i18n.rs` and `theme.rs` to pass all tests.

### Task 3: Hybrid Scanner (`src/scanner.rs`) & Built-in Bilingual Friendly Name Dictionary

**Files:**
- Create: `OpenShellMenu/src/scanner.rs`

- [ ] Write failing unit tests covering dictionary mapping for all specified right-click items (打开, 打开方式, AI 操作, 共享对象, 设为桌面背景, 旋转, 添加到收藏夹, 压缩到, 复制文件地址, 属性, Bandizip, Clipchamp, 图像大小调整器, PowerRename, 通过QQ发送到, Code, 照片编辑, 画图编辑, 记事本编辑) and OpenWith items (ViewRS, WorkBuddy, 画图, 截图工具, 照片, 在应用商店中搜索, 搜索 Microsoft Store), deterministic demo dataset, and scene/search/status filtering.
- [ ] Implement `scanner.rs` with real Windows `HKCR`/`HKCU` + AppX scan paths under `#[cfg(windows)]` and deterministic demo dataset under `#[cfg(not(windows))]`.
- [ ] Run tests to verify GREEN.

### Task 4: Safe OpenWith Registry Manager (`src/openwith_reg.rs`)

**Files:**
- Create: `OpenShellMenu/src/openwith_reg.rs`

- [ ] Write failing unit tests covering reversible `HKCU` hide/restore operations (`OpenWithList` / `OpenWithProgids`), safe `HKCU` override plan for non-core `HKLM` items, and `Protected` flagging (never modifying `HKLM`, never uninstalling Lenovo software) for locked Lenovo App Store / system items.
- [ ] Implement `openwith_reg.rs` with `#[cfg(windows)]` real `winreg` `HKCU` operations (strictly read-only on `HKLM`) and in-memory/simulated backend for unit tests & non-Windows hosts.
- [ ] Run tests to verify GREEN.

### Task 5: Idempotent NSS Parser & Generator (`src/nss_parser.rs`)

**Files:**
- Create: `OpenShellMenu/src/nss_parser.rs`

- [ ] Write failing unit tests covering: managed block markers (`// >>> OpenShellMenu BEGIN` ... `// <<< OpenShellMenu END`), preserving user rules verbatim, idempotency across repeated applies, three-state (`Show`/`Group`/`Hide`) + custom group emission, Win11 top 5 toolbar buttons (`Cut`/`Copy`/`Rename`/`Share`/`Delete`), `key.shift()` bypass toggle, scene filters (`image`/`file`/`dir`/`desktop`/custom ext), custom shortcuts (ViewRS, Terminal, VS Code), special character escaping, and diff summary generation.
- [ ] Implement `nss_parser.rs`.
- [ ] Run tests to verify GREEN.

### Task 6: Backup & Rollback (`src/backup.rs`), Safe Elevation (`src/elevate.rs`) & Config IO (`src/config_io.rs`)

**Files:**
- Create: `OpenShellMenu/src/backup.rs`
- Create: `OpenShellMenu/src/elevate.rs`
- Create: `OpenShellMenu/src/config_io.rs`

- [ ] Write failing unit tests for backup creation (`.nss` + `HKCU` snapshot JSON), history listing (newest first), one-click restore, and pruning.
- [ ] Write failing unit tests for `elevate.rs` structured command building (no shell string concatenation, `Start-Process -Verb RunAs` PowerShell argument array safety, `shell.exe -restart`, `always_admin` setting).
- [ ] Write failing unit tests for `config_io.rs` export/import roundtrip, schema version validation, and corrupt JSON rejection.
- [ ] Implement `backup.rs`, `elevate.rs`, and `config_io.rs` to pass all tests.

### Task 7: Assets, GPUI 0.3.0 Native UI (`src/assets.rs`, `src/app.rs`, `src/main.rs`)

**Files:**
- Create: `OpenShellMenu/src/assets.rs`
- Create: `OpenShellMenu/src/app.rs`
- Create: `OpenShellMenu/src/main.rs`

- [ ] Implement `assets.rs` (`AssetSource` embedding `assets/icon.png` / `assets/icon.svg` cleanly).
- [ ] Implement `app.rs` with full GPUI 0.3.0 view:
  - Fixed-width header bar (brand title, scene tabs, search box, status filter, dual theme toggle, language toggle, settings/backup/diff drawer switches)
  - Dual-column item list: main context menu items (left) & `OpenWith →` items (right) with source tags (`shell.nss` / `HKCU` / `HKLM 受保护`), fixed-width three-state segmented toggle (`Show` / `Group` / `Hide`), group assignment, and red warning note for `Protected` items
  - Custom submenu group manager (create, rename, delete, move up/down)
  - Win11 top 5 toolbar button switches (`Cut` / `Copy` / `Rename` / `Share` / `Delete`) & `Shift + Right-Click` show-all toggle
  - Custom shortcut manager (pre-seeded with ViewRS, Terminal, VS Code; add/edit/delete)
  - Live NSS diff preview drawer, Backup history & one-click rollback panel, Settings panel (language, theme, glass/acrylic `effect` mode, always run as admin, JSON import/export)
  - Auto-dismissing Toast with click-to-close
- [ ] Implement `main.rs` wiring `gpui_platform::application()` and `WindowOptions`.

### Task 8: Docs (`README.md`, `TESTING.md`) & Three Full Self-Check Rounds + Source Archive

**Files:**
- Create: `OpenShellMenu/README.md`
- Create: `OpenShellMenu/TESTING.md`
- Output: `/working_dir/c_e0f1c60c0b8fe61c/artifacts/file_generation/ttl=63d/output/OpenShellMenu-v0.1.0-src.zip`

- [ ] Round 1: Google Rust Style Guide & safety audit (`unsafe`, glob imports, bare `unwrap()`, docs, `#[must_use]`, shell injection), `cargo fmt --check`, `cargo clippy`.
- [ ] Round 2: Complete 15-item specification & `cfg(windows)`/`cfg(not(windows))` audit.
- [ ] Round 3: Code review check, final `cargo test` + `cargo check` (recording exact results), fix any issues found, build clean `OpenShellMenu-v0.1.0-src.zip` excluding `target/`.
