//! Core domain logic and Windows platform integrations for **OpenShellMenu**.
//!
//! Provides live Shell API scanning, native Windows 11 per-user CLSID blocking
//! (`HKCU\...\Blocked`), per-scene classic `shell` management, reversible `ShellNew`
//! and `OpenWithList` editing, automatic backup and rollback, JSON config import/export,
//! GitHub Releases update checking, bilingual localization, and dual-theme palette tokens.

#![forbid(unsafe_code)]

pub mod backup;
pub mod blocked_reg;
pub mod config_io;
pub mod elevate;
pub mod i18n;
pub mod model;
pub mod openwith_reg;
pub mod scanner;
pub mod shell_new_reg;
pub mod studio_view;
pub mod theme;
pub mod updater;
