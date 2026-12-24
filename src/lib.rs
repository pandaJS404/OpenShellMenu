//! Core domain logic and platform integrations for **OpenShellMenu v0.1.0**.
//!
//! Provides scanning, native Windows 11 per-user CLSID blocking (`HKCU\...\Blocked`),
//! safe `HKCU` OpenWith management, automatic backup and rollback, JSON config
//! import/export, bilingual localization, and dual-theme palette tokens.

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
