//! Reversible `ShellNew` submenu item management for Windows 11 ("New → ...").
//!
//! Zero `unsafe`. Hides a `ShellNew` entry by renaming its registry subkey from
//! `ShellNew` to `ShellNew.osm_disabled` (preserving all values, `Config` subkeys,
//! and file associations). Restoring renames it back to `ShellNew`.
//!
//! - User-level (`HKCU`) changes run silently without elevation.
//! - Machine-level (`HKLM`) changes trigger a **single UAC prompt** only when at
//!   least one `HKLM` `ShellNew` child was actually modified on save.

use std::collections::{HashMap, HashSet};

use crate::model::{MenuItem, MenuVisibility};

/// Subkey name used when a `ShellNew` entry is reversibly disabled.
pub const DISABLED_SHELL_NEW_NAME: &str = "ShellNew.osm_disabled";

/// Registry hive hosting a `ShellNew` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShellNewHive {
    /// `HKEY_CURRENT_USER` (no elevation required).
    Hkcu,
    /// `HKEY_LOCAL_MACHINE` (requires one UAC prompt on save).
    Hklm,
}

impl ShellNewHive {
    /// Returns the full PowerShell `Registry::` hive name.
    #[must_use]
    pub const fn full_name(self) -> &'static str {
        match self {
            Self::Hkcu => "HKEY_CURRENT_USER",
            Self::Hklm => "HKEY_LOCAL_MACHINE",
        }
    }

    /// Returns the short display prefix (`HKCU` / `HKLM`).
    #[must_use]
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Hkcu => "HKCU",
            Self::Hklm => "HKLM",
        }
    }
}

/// Location and current state of one concrete `ShellNew` (or disabled) registry key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellNewKeyLoc {
    /// Owning registry hive.
    pub hive: ShellNewHive,
    /// Relative parent subkey under the hive (e.g. `SOFTWARE\Classes\.docx\Word.Document.12`).
    pub parent_subkey: String,
    /// `true` when currently named `ShellNew.osm_disabled`.
    pub is_disabled: bool,
}

/// Read-only snapshot of all discovered `ShellNew` / `ShellNew.osm_disabled` keys grouped by
/// lowercase dotted extension (e.g. `".docx"`, `".zip"`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellNewSnapshot {
    /// Map from lowercase dotted extension to all concrete key locations for that extension.
    pub by_ext: HashMap<String, Vec<ShellNewKeyLoc>>,
}

/// A planned reversible rename between `ShellNew` and `ShellNew.osm_disabled`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellNewChange {
    /// Target registry hive.
    pub hive: ShellNewHive,
    /// Relative parent subkey under the hive.
    pub parent_subkey: String,
    /// Dotted extension (e.g. `".docx"`).
    pub ext: String,
    /// Human-readable child label shown in Diff preview.
    pub label: String,
    /// `true` to rename `ShellNew` → `ShellNew.osm_disabled`; `false` to restore.
    pub hide: bool,
}

/// Converts a child item `raw_key` (e.g. `"shellnew_docx"`) to its lowercase dotted extension
/// (e.g. `Some(".docx")`).
#[must_use]
pub fn ext_from_child_raw_key(raw_key: &str) -> Option<String> {
    let ext = raw_key.trim().to_ascii_lowercase();
    let suffix = ext.strip_prefix("shellnew_")?;
    if suffix.is_empty()
        || !suffix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    Some(format!(".{suffix}"))
}

/// Returns `true` when `ext` currently has at least one disabled key in `snap` and no active keys.
#[must_use]
pub fn is_ext_disabled(snap: &ShellNewSnapshot, ext: &str) -> bool {
    let key = ext.trim().to_ascii_lowercase();
    let Some(locs) = snap.by_ext.get(&key) else {
        return false;
    };
    !locs.is_empty() && locs.iter().all(|l| l.is_disabled)
}

/// Returns `true` when `ext` has at least one concrete `ShellNew` key in `snap` that can be toggled.
#[must_use]
pub fn can_toggle_ext(snap: &ShellNewSnapshot, ext: &str) -> bool {
    let key = ext.trim().to_ascii_lowercase();
    snap.by_ext.get(&key).is_some_and(|locs| !locs.is_empty())
}

/// Returns `true` when applying `changes` requires UAC elevation (touches `HKLM`).
#[must_use]
pub fn requires_elevation(changes: &[ShellNewChange]) -> bool {
    changes.iter().any(|c| c.hive == ShellNewHive::Hklm)
}

/// Computes the minimal set of `ShellNew` ↔ `ShellNew.osm_disabled` renames required to match
/// the `New` submenu children's `Show` / `Hide` visibility.
#[must_use]
pub fn plan_shell_new_changes(items: &[MenuItem], snap: &ShellNewSnapshot) -> Vec<ShellNewChange> {
    let mut changes: Vec<ShellNewChange> = Vec::new();
    let mut seen: HashSet<(ShellNewHive, String)> = HashSet::new();

    for item in items {
        if !item.raw_key.eq_ignore_ascii_case("new") {
            continue;
        }
        for child in &item.children {
            let Some(ext) = ext_from_child_raw_key(&child.raw_key) else {
                continue;
            };
            let Some(locs) = snap.by_ext.get(&ext) else {
                continue;
            };
            for loc in locs {
                let target_hide = child.visibility == MenuVisibility::Hide;
                if target_hide == loc.is_disabled {
                    continue;
                }
                let dedup = (loc.hive, loc.parent_subkey.to_ascii_lowercase());
                if !seen.insert(dedup) {
                    continue;
                }
                changes.push(ShellNewChange {
                    hive: loc.hive,
                    parent_subkey: loc.parent_subkey.clone(),
                    ext: ext.clone(),
                    label: child.display_zh.clone(),
                    hide: target_hide,
                });
            }
        }
    }
    changes
}

/// Returns a PowerShell script that atomically renames each `ShellNew` key in `changes`.
#[must_use]
pub fn build_rename_script(changes: &[ShellNewChange]) -> String {
    let mut script = String::from("$ErrorActionPreference = 'Stop'\n");
    for change in changes {
        let (from_name, to_name) = if change.hide {
            ("ShellNew", DISABLED_SHELL_NEW_NAME)
        } else {
            (DISABLED_SHELL_NEW_NAME, "ShellNew")
        };
        let parent_esc = change.parent_subkey.replace('\'', "''");
        let full_src = format!(
            "Registry::{}\\{}\\{}",
            change.hive.full_name(),
            parent_esc,
            from_name
        );
        let full_dst = format!(
            "Registry::{}\\{}\\{}",
            change.hive.full_name(),
            parent_esc,
            to_name
        );
        script.push_str(&format!(
            "if ((Test-Path -LiteralPath '{full_src}') -and -not (Test-Path -LiteralPath '{full_dst}')) {{ Rename-Item -LiteralPath '{full_src}' -NewName '{to_name}' -ErrorAction Stop }}\n"
        ));
    }
    script
}

/// Scans `HKCU\Software\Classes` and `HKLM\SOFTWARE\Classes` read-only for both active
/// `ShellNew` and reversibly disabled `ShellNew.osm_disabled` keys.
#[must_use]
pub fn read_shell_new_snapshot() -> ShellNewSnapshot {
    let mut snap = ShellNewSnapshot::default();
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;

        let valid_flags = |k: &RegKey| {
            k.get_raw_value("NullFile").is_ok()
                || k.get_raw_value("Data").is_ok()
                || k.get_raw_value("FileName").is_ok()
                || k.get_raw_value("Command").is_ok()
        };

        let hives = [
            (
                ShellNewHive::Hkcu,
                RegKey::predef(HKEY_CURRENT_USER),
                "Software\\Classes",
            ),
            (
                ShellNewHive::Hklm,
                RegKey::predef(HKEY_LOCAL_MACHINE),
                "SOFTWARE\\Classes",
            ),
        ];

        for (hive_kind, hive, base) in hives {
            let Ok(classes) = hive.open_subkey(base) else {
                continue;
            };
            for ext in classes.enum_keys().flatten() {
                if !ext.starts_with('.') || ext.len() <= 1 {
                    continue;
                }
                let Ok(ext_key) = classes.open_subkey(&ext) else {
                    continue;
                };
                let norm_ext = ext.to_ascii_lowercase();

                // 1. Check direct `.<ext>\ShellNew` and `.<ext>\ShellNew.osm_disabled`.
                for (sub_name, is_disabled) in
                    [("ShellNew", false), (DISABLED_SHELL_NEW_NAME, true)]
                {
                    if let Ok(sn) = ext_key.open_subkey(sub_name) {
                        if valid_flags(&sn) {
                            snap.by_ext
                                .entry(norm_ext.clone())
                                .or_default()
                                .push(ShellNewKeyLoc {
                                    hive: hive_kind,
                                    parent_subkey: format!("{base}\\{ext}"),
                                    is_disabled,
                                });
                        }
                    }
                }

                // 2. Check nested ProgID subkeys `.<ext>\<ProgId>\{ShellNew,ShellNew.osm_disabled}`.
                for sub in ext_key.enum_keys().flatten() {
                    if sub.eq_ignore_ascii_case("ShellNew")
                        || sub.eq_ignore_ascii_case(DISABLED_SHELL_NEW_NAME)
                        || sub.eq_ignore_ascii_case("OpenWithProgids")
                        || sub.eq_ignore_ascii_case("OpenWithList")
                        || sub.eq_ignore_ascii_case("PersistentHandler")
                    {
                        continue;
                    }
                    let Ok(pid_key) = ext_key.open_subkey(&sub) else {
                        continue;
                    };
                    for (sub_name, is_disabled) in
                        [("ShellNew", false), (DISABLED_SHELL_NEW_NAME, true)]
                    {
                        if let Ok(sn) = pid_key.open_subkey(sub_name) {
                            if valid_flags(&sn) {
                                snap.by_ext.entry(norm_ext.clone()).or_default().push(
                                    ShellNewKeyLoc {
                                        hive: hive_kind,
                                        parent_subkey: format!("{base}\\{ext}\\{sub}"),
                                        is_disabled,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    snap
}

/// Applies planned [`ShellNewChange`] renames.
///
/// Splits changes by hive: `HKCU` runs silently without UAC; `HKLM` triggers a single UAC
/// prompt only when `HKLM` changes are non-empty.
///
/// # Errors
/// Returns a readable error if PowerShell fails or the user cancels the UAC prompt.
pub fn apply_shell_new_changes(changes: &[ShellNewChange]) -> Result<(), String> {
    #[cfg(windows)]
    {
        if changes.is_empty() {
            return Ok(());
        }
        let hkcu_changes: Vec<_> = changes
            .iter()
            .filter(|c| c.hive == ShellNewHive::Hkcu)
            .cloned()
            .collect();
        let hklm_changes: Vec<_> = changes
            .iter()
            .filter(|c| c.hive == ShellNewHive::Hklm)
            .cloned()
            .collect();

        if !hkcu_changes.is_empty() {
            run_rename_batch(&hkcu_changes, false)?;
        }
        if !hklm_changes.is_empty() {
            run_rename_batch(&hklm_changes, true)?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = changes;
        Ok(())
    }
}

#[cfg(windows)]
fn run_rename_batch(changes: &[ShellNewChange], elevated: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script_path = std::env::temp_dir().join("openshellmenu_shellnew_toggle.ps1");
    let script_content = build_rename_script(changes);
    std::fs::write(&script_path, script_content)
        .map_err(|err| format!("failed to write ShellNew script: {err}"))?;

    let sp_str = script_path.display().to_string();
    let status_res = if elevated {
        let sp_esc = sp_str.replace('\'', "''");
        let launcher = format!(
            "try {{ $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-WindowStyle','Hidden','-File','{sp_esc}') -Verb RunAs -Wait -PassThru -ErrorAction Stop; if ($null -eq $p) {{ exit 1 }}; exit $p.ExitCode }} catch {{ exit 1223 }}"
        );
        Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &launcher,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
    } else {
        Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
                &sp_str,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
    };

    let _ = std::fs::remove_file(&script_path);
    let status = status_res.map_err(|err| format!("failed to run PowerShell: {err}"))?;
    if !status.success() {
        return match status.code() {
            Some(1223) => Err("UAC 授权已取消，新建子项未修改".to_string()),
            other => Err(format!("ShellNew 更新失败 (exit code: {other:?})")),
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        build_rename_script, ext_from_child_raw_key, is_ext_disabled, plan_shell_new_changes,
        requires_elevation, ShellNewHive, ShellNewKeyLoc, ShellNewSnapshot,
    };
    use crate::model::{ItemSource, MenuChildItem, MenuItem, MenuVisibility, SceneFilter};

    fn make_new_item(children: Vec<MenuChildItem>) -> MenuItem {
        MenuItem {
            id: "com_hklm_desktop_new".to_string(),
            raw_key: "New".to_string(),
            display_zh: "新建".to_string(),
            display_en: "New".to_string(),
            category_zh: String::new(),
            category_en: String::new(),
            source: ItemSource::HklmProtected,
            scenes: vec![SceneFilter::Desktop],
            visibility: MenuVisibility::Show,
            group_id: None,
            protection: None,
            in_more_options: false,
            is_dynamic: true,
            probe_clsid: None,
            probe_kind: None,
            runtime_state: None,
            children,
            icon_path: None,
            scene_states: std::collections::BTreeMap::new(),
            scene_order: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn ext_from_child_raw_key_parses_valid_extensions_and_rejects_noise() {
        assert_eq!(
            ext_from_child_raw_key("shellnew_docx").as_deref(),
            Some(".docx")
        );
        assert_eq!(
            ext_from_child_raw_key("SHELLNEW_library-ms").as_deref(),
            Some(".library-ms")
        );
        assert_eq!(ext_from_child_raw_key("shellnew_"), None);
        assert_eq!(ext_from_child_raw_key("shellnew_a/b"), None);
        assert_eq!(ext_from_child_raw_key("view"), None);
    }

    #[test]
    fn plan_shell_new_changes_handles_multi_location_zip_and_elevation_flag() {
        let mut snap = ShellNewSnapshot::default();
        snap.by_ext.insert(
            ".zip".to_string(),
            vec![
                ShellNewKeyLoc {
                    hive: ShellNewHive::Hklm,
                    parent_subkey: "SOFTWARE\\Classes\\.zip".to_string(),
                    is_disabled: false,
                },
                ShellNewKeyLoc {
                    hive: ShellNewHive::Hklm,
                    parent_subkey: "SOFTWARE\\Classes\\.zip\\CompressedFolder".to_string(),
                    is_disabled: false,
                },
            ],
        );
        snap.by_ext.insert(
            ".contact".to_string(),
            vec![ShellNewKeyLoc {
                hive: ShellNewHive::Hklm,
                parent_subkey: "SOFTWARE\\Classes\\.contact".to_string(),
                is_disabled: true,
            }],
        );
        assert!(is_ext_disabled(&snap, ".contact"));
        assert!(!is_ext_disabled(&snap, ".zip"));

        let item = make_new_item(vec![
            MenuChildItem {
                id: "c_zip".to_string(),
                raw_key: "shellnew_zip".to_string(),
                display_zh: "ZIP 压缩文件".to_string(),
                display_en: "ZIP".to_string(),
                visibility: MenuVisibility::Hide,
            },
            MenuChildItem {
                id: "c_contact".to_string(),
                raw_key: "shellnew_contact".to_string(),
                display_zh: "CONTACT 文件".to_string(),
                display_en: "Contact".to_string(),
                visibility: MenuVisibility::Show,
            },
        ]);

        let changes = plan_shell_new_changes(&[item], &snap);
        assert_eq!(changes.len(), 3);
        assert!(requires_elevation(&changes));
        assert!(changes[0].hide);
        assert!(changes[1].hide);
        assert!(!changes[2].hide);

        let script = build_rename_script(&changes);
        assert!(script.contains("ShellNew.osm_disabled"));
        assert!(script.contains("CompressedFolder\\ShellNew"));
        assert!(script.contains("Rename-Item"));
    }
}
