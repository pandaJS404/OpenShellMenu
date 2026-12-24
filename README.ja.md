<div align="center">

<img src="docs/images/hero-banner.jpg" alt="OpenShellMenu Banner" width="100%" />

# OpenShellMenu

**Rust + GPUI (`=0.3.0`) で構築された、純ネイティブな Windows 11 右クリックメニュー管理ツール**  
Explorer DLL インジェクションゼロ · サードパーティ製フックエンジン不要 · Windows Shell API によるリアルタイム読み取り

[![CI](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml/badge.svg)](https://github.com/pandaJS404/OpenShellMenu/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/pandaJS404/OpenShellMenu?display_name=tag&color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Downloads](https://img.shields.io/github/downloads/pandaJS404/OpenShellMenu/total?color=1A73E8)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?logo=windows11&logoColor=white)](https://github.com/pandaJS404/OpenShellMenu/releases)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Unsafe](https://img.shields.io/badge/main%20crate-forbid(unsafe)-2E7D32)](#アーキテクチャ)
[![License](https://img.shields.io/badge/license-MITNC--1.0-blue)](LICENSE)

[**简体中文**](README.md) · [**繁體中文**](README.zh-TW.md) · [**English**](README.en.md) · [**日本語**](README.ja.md)

[**ダウンロード**](https://github.com/pandaJS404/OpenShellMenu/releases/latest) · [**プレビュー**](#ui-プレビュー) · [**アーキテクチャ**](#アーキテクチャ) · [**ビルド方法**](#ソースからのビルド)

</div>

---

## なぜ OpenShellMenu なのか？

| 項目 | 従来のフックエンジン方式 | **OpenShellMenu（純ネイティブ）** |
| --- | --- | --- |
| Explorer インジェクション / DLL フック | `explorer.exe` に注入し、OS 更新で不安定になりやすい | **インジェクション・フック完全不要**、Windows 標準機構のみ使用 |
| Win11 モダンメニュー | モダンメニューや Fluent アイコンを置き換えてしまう | **ネイティブな Win11 モダンメニューと「その他のオプションを確認」をそのまま保持** |
| メニュー検出 | 静的レジストリ推測や固定ホワイトリスト | **分離プロセスで Shell API を直接呼び出し**、どの PC でも動作 |
| 権限と安全性 | 常時管理者権限や広範囲な `HKLM` 変更 | **標準ユーザー権限で動作**、`HKLM` は必要時のみ単発 UAC |
| バックアップと復元 | 手動での `.reg` エクスポート | **自動フルスナップショット・変更要約・ワンクリック復元 / 削除 / 全消去** |

---

## UI プレビュー

> 以下はすべて Windows 11 実機で撮影したスクリーンショットです。初回起動時にシステムのライト/ダークテーマへ自動追従し、**中国語 / 英語** の切り替えに対応しています。

### ライトモード · フォルダーメインメニューとシーン同期バッジ

<p align="center">
  <img src="docs/images/preview-light.png" alt="OpenShellMenu ライトモード実機スクリーンショット" width="100%" />
</p>

### ダークモード · 「その他のオプションを確認」クラシックメニュー

<p align="center">
  <img src="docs/images/preview-dark.png" alt="OpenShellMenu ダークモード クラシックメニュー実機スクリーンショット" width="100%" />
</p>

### 「プログラムから開く」拡張子別グループ表示（`SHAssocEnumHandlers` 実測検証）

<p align="center">
  <img src="docs/images/preview-openwith.png" alt="OpenShellMenu プログラムから開く 拡張子別グループ実機スクリーンショット" width="100%" />
</p>

### バックアップ復元 & 設定 / アップデート確認

| フルスナップショットと 2 段階削除確認 | テーマ切替・システム操作・7 日間隔アップデート確認 |
| :---: | :---: |
| <img src="docs/images/preview-backups.png" alt="OpenShellMenu バックアップ復元ダイアログ実機スクリーンショット" width="100%" /> | <img src="docs/images/preview-settings.png" alt="OpenShellMenu 設定・アップデート確認ダイアログ実機スクリーンショット" width="100%" /> |

---

## 主な機能

- **2 層ライブプレビュー**：**`デスクトップ`**・**`フォルダー`**・**`ファイル`**・**`画像`**・**`+ カスタム拡張子`**（`.webp` / `.psd` / `.docx` など）に対応し、モダンメニューとクラシックメニューをワンクリックで切り替え可能。
- **Shell API リアルタイム検出（PC 依存なし）**：`IContextMenu::QueryContextMenu`、`IShellExtInit`（完全な `IDataObject`）、`IExplorerCommand::GetTitle/GetState` を別プロセスから呼び出し、実際の項目・並び順・表示状態・ローカライズ名を取得。個別の CLSID がクラッシュしても自動スキップして継続します。
- **4 種類のネイティブ管理**：
  - **AppX / COM 拡張**：`HKCU\...\Shell Extensions\Blocked` により管理者権限なしで非表示・復元。
  - **クラシック `shell` コマンド**：`HKCU\Software\Classes\<scope>\shell\<verb>\LegacyDisable` により**シーンごとに独立制御**（例：デスクトップのみ *Git Bash* を非表示）。`HKLM` 側の既定非表示項目を復元する場合のみ単発 UAC を表示。
  - **「新規作成」サブメニュー（`ShellNew`）**：行内展開し、`ShellNew` ↔ `ShellNew.osm_disabled` の可逆リネームで管理。
  - **「プログラムから開く」（`OpenWithList`）**：標準 22 拡張子＋任意の `+` 追加に対応し、MRU スナップショットから完全に復元可能。
- **誤操作防止と透明性**：Windows 実アプリアイコンの自動キャッシュ、右側の独立したトグルアイコンボタン、共有 CLSID 項目への同期バッジ・影響範囲通知を搭載。
- **差分プレビューと完全バックアップ**：適用前にすべてのレジストリ変更を確認可能。実際の変更時のみ `native_state.json` と要約付きのスナップショットを自動保存し、**復元・個別削除・全消去**に対応。

---

## アーキテクチャ

```mermaid
flowchart LR
    UI["OpenShellMenu.exe<br/>(Rust + GPUI · #![forbid(unsafe_code)])"]
    CFG["config.json &amp; backups/<br/>(%LOCALAPPDATA%\\OpenShellMenu)"]
    PROBE["osm-probe.exe<br/>(分離 COM / Shell 検出プロセス)"]
    SHELL["Windows 11 Shell API<br/>IContextMenu · IExplorerCommand"]
    HKCU["HKCU レジストリ (標準権限)<br/>Blocked · LegacyDisable · OpenWithList"]
    HKLM["HKLM レジストリ (必要時のみ UAC)<br/>ShellNew · システム既定非表示項目の復元"]

    UI <-->|"設定 / フルスナップショット"| CFG
    UI -->|"--batch-scene (JSON パイプ + クラッシュ復旧)"| PROBE
    PROBE -->|"Medium IL での起動"| SHELL
    UI -->|"差分確認後に安全書き込み"| HKCU
    UI -.->|"ユーザーの明示操作時のみ"| HKLM
```

---

## ダウンロードと使い方

[**Releases ページ**](https://github.com/pandaJS404/OpenShellMenu/releases/latest) からダウンロードできます：

- **ポータブル版**（推奨）：`OpenShellMenu-v*-win-x64-portable.zip` — `OpenShellMenu.exe` と `osm-probe.exe` を同じフォルダーに展開し、**標準ユーザー権限でそのまま起動**してください。
- **インストーラー版**：`OpenShellMenu-v*-Setup-x64.exe`（Release ワークフローで自動ビルド）。
- **チェックサム**：`SHA256SUMS.txt`。

> 💡 **注意**：「管理者として実行」は設定しないでください。Windows 11 のユーザー単位 AppX `PackagedCom` 拡張は `explorer.exe` と同じ標準ユーザー権限（Medium IL）でしか正しく検出できません。

---

## ソースからのビルド

### 必要環境

- Windows 11 (x64)
- Rust ツールチェーン（`rustup` + MSVC Build Tools）

```powershell
# 1. 分離プローブヘルパーのビルド
cargo build --release --manifest-path probe-helper\Cargo.toml

# 2. フォーマット確認・Clippy・全ユニットテスト
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --lib --no-default-features

# 3. リリースビルドと起動
cargo build --release
Copy-Item -LiteralPath probe-helper\target\release\osm-probe.exe -Destination target\release\osm-probe.exe -Force
.\target\release\openshellmenu.exe
```

---

## Windows 11 ネイティブ仕様上の制約

1. **共有 CLSID の AppX / COM 項目はシーン横断で同期されます**：Windows 標準の `Shell Extensions\Blocked` は CLSID 単位でグローバルに効きます。同じ CLSID が複数シーンに登録されている場合、非表示にすると同時に反映されます（UI 上に同期バッジと通知が表示されます）。クラシック `shell` コマンドはシーンごとに独立して制御できます。
2. **「その他のオプションを確認」内の一部 AppX 項目**：Windows 11 のクラシックメニュー（`CDefFolderMenu`）は一部 `PackagedCom` 拡張に対して `HKCU\...\Blocked` を参照しないため、モダンメニューでのみ非表示にでき、クラシックメニュー側ではロック表示となります。

---

## コミュニティとドキュメント

- [変更履歴 (CHANGELOG.md)](CHANGELOG.md)
- [コントリビュートガイド (CONTRIBUTING.md)](CONTRIBUTING.md)
- [セキュリティポリシー (SECURITY.md)](SECURITY.md)
- [行動規範 (CODE_OF_CONDUCT.md)](CODE_OF_CONDUCT.md)
- [実機検証チェックリスト (TESTING.md)](TESTING.md)
- [サードパーティライセンス (docs/THIRD_PARTY_NOTICES.md)](docs/THIRD_PARTY_NOTICES.md)

## ライセンス

`MITNC-1.0` ライセンスのもとで公開されています。詳細は [LICENSE](LICENSE) をご覧ください。
