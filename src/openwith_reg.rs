//! Safe user-scoped (`HKCU`) OpenWith registry management with real `MRUList` support.
//!
//! Strictly read-only with respect to `HKLM`: this module NEVER writes to `HKLM`
//! and NEVER uninstalls any Lenovo or third-party software. Machine-scoped / Store
//! injected entries receive a safe `HKCU` `NoOpenWith` override plan when possible,
//! or are flagged as [`OpenWithOutcome::Protected`] with explicit source and reason.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{ItemSource, MenuVisibility, OpenWithEntry, ProtectionInfo};

/// Snapshot of a real `HKCU\...\FileExts\<ext>\OpenWithList` registry key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenWithListSnapshot {
    /// Normalized file extension with leading dot (e.g., `.png`).
    pub extension: String,
    /// Mapping from single lowercase ASCII letter value name (`'a'..='z'`) to executable name.
    pub values: BTreeMap<char, String>,
    /// Original `MRUList` ordering string (lowercase ASCII letters).
    pub mru_list: String,
}

impl OpenWithListSnapshot {
    /// Returns the `HKCU` subkey path for this snapshot's `OpenWithList`.
    #[must_use]
    pub fn hkcu_subkey(&self) -> String {
        let ext = sanitize_key_segment(&self.extension).unwrap_or_else(|| ".png".to_string());
        format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}\\OpenWithList"
        )
    }
}

/// Pure plan describing how to hide an executable inside an `OpenWithList`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MruHidePlan {
    /// Single lowercase ASCII letter value name(s) to delete.
    pub removed_letters: Vec<char>,
    /// Resulting `MRUList` string after removing those letters.
    pub new_mru_list: String,
}

/// Pure plan describing how to restore a previously hidden executable from a backup snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MruRestorePlan {
    /// Original single lowercase ASCII letter value name.
    pub letter: char,
    /// Original executable string value stored at `letter`.
    pub value_data: String,
    /// Resulting `MRUList` string with `letter` reinserted at its original position.
    pub new_mru_list: String,
}

/// Planned reversible `HKCU` registry operation produced by [`plan_open_with_changes_with_snapshots`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegistryAction {
    /// Hide an `HKCU` `OpenWithList` entry by removing its single-letter value(s) and updating `MRUList`.
    HideHkcuMruLetters {
        /// Target subkey strictly under `HKEY_CURRENT_USER`.
        hkcu_subkey: String,
        /// Single lowercase ASCII letter value name(s) to remove.
        letters: Vec<char>,
        /// Updated `MRUList` string with removed letters stripped.
        new_mru_list: String,
    },
    /// Hide an `HKCU` `OpenWithProgids` value reversibly by removing the user value.
    HideHkcuEntry {
        /// Target subkey strictly under `HKEY_CURRENT_USER`.
        hkcu_subkey: String,
        /// Value name to hide.
        value_name: String,
    },
    /// Restore a previously hidden `HKCU` `OpenWithList` entry from snapshot metadata.
    RestoreHkcuMruEntry {
        /// Target subkey strictly under `HKEY_CURRENT_USER`.
        hkcu_subkey: String,
        /// Single lowercase ASCII letter value name to restore.
        letter: char,
        /// Original executable string value.
        value_data: String,
        /// Updated `MRUList` string with `letter` restored.
        new_mru_list: String,
    },
    /// Write a non-destructive `HKCU` `NoOpenWith` value on `Software\Classes\Applications\<exe>`.
    WriteHkcuNoOpenWithOverride {
        /// Override subkey strictly under `HKEY_CURRENT_USER\Software\Classes\Applications\<exe>`.
        hkcu_subkey: String,
        /// Target application identifier.
        app_id: String,
    },
    /// Remove a previously written `HKCU` `NoOpenWith` override (safe no-op if absent).
    RemoveHkcuNoOpenWithOverride {
        /// Override subkey strictly under `HKEY_CURRENT_USER\Software\Classes\Applications\<exe>`.
        hkcu_subkey: String,
        /// Target application identifier.
        app_id: String,
    },
}

/// Resolution outcome for a single [`OpenWithEntry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenWithOutcome {
    /// Entry can be applied safely via reversible `HKCU` action(s).
    Planned(RegistryAction),
    /// Entry remains unchanged / shown as-is.
    Unchanged,
    /// Entry is locked under `HKLM`, Store injection, or has an invalid key segment.
    Protected(ProtectionInfo),
}

/// Planned resolution paired with its originating [`OpenWithEntry::id`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedOpenWith {
    /// Entry identifier from [`OpenWithEntry::id`].
    pub id: String,
    /// Resolution outcome (safe `HKCU` action, unchanged, or protected).
    pub outcome: OpenWithOutcome,
}

/// Parses raw `OpenWithList` registry `(name, value)` pairs and `MRUList` into an [`OpenWithListSnapshot`].
#[must_use]
pub fn parse_open_with_list(
    extension: &str,
    raw_entries: &[(String, String)],
    raw_mru_list: &str,
) -> OpenWithListSnapshot {
    let trimmed_ext = extension.trim().to_ascii_lowercase();
    let normalized_ext = if trimmed_ext.starts_with('.') {
        trimmed_ext
    } else {
        format!(".{trimmed_ext}")
    };

    let mut values = BTreeMap::new();
    for (name, data) in raw_entries {
        let mut chars = name.trim().chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else {
            continue;
        };
        if !ch.is_ascii_alphabetic() {
            continue;
        }
        let cleaned_data = data.trim();
        if cleaned_data.is_empty() {
            continue;
        }
        values.insert(ch.to_ascii_lowercase(), cleaned_data.to_string());
    }

    let mru_list: String = raw_mru_list
        .chars()
        .filter(|ch| ch.is_ascii_alphabetic())
        .map(|ch| ch.to_ascii_lowercase())
        .collect();

    OpenWithListSnapshot {
        extension: normalized_ext,
        values,
        mru_list,
    }
}

/// Merges newly captured live `OpenWithList` snapshots into a persistent `baseline`,
/// **preserving** previously captured entries that are currently hidden so subsequent
/// saves never erase restore metadata.
pub fn merge_mru_snapshots(
    baseline: &mut Vec<OpenWithListSnapshot>,
    current: &[OpenWithListSnapshot],
) {
    for cur_snap in current {
        if let Some(base_snap) = baseline
            .iter_mut()
            .find(|b| b.extension.eq_ignore_ascii_case(&cur_snap.extension))
        {
            for (&letter, exe) in &cur_snap.values {
                let needle = exe.trim().to_ascii_lowercase();
                let already_recorded = base_snap
                    .values
                    .values()
                    .any(|v| v.trim().to_ascii_lowercase() == needle);
                if already_recorded {
                    continue;
                }
                let chosen_letter = if !base_snap.values.contains_key(&letter) {
                    letter
                } else if let Some(free) = ('a'..='z').find(|ch| !base_snap.values.contains_key(ch))
                {
                    free
                } else {
                    continue;
                };
                base_snap.values.insert(chosen_letter, exe.clone());
                if !base_snap.mru_list.contains(chosen_letter) {
                    base_snap.mru_list.push(chosen_letter);
                }
            }
        } else {
            baseline.push(cur_snap.clone());
        }
    }
}

/// Computes the real `MRUList` hide plan for `exe_name` inside `snapshot`.
///
/// Returns `None` if no matching single-letter entry exists in `snapshot`.
#[must_use]
pub fn plan_mru_hide(snapshot: &OpenWithListSnapshot, exe_name: &str) -> Option<MruHidePlan> {
    let needle = exe_name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }

    let removed_letters: Vec<char> = snapshot
        .values
        .iter()
        .filter(|(_, val)| val.trim().to_ascii_lowercase() == needle)
        .map(|(&letter, _)| letter)
        .collect();

    if removed_letters.is_empty() {
        return None;
    }

    let new_mru_list: String = snapshot
        .mru_list
        .chars()
        .filter(|ch| !removed_letters.contains(ch))
        .collect();

    Some(MruHidePlan {
        removed_letters,
        new_mru_list,
    })
}

/// Computes the real `MRUList` restore plan for `exe_name` using a backup snapshot.
///
/// Returns `None` if `backup` does not contain `exe_name` or if `current` already has it.
#[must_use]
pub fn plan_mru_restore(
    current: &OpenWithListSnapshot,
    backup: &OpenWithListSnapshot,
    exe_name: &str,
) -> Option<MruRestorePlan> {
    let needle = exe_name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }

    // If the executable is already present in current OpenWithList, do nothing.
    if current
        .values
        .values()
        .any(|v| v.trim().to_ascii_lowercase() == needle)
    {
        return None;
    }

    let (&orig_letter, value_data) = backup
        .values
        .iter()
        .find(|(_, v)| v.trim().to_ascii_lowercase() == needle)?;

    // Prefer the original letter if it is free or already holds the same exe;
    // otherwise pick the first free letter in 'a'..='z' so we NEVER overwrite another app.
    let letter = match current.values.get(&orig_letter) {
        None => orig_letter,
        Some(existing) if existing.trim().to_ascii_lowercase() == needle => orig_letter,
        Some(_) => ('a'..='z').find(|ch| !current.values.contains_key(ch))?,
    };

    let mut mru_chars: Vec<char> = current
        .mru_list
        .chars()
        .filter(|&ch| ch != letter)
        .collect();

    let original_pos = backup
        .mru_list
        .chars()
        .position(|ch| ch == orig_letter)
        .unwrap_or(mru_chars.len());
    let insert_at = original_pos.min(mru_chars.len());
    mru_chars.insert(insert_at, letter);

    Some(MruRestorePlan {
        letter,
        value_data: value_data.clone(),
        new_mru_list: mru_chars.into_iter().collect(),
    })
}

/// Builds a safe, reversible `HKCU`-only change plan using real `OpenWithList` snapshots.
#[must_use]
pub fn plan_open_with_changes_with_snapshots(
    entries: &[OpenWithEntry],
    current_snapshots: &[OpenWithListSnapshot],
    backup_snapshots: &[OpenWithListSnapshot],
) -> Vec<PlannedOpenWith> {
    let mut plan = Vec::with_capacity(entries.len());
    for entry in entries {
        plan.push(PlannedOpenWith {
            id: entry.id.clone(),
            outcome: evaluate_entry_with_snapshots(entry, current_snapshots, backup_snapshots),
        });
    }
    plan
}

/// Builds a safe `HKCU`-only change plan without live `OpenWithList` snapshots.
#[must_use]
pub fn plan_open_with_changes(entries: &[OpenWithEntry]) -> Vec<PlannedOpenWith> {
    plan_open_with_changes_with_snapshots(entries, &[], &[])
}

/// Evaluates a single OpenWith entry with optional real `current` / `backup` `MRUList` snapshots.
#[must_use]
pub fn evaluate_entry_with_snapshots(
    entry: &OpenWithEntry,
    current_snapshots: &[OpenWithListSnapshot],
    backup_snapshots: &[OpenWithListSnapshot],
) -> OpenWithOutcome {
    if entry.source == ItemSource::HklmProtected {
        // Never modify HKLM or uninstall Lenovo software.
        let lowered = entry.raw_name.to_ascii_lowercase();
        let is_lenovo_or_store = lowered.contains("商店")
            || lowered.contains("microsoft store")
            || lowered.contains("lenovo");

        if entry.visibility == MenuVisibility::Hide {
            if is_lenovo_or_store {
                let info = entry.protection.clone().unwrap_or_else(|| ProtectionInfo {
                    origin: entry.registry_scope.clone(),
                    reason_zh: "来自 HKLM / 应用商店注入，安全策略禁止修改 HKLM 或卸载联想软件"
                        .to_string(),
                    reason_en: "Injected by HKLM / App Store; policy forbids editing HKLM or uninstalling Lenovo software".to_string(),
                });
                return OpenWithOutcome::Protected(info);
            }

            let Some(segment) = sanitize_key_segment(&entry.raw_name) else {
                return OpenWithOutcome::Protected(ProtectionInfo {
                    origin: entry.registry_scope.clone(),
                    reason_zh: "应用标识不含合法注册表 ASCII 键名，已跳过写入以防止生成空键段"
                        .to_string(),
                    reason_en:
                        "Application identifier has no valid ASCII registry key segment; skipped"
                            .to_string(),
                });
            };

            let safe_key = format!("Software\\Classes\\Applications\\{segment}");
            return OpenWithOutcome::Planned(RegistryAction::WriteHkcuNoOpenWithOverride {
                hkcu_subkey: safe_key,
                app_id: entry.raw_name.clone(),
            });
        }

        if !is_lenovo_or_store {
            if let Some(segment) = sanitize_key_segment(&entry.raw_name) {
                let safe_key = format!("Software\\Classes\\Applications\\{segment}");
                return OpenWithOutcome::Planned(RegistryAction::RemoveHkcuNoOpenWithOverride {
                    hkcu_subkey: safe_key,
                    app_id: entry.raw_name.clone(),
                });
            }
        }

        return entry
            .protection
            .clone()
            .map_or(OpenWithOutcome::Unchanged, OpenWithOutcome::Protected);
    }

    let ext = if entry.extension.starts_with('.') {
        entry.extension.as_str()
    } else {
        ".png"
    };
    let Some(ext_segment) = sanitize_key_segment(ext) else {
        return OpenWithOutcome::Unchanged;
    };

    if entry.registry_scope.contains("Progids") {
        return match entry.visibility {
            MenuVisibility::Hide => OpenWithOutcome::Protected(ProtectionInfo {
                origin: entry.registry_scope.clone(),
                reason_zh: "OpenWithProgids 暂未实现可逆快照备份，已阻止不可逆删除".to_string(),
                reason_en: "OpenWithProgids lacks reversible snapshot backup; delete blocked"
                    .to_string(),
            }),
            MenuVisibility::Show | MenuVisibility::Group => OpenWithOutcome::Unchanged,
        };
    }

    let current = current_snapshots
        .iter()
        .find(|s| s.extension.eq_ignore_ascii_case(&ext_segment));
    let backup = backup_snapshots
        .iter()
        .find(|s| s.extension.eq_ignore_ascii_case(&ext_segment));

    match entry.visibility {
        MenuVisibility::Hide => {
            if let Some(cur_snap) = current {
                if let Some(mru_plan) = plan_mru_hide(cur_snap, &entry.raw_name) {
                    return OpenWithOutcome::Planned(RegistryAction::HideHkcuMruLetters {
                        hkcu_subkey: cur_snap.hkcu_subkey(),
                        letters: mru_plan.removed_letters,
                        new_mru_list: mru_plan.new_mru_list,
                    });
                }
            }
            // No matching real MRUList entry found; never issue a blind/fake delete.
            OpenWithOutcome::Unchanged
        }
        MenuVisibility::Show => {
            if let (Some(cur_snap), Some(bak_snap)) = (current, backup) {
                if let Some(restore) = plan_mru_restore(cur_snap, bak_snap, &entry.raw_name) {
                    return OpenWithOutcome::Planned(RegistryAction::RestoreHkcuMruEntry {
                        hkcu_subkey: cur_snap.hkcu_subkey(),
                        letter: restore.letter,
                        value_data: restore.value_data,
                        new_mru_list: restore.new_mru_list,
                    });
                }
            }
            // Never write fabricated exe = "exe" entries on Show.
            OpenWithOutcome::Unchanged
        }
        MenuVisibility::Group => OpenWithOutcome::Unchanged,
    }
}

/// Evaluates a single OpenWith entry without live `MRUList` snapshots.
#[must_use]
pub fn evaluate_entry(entry: &OpenWithEntry) -> OpenWithOutcome {
    evaluate_entry_with_snapshots(entry, &[], &[])
}

/// Captures a serializable snapshot of user-scoped OpenWith values for backup/rollback.
#[must_use]
pub fn capture_hkcu_snapshot(entries: &[OpenWithEntry]) -> Vec<OpenWithEntry> {
    entries
        .iter()
        .filter(|e| e.source == ItemSource::Hkcu)
        .cloned()
        .collect()
}

/// Reads real `HKCU\...\FileExts\<ext>\OpenWithList` snapshots for the given extensions on Windows.
#[cfg(windows)]
#[must_use]
pub fn capture_open_with_list_snapshots(extensions: &[&str]) -> Vec<OpenWithListSnapshot> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut snapshots = Vec::new();

    for ext in extensions {
        let Some(ext_seg) = sanitize_key_segment(ext) else {
            continue;
        };
        let subkey = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext_seg}\\OpenWithList"
        );
        let Ok(key) = hkcu.open_subkey(&subkey) else {
            continue;
        };

        let mut raw_entries = Vec::new();
        let mut raw_mru = String::new();
        for (name, _val) in key.enum_values().flatten() {
            let Ok(data) = key.get_value::<String, _>(&name) else {
                continue;
            };
            if name.eq_ignore_ascii_case("MRUList") {
                raw_mru = data;
            } else {
                raw_entries.push((name, data));
            }
        }
        snapshots.push(parse_open_with_list(&ext_seg, &raw_entries, &raw_mru));
    }

    snapshots
}

/// Non-Windows implementation returning an empty snapshot list.
#[cfg(not(windows))]
#[must_use]
pub fn capture_open_with_list_snapshots(_extensions: &[&str]) -> Vec<OpenWithListSnapshot> {
    Vec::new()
}

/// Restores a single real `OpenWithListSnapshot` back into `HKCU` on Windows.
///
/// # Errors
/// Returns an error string if opening or writing the `HKCU` key fails.
#[cfg(windows)]
pub fn restore_open_with_list_snapshot(snapshot: &OpenWithListSnapshot) -> Result<usize, String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let subkey = snapshot.hkcu_subkey();
    let (key, _) = hkcu
        .create_subkey(&subkey)
        .map_err(|err| format!("failed to open/create HKCU subkey {subkey}: {err}"))?;

    let mut written = 0usize;
    for (&letter, value_data) in &snapshot.values {
        let name = letter.to_string();
        key.set_value(&name, value_data)
            .map_err(|err| format!("failed to restore HKCU value {name}: {err}"))?;
        written += 1;
    }
    key.set_value("MRUList", &snapshot.mru_list)
        .map_err(|err| format!("failed to restore MRUList in {subkey}: {err}"))?;
    Ok(written + 1)
}

/// Non-Windows simulation returning the count of snapshot entries that would be restored.
#[cfg(not(windows))]
pub fn restore_open_with_list_snapshot(snapshot: &OpenWithListSnapshot) -> Result<usize, String> {
    Ok(snapshot.values.len() + 1)
}

/// Applies planned `HKCU` actions on Windows. Returns the number of applied `HKCU` operations.
///
/// # Errors
/// Returns an error string if any `HKCU` delete or write fails on Windows.
#[cfg(windows)]
pub fn apply_hkcu_plan(actions: &[RegistryAction]) -> Result<usize, String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut applied = 0usize;

    for action in actions {
        match action {
            RegistryAction::HideHkcuMruLetters {
                hkcu_subkey,
                letters,
                new_mru_list,
            } => {
                let key = hkcu
                    .open_subkey_with_flags(hkcu_subkey, KEY_SET_VALUE)
                    .map_err(|err| format!("failed to open HKCU subkey {hkcu_subkey}: {err}"))?;
                for letter in letters {
                    let name = letter.to_string();
                    key.delete_value(&name).map_err(|err| {
                        format!("failed to delete HKCU value {name} in {hkcu_subkey}: {err}")
                    })?;
                    applied += 1;
                }
                key.set_value("MRUList", new_mru_list)
                    .map_err(|err| format!("failed to update MRUList in {hkcu_subkey}: {err}"))?;
                applied += 1;
            }
            RegistryAction::HideHkcuEntry {
                hkcu_subkey,
                value_name,
            } => {
                let key = hkcu
                    .open_subkey_with_flags(hkcu_subkey, KEY_SET_VALUE)
                    .map_err(|err| format!("failed to open HKCU subkey {hkcu_subkey}: {err}"))?;
                key.delete_value(value_name).map_err(|err| {
                    format!("failed to delete HKCU value {value_name} in {hkcu_subkey}: {err}")
                })?;
                applied += 1;
            }
            RegistryAction::RestoreHkcuMruEntry {
                hkcu_subkey,
                letter,
                value_data,
                new_mru_list,
            } => {
                let (key, _) = hkcu
                    .create_subkey(hkcu_subkey)
                    .map_err(|err| format!("failed to create HKCU subkey {hkcu_subkey}: {err}"))?;
                let name = letter.to_string();
                key.set_value(&name, value_data).map_err(|err| {
                    format!("failed to restore HKCU value {name} in {hkcu_subkey}: {err}")
                })?;
                key.set_value("MRUList", new_mru_list)
                    .map_err(|err| format!("failed to restore MRUList in {hkcu_subkey}: {err}"))?;
                applied += 2;
            }
            RegistryAction::WriteHkcuNoOpenWithOverride { hkcu_subkey, .. } => {
                let (key, _) = hkcu.create_subkey(hkcu_subkey).map_err(|err| {
                    format!("failed to create HKCU override {hkcu_subkey}: {err}")
                })?;
                key.set_value("NoOpenWith", &"")
                    .map_err(|err| format!("failed to set NoOpenWith override: {err}"))?;
                applied += 1;
            }
            RegistryAction::RemoveHkcuNoOpenWithOverride { hkcu_subkey, .. } => {
                let Ok(key) = hkcu.open_subkey_with_flags(hkcu_subkey, KEY_SET_VALUE) else {
                    continue;
                };
                match key.delete_value("NoOpenWith") {
                    Ok(()) => applied += 1,
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => {
                        return Err(format!(
                            "failed to remove NoOpenWith override in {hkcu_subkey}: {err}"
                        ));
                    }
                }
            }
        }
    }

    Ok(applied)
}

/// Non-Windows simulation returning the count of actions that would apply to `HKCU`.
#[cfg(not(windows))]
pub fn apply_hkcu_plan(actions: &[RegistryAction]) -> Result<usize, String> {
    Ok(actions.len())
}

fn sanitize_key_segment(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
        .collect();
    if cleaned.chars().any(|ch| ch.is_ascii_alphanumeric()) {
        Some(cleaned)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        evaluate_entry, evaluate_entry_with_snapshots, merge_mru_snapshots, parse_open_with_list,
        plan_mru_hide, plan_mru_restore, plan_open_with_changes, OpenWithOutcome, RegistryAction,
    };
    use crate::model::{ItemSource, MenuVisibility, OpenWithEntry, ProtectionInfo};

    fn sample_entries() -> Vec<(String, String)> {
        vec![
            ("a".to_string(), "ViewRS.exe".to_string()),
            ("b".to_string(), "SnippingTool.exe".to_string()),
            ("c".to_string(), "mspaint.exe".to_string()),
            ("d".to_string(), "viewrs.exe".to_string()),
        ]
    }

    #[test]
    fn parse_open_with_list_filters_non_letter_keys_and_lowercases_mru() {
        let mut raw = sample_entries();
        raw.push(("MRUList".to_string(), "ACBD".to_string()));
        raw.push(("extra".to_string(), "skip.exe".to_string()));
        raw.push(("e".to_string(), "   ".to_string()));

        let snap = parse_open_with_list("PNG", &raw, "AcBd");
        assert_eq!(snap.extension, ".png");
        assert_eq!(snap.mru_list, "acbd");
        assert_eq!(snap.values.len(), 4);
        assert_eq!(
            snap.values.get(&'a').map(String::as_str),
            Some("ViewRS.exe")
        );
        assert!(!snap.values.contains_key(&'e'));
    }

    #[test]
    fn plan_mru_hide_handles_first_middle_last_and_duplicates() {
        let snap = parse_open_with_list(".png", &sample_entries(), "abc");

        // Duplicate + first letter (case-insensitive & whitespace trimmed).
        let hide_dup = plan_mru_hide(&snap, "  VIEWRS.EXE ").expect("should match a and d");
        assert_eq!(hide_dup.removed_letters, vec!['a', 'd']);
        assert_eq!(hide_dup.new_mru_list, "bc");

        // Middle letter.
        let hide_mid = plan_mru_hide(&snap, "SnippingTool.exe").expect("should match b");
        assert_eq!(hide_mid.removed_letters, vec!['b']);
        assert_eq!(hide_mid.new_mru_list, "ac");

        // Last letter.
        let hide_last = plan_mru_hide(&snap, "mspaint.exe").expect("should match c");
        assert_eq!(hide_last.removed_letters, vec!['c']);
        assert_eq!(hide_last.new_mru_list, "ab");

        // Missing executable produces None.
        assert_eq!(plan_mru_hide(&snap, "missing.exe"), None);
    }

    #[test]
    fn plan_mru_restore_restores_exact_letter_and_position() {
        let backup = parse_open_with_list(
            ".png",
            &[
                ("a".to_string(), "ViewRS.exe".to_string()),
                ("b".to_string(), "SnippingTool.exe".to_string()),
                ("c".to_string(), "mspaint.exe".to_string()),
            ],
            "bac",
        );
        let current = parse_open_with_list(
            ".png",
            &[
                ("a".to_string(), "ViewRS.exe".to_string()),
                ("c".to_string(), "mspaint.exe".to_string()),
            ],
            "ac",
        );

        let restore =
            plan_mru_restore(&current, &backup, "snippingtool.exe").expect("should restore b");
        assert_eq!(restore.letter, 'b');
        assert_eq!(restore.value_data, "SnippingTool.exe");
        assert_eq!(restore.new_mru_list, "bac");

        // Already present -> no-op.
        assert_eq!(plan_mru_restore(&current, &backup, "ViewRS.exe"), None);
        // Not in backup -> no-op.
        assert_eq!(plan_mru_restore(&current, &backup, "Unknown.exe"), None);
    }

    #[test]
    fn show_without_backup_snapshot_is_unchanged_and_never_fabricates_values() {
        let entry = OpenWithEntry {
            id: "ow_viewrs".to_string(),
            raw_name: "ViewRS.exe".to_string(),
            display_zh: "ViewRS".to_string(),
            display_en: "ViewRS".to_string(),
            registry_scope: "OpenWithList".to_string(),
            extension: ".png".to_string(),
            source: ItemSource::Hkcu,
            visibility: MenuVisibility::Show,
            group_id: None,
            protection: None,
            icon_path: None,
        };

        assert_eq!(evaluate_entry(&entry), OpenWithOutcome::Unchanged);
    }

    #[test]
    fn hkcu_hide_and_restore_use_real_mru_snapshots() {
        let backup = parse_open_with_list(
            ".png",
            &[
                ("a".to_string(), "ViewRS.exe".to_string()),
                ("b".to_string(), "SnippingTool.exe".to_string()),
            ],
            "ab",
        );
        let current_after_hide =
            parse_open_with_list(".png", &[("a".to_string(), "ViewRS.exe".to_string())], "a");

        let mut entry = OpenWithEntry {
            id: "ow_snip".to_string(),
            raw_name: "SnippingTool.exe".to_string(),
            display_zh: "截图工具".to_string(),
            display_en: "Snipping Tool".to_string(),
            registry_scope: "OpenWithList".to_string(),
            extension: ".png".to_string(),
            source: ItemSource::Hkcu,
            visibility: MenuVisibility::Hide,
            group_id: None,
            protection: None,
            icon_path: None,
        };

        let hide_outcome =
            evaluate_entry_with_snapshots(&entry, std::slice::from_ref(&backup), &[]);
        assert_eq!(
            hide_outcome,
            OpenWithOutcome::Planned(RegistryAction::HideHkcuMruLetters {
                hkcu_subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.png\\OpenWithList".to_string(),
                letters: vec!['b'],
                new_mru_list: "a".to_string(),
            })
        );

        entry.visibility = MenuVisibility::Show;
        let restore_outcome =
            evaluate_entry_with_snapshots(&entry, &[current_after_hide], &[backup]);
        assert_eq!(
            restore_outcome,
            OpenWithOutcome::Planned(RegistryAction::RestoreHkcuMruEntry {
                hkcu_subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.png\\OpenWithList".to_string(),
                letter: 'b',
                value_data: "SnippingTool.exe".to_string(),
                new_mru_list: "ab".to_string(),
            })
        );
    }

    #[test]
    fn lenovo_store_hklm_entry_is_marked_protected_and_never_touches_hklm() {
        let entry = OpenWithEntry {
            id: "ow_store_lenovo".to_string(),
            raw_name: "在应用商店中搜索".to_string(),
            display_zh: "在应用商店中搜索".to_string(),
            display_en: "Search in App Store".to_string(),
            registry_scope: "HKLM\\SOFTWARE\\Classes".to_string(),
            extension: "*".to_string(),
            source: ItemSource::HklmProtected,
            visibility: MenuVisibility::Hide,
            group_id: None,
            protection: Some(ProtectionInfo {
                origin: "联想应用商店".to_string(),
                reason_zh: "拒绝修改 HKLM".to_string(),
                reason_en: "Refusing to modify HKLM".to_string(),
            }),
            icon_path: None,
        };

        let outcome = evaluate_entry(&entry);
        assert!(
            matches!(outcome, OpenWithOutcome::Protected(_)),
            "expected Protected outcome, got {outcome:?}"
        );
    }

    #[test]
    fn non_ascii_hklm_name_is_protected_and_never_builds_empty_applications_key() {
        let entry = OpenWithEntry {
            id: "ow_cjk".to_string(),
            raw_name: "中文图片查看器".to_string(),
            display_zh: "中文图片查看器".to_string(),
            display_en: "CJK Viewer".to_string(),
            registry_scope: "HKLM\\SOFTWARE\\Classes".to_string(),
            extension: ".png".to_string(),
            source: ItemSource::HklmProtected,
            visibility: MenuVisibility::Hide,
            group_id: None,
            protection: None,
            icon_path: None,
        };

        let outcome = evaluate_entry(&entry);
        assert!(
            matches!(outcome, OpenWithOutcome::Protected(_)),
            "expected Protected outcome for non-ASCII key segment, got {outcome:?}"
        );
    }

    #[test]
    fn non_store_hklm_entry_writes_no_open_with_on_applications_root() {
        let entry = OpenWithEntry {
            id: "ow_vendor".to_string(),
            raw_name: "VendorViewer.exe".to_string(),
            display_zh: "VendorViewer".to_string(),
            display_en: "VendorViewer".to_string(),
            registry_scope: "HKLM\\SOFTWARE\\Classes".to_string(),
            extension: ".png".to_string(),
            source: ItemSource::HklmProtected,
            visibility: MenuVisibility::Hide,
            group_id: None,
            protection: None,
            icon_path: None,
        };

        let plan = plan_open_with_changes(&[entry]);
        assert_eq!(plan.len(), 1);
        match &plan[0].outcome {
            OpenWithOutcome::Planned(RegistryAction::WriteHkcuNoOpenWithOverride {
                hkcu_subkey,
                ..
            }) => {
                assert_eq!(
                    hkcu_subkey,
                    "Software\\Classes\\Applications\\VendorViewer.exe"
                );
                assert!(
                    !hkcu_subkey.contains("\\shell\\open"),
                    "NoOpenWith must be written directly on Applications\\<exe>"
                );
            }
            other => panic!("expected WriteHkcuNoOpenWithOverride, got {other:?}"),
        }
    }

    #[test]
    fn merge_mru_snapshots_preserves_hidden_baseline_across_subsequent_saves() {
        let mut baseline = vec![parse_open_with_list(
            ".png",
            &[
                ("a".to_string(), "ViewRS.exe".to_string()),
                ("b".to_string(), "SnippingTool.exe".to_string()),
            ],
            "ab",
        )];
        // Subsequent scan after SnippingTool.exe was hidden and NewApp.exe was added.
        let current_after_hide = vec![parse_open_with_list(
            ".png",
            &[
                ("a".to_string(), "ViewRS.exe".to_string()),
                ("b".to_string(), "NewApp.exe".to_string()),
            ],
            "ab",
        )];

        merge_mru_snapshots(&mut baseline, &current_after_hide);
        assert_eq!(baseline.len(), 1);
        assert_eq!(
            baseline[0].values.get(&'b').map(String::as_str),
            Some("SnippingTool.exe"),
            "hidden baseline entry must not be overwritten"
        );
        assert!(
            baseline[0].values.values().any(|v| v == "NewApp.exe"),
            "newly discovered executable should be recorded at a free letter"
        );

        let restore = plan_mru_restore(&current_after_hide[0], &baseline[0], "SnippingTool.exe")
            .expect("SnippingTool.exe must remain restorable from baseline");
        assert_ne!(
            restore.letter, 'b',
            "must not overwrite NewApp.exe occupying slot 'b'"
        );
        assert_eq!(restore.letter, 'c');
    }

    #[test]
    fn open_with_progids_hide_is_protected_to_prevent_irreversible_delete() {
        let entry = OpenWithEntry {
            id: "ow_progid_test".to_string(),
            raw_name: "AppX12345".to_string(),
            display_zh: "示例 ProgID".to_string(),
            display_en: "Sample ProgID".to_string(),
            registry_scope: "OpenWithProgids".to_string(),
            extension: ".png".to_string(),
            source: ItemSource::Hkcu,
            visibility: MenuVisibility::Hide,
            group_id: None,
            protection: None,
            icon_path: None,
        };

        assert!(matches!(
            evaluate_entry(&entry),
            OpenWithOutcome::Protected(_)
        ));
    }

    #[test]
    fn plan_mru_restore_picks_free_letter_when_original_slot_occupied() {
        let backup = parse_open_with_list(
            ".png",
            &[
                ("a".to_string(), "ViewRS.exe".to_string()),
                ("b".to_string(), "mspaint.exe".to_string()),
            ],
            "ab",
        );
        // After ViewRS.exe was hidden, slot 'a' was taken by NewApp.exe.
        let current = parse_open_with_list(
            ".png",
            &[
                ("a".to_string(), "NewApp.exe".to_string()),
                ("b".to_string(), "mspaint.exe".to_string()),
            ],
            "ab",
        );

        let restore =
            plan_mru_restore(&current, &backup, "ViewRS.exe").expect("should pick free letter");
        assert_ne!(restore.letter, 'a', "must not overwrite occupied slot 'a'");
        assert_eq!(restore.letter, 'c');
        assert_eq!(restore.value_data, "ViewRS.exe");
        assert!(restore.new_mru_list.contains('a'));
        assert!(restore.new_mru_list.contains('b'));
        assert!(restore.new_mru_list.contains('c'));
    }

    #[test]
    fn non_store_hklm_show_and_group_revoke_no_open_with_override() {
        for vis in [MenuVisibility::Show, MenuVisibility::Group] {
            let entry = OpenWithEntry {
                id: "ow_vendor".to_string(),
                raw_name: "VendorViewer.exe".to_string(),
                display_zh: "VendorViewer".to_string(),
                display_en: "VendorViewer".to_string(),
                registry_scope: "HKLM\\SOFTWARE\\Classes".to_string(),
                extension: ".png".to_string(),
                source: ItemSource::HklmProtected,
                visibility: vis,
                group_id: None,
                protection: None,
                icon_path: None,
            };

            let outcome = evaluate_entry(&entry);
            assert_eq!(
                outcome,
                OpenWithOutcome::Planned(RegistryAction::RemoveHkcuNoOpenWithOverride {
                    hkcu_subkey: "Software\\Classes\\Applications\\VendorViewer.exe".to_string(),
                    app_id: "VendorViewer.exe".to_string(),
                })
            );
        }
    }
}
