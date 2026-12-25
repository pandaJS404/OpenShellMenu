//! Native Windows 11 per-user context-menu extension blocking via
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked`.
//!
//! Zero `unsafe`, zero third-party hook DLLs, zero administrator elevation required.
//! Blocking a CLSID preserves the native Windows 11 modern menu ("Show more options"
//! and all fluent icons) while cleanly hiding only the selected COM / AppX extension.

use std::collections::{HashMap, HashSet};

use crate::model::{ItemSource, MenuItem, MenuVisibility, SceneFilter};

/// Registry path under `HKEY_CURRENT_USER` used by Windows Explorer to skip blocked CLSIDs.
pub const HKCU_BLOCKED_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Shell Extensions\\Blocked";

/// Registry value name placed under `HKCU\Software\Classes\<scope>\shell\<verb>` to hide a
/// classic shell verb per-user without touching `HKLM` or requiring administrator rights.
pub const LEGACY_DISABLE_VALUE: &str = "LegacyDisable";

const CLASSIC_SHELL_SCOPES: [&str; 7] = [
    "*\\shell",
    "Directory\\shell",
    "Directory\\Background\\shell",
    "DesktopBackground\\Shell",
    "SystemFileAssociations\\image\\shell",
    "SystemFileAssociations\\.jpg\\shell",
    "SystemFileAssociations\\.png\\shell",
];

#[cfg(windows)]
const COM_HANDLER_SCOPES: [&str; 8] = [
    "*\\shellex\\ContextMenuHandlers",
    "Directory\\shellex\\ContextMenuHandlers",
    "Directory\\Background\\shellex\\ContextMenuHandlers",
    "Folder\\shellex\\ContextMenuHandlers",
    "AllFilesystemObjects\\shellex\\ContextMenuHandlers",
    "SystemFileAssociations\\image\\shellex\\ContextMenuHandlers",
    "SystemFileAssociations\\.jpg\\shellex\\ContextMenuHandlers",
    "SystemFileAssociations\\.png\\shellex\\ContextMenuHandlers",
];

/// Registry value names that hide or defer a classic `shell` verb in Windows Explorer.
const CLASSIC_HIDE_FLAGS: [&str; 4] = [
    LEGACY_DISABLE_VALUE,
    "ProgrammaticAccessOnly",
    "Extended",
    "HideBasedOnVelocityId",
];

/// Registry hive targeted by a [`ClassicVerbChange`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClassicVerbHive {
    /// `HKEY_CURRENT_USER` (no elevation required).
    Hkcu,
    /// `HKEY_LOCAL_MACHINE` (single UAC prompt only when restoring an `HKLM`-locked verb).
    Hklm,
}

impl ClassicVerbHive {
    /// Returns the short display prefix (`HKCU` / `HKLM`).
    #[must_use]
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Hkcu => "HKCU",
            Self::Hklm => "HKLM",
        }
    }

    /// Returns the full PowerShell `Registry::` hive name.
    #[must_use]
    pub const fn full_name(self) -> &'static str {
        match self {
            Self::Hkcu => "HKEY_CURRENT_USER",
            Self::Hklm => "HKEY_LOCAL_MACHINE",
        }
    }
}

/// A planned write or flag removal under `Software\Classes\<scope>\shell\<verb>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassicVerbChange {
    /// Target registry hive.
    pub hive: ClassicVerbHive,
    /// Relative subkey under the hive (e.g. `Software\Classes\Directory\Background\shell\git_shell`).
    pub hkcu_subkey: String,
    /// Human-readable label shown in Diff preview.
    pub label: String,
    /// `true` to write `LegacyDisable = ""` (hide); `false` to remove `flags_to_remove` (show).
    pub hide: bool,
    /// Exact hiding flag value names to delete when `hide == false`.
    pub flags_to_remove: Vec<String>,
}

/// Read-only snapshot of classic `shell` verb override states under `HKCU` and `HKLM`.
///
/// Every entry uses lowercase `"<scope>\\<verb>"` (e.g. `"directory\\background\\shell\\git_shell"`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassicVerbSnapshot {
    /// Verb scopes present in either `HKCU` or `HKLM` (prevents creating phantom keys).
    pub existing_scopes: HashSet<String>,
    /// Verb scopes that currently have `LegacyDisable` under `HKCU`.
    pub hkcu_disabled: HashSet<String>,
    /// Exact hiding flags found on each `HKCU` verb scope.
    pub hkcu_flags: HashMap<String, Vec<String>>,
    /// Verb scopes that have `LegacyDisable`, `ProgrammaticAccessOnly`, or `Extended` under `HKLM`.
    pub hklm_locked: HashSet<String>,
    /// Exact hiding flags found on each `HKLM` verb scope.
    pub hklm_flags: HashMap<String, Vec<String>>,
    /// `HKCU` verb scopes that also carry `ProgrammaticAccessOnly` or `HideBasedOnVelocityId`
    /// (hidden by the app itself rather than by OpenShellMenu).
    pub hkcu_app_hidden: HashSet<String>,
}

/// A planned write or delete under [`HKCU_BLOCKED_KEY`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedChange {
    /// Normalized uppercase CLSID string wrapped in braces (`{XXXXXXXX-...}`).
    pub clsid: String,
    /// Human-readable label stored as the registry string value data for reference.
    pub label: String,
    /// `true` to block (hide) the extension; `false` to remove the block (show).
    pub block: bool,
}

/// Validates and normalizes a COM CLSID string into uppercase `{...}` format.
#[must_use]
pub fn normalize_clsid(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let inner = trimmed.strip_prefix('{')?.strip_suffix('}')?.trim();
    if inner.len() != 36 {
        return None;
    }
    let bytes = inner.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        let is_hyphen_pos = matches!(idx, 8 | 13 | 18 | 23);
        if is_hyphen_pos {
            if b != b'-' {
                return None;
            }
        } else if !b.is_ascii_hexdigit() {
            return None;
        }
    }
    Some(format!("{{{}}}", inner.to_ascii_uppercase()))
}

/// Computes the minimal set of `HKCU\...\Shell Extensions\Blocked` updates needed to
/// match `items`'s desired `Show` / `Hide` visibility.
///
/// Items without a valid `probe_clsid` (e.g. built-in `shell32` commands) are skipped.
#[must_use]
pub fn plan_blocked_changes(
    items: &[MenuItem],
    currently_blocked: &HashMap<String, String>,
) -> Vec<BlockedChange> {
    let blocked_upper: HashSet<String> = currently_blocked
        .keys()
        .filter_map(|k| normalize_clsid(k))
        .collect();
    let mut changes: Vec<BlockedChange> = Vec::new();
    let mut seen_clsids: HashSet<String> = HashSet::new();

    for item in items {
        let Some(raw_clsid) = item.probe_clsid.as_deref() else {
            continue;
        };
        let Some(clsid) = normalize_clsid(raw_clsid) else {
            continue;
        };
        if !seen_clsids.insert(clsid.clone()) {
            continue;
        }
        let is_currently_blocked = blocked_upper.contains(&clsid);
        match item.visibility {
            MenuVisibility::Hide if !is_currently_blocked => {
                changes.push(BlockedChange {
                    clsid,
                    label: item.display_zh.clone(),
                    block: true,
                });
            }
            MenuVisibility::Show | MenuVisibility::Group if is_currently_blocked => {
                changes.push(BlockedChange {
                    clsid,
                    label: item.display_zh.clone(),
                    block: false,
                });
            }
            _ => {}
        }
    }

    changes
}

/// Reads currently blocked CLSID entries from `HKCU\...\Shell Extensions\Blocked`.
///
/// Returns an empty map when the key does not exist or on non-Windows hosts.
#[must_use]
pub fn read_hkcu_blocked() -> HashMap<String, String> {
    let mut out = HashMap::new();
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(HKCU_BLOCKED_KEY) {
            for (name, _) in key.enum_values().flatten() {
                if let Some(clsid) = normalize_clsid(&name) {
                    let label = key.get_value::<String, _>(&name).unwrap_or_default();
                    out.insert(clsid, label);
                }
            }
        }
    }
    out
}

/// Parses an OpenShellMenu `HKCU` COM-handler disable overlay value (`"-{CLSID}"`),
/// returning the normalized uppercase `{CLSID}` when matched.
#[must_use]
pub fn parse_disabled_com_overlay(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix('-')?;
    normalize_clsid(rest)
}

/// Synchronizes per-user `HKCU\Software\Classes\<scope>\shellex\ContextMenuHandlers\<handler>`
/// `"-{CLSID}"` disable overlays against `blocked_clsids` for `HKLM`-registered COM handlers.
///
/// Windows 11 ignores `Shell Extensions\Blocked` for several built-in `shell32.dll` handlers
/// such as `SendTo` (`{7BA4C740-9E81-11CF-99D3-00AA004AE837}`). Writing a reversible per-user
/// `"-{CLSID}"` default value under `HKCU\Software\Classes\...\ContextMenuHandlers\<name>`
/// overrides the `HKLM` registration in `HKEY_CLASSES_ROOT` with zero UAC, and deleting that
/// `HKCU` subkey cleanly restores the `HKLM` handler.
///
/// # Errors
/// Returns an error string if writing or deleting an `HKCU` overlay key fails on Windows.
pub fn sync_hkcu_com_handler_overlays(
    blocked_clsids: &HashMap<String, String>,
) -> Result<usize, String> {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;

        let blocked_set: HashSet<String> = blocked_clsids
            .keys()
            .filter_map(|k| normalize_clsid(k))
            .collect();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let mut changed = 0usize;

        for scope in COM_HANDLER_SCOPES {
            let hklm_scope = format!("SOFTWARE\\Classes\\{scope}");
            let Ok(hklm_handlers) = hklm.open_subkey(&hklm_scope) else {
                continue;
            };
            let handler_names = hklm_handlers.enum_keys().flatten().take(64);
            for handler_name in handler_names {
                if handler_name.trim().is_empty() || handler_name.contains('\\') {
                    continue;
                }
                let Ok(hklm_sub) = hklm_handlers.open_subkey(&handler_name) else {
                    continue;
                };
                let Ok(default_val) = hklm_sub.get_value::<String, _>("") else {
                    continue;
                };
                let Some(clsid) = normalize_clsid(&default_val) else {
                    continue;
                };
                let hkcu_subpath = format!("Software\\Classes\\{scope}\\{handler_name}");
                let disabled_marker = format!("-{clsid}");

                if blocked_set.contains(&clsid) {
                    let existing_val = hkcu
                        .open_subkey(&hkcu_subpath)
                        .ok()
                        .and_then(|k| k.get_value::<String, _>("").ok());
                    let already_matches = existing_val
                        .as_deref()
                        .is_some_and(|v| v.trim().eq_ignore_ascii_case(&disabled_marker));
                    if already_matches {
                        continue;
                    }
                    // Never clobber an unrelated custom user HKCU COM registration.
                    let can_write = existing_val.as_deref().is_none_or(|v| {
                        v.trim().is_empty() || parse_disabled_com_overlay(v).is_some()
                    });
                    if can_write {
                        let (key, _) = hkcu.create_subkey(&hkcu_subpath).map_err(|err| {
                            format!("failed to create HKCU COM overlay {hkcu_subpath}: {err}")
                        })?;
                        key.set_value("", &disabled_marker).map_err(|err| {
                            format!("failed to write HKCU COM overlay {hkcu_subpath}: {err}")
                        })?;
                        changed += 1;
                    }
                } else if let Ok(key) = hkcu.open_subkey(&hkcu_subpath) {
                    let is_our_overlay = key
                        .get_value::<String, _>("")
                        .ok()
                        .and_then(|v| parse_disabled_com_overlay(&v))
                        .is_some_and(|c| c == clsid);
                    drop(key);
                    if is_our_overlay {
                        hkcu.delete_subkey_all(&hkcu_subpath).map_err(|err| {
                            format!("failed to remove HKCU COM overlay {hkcu_subpath}: {err}")
                        })?;
                        changed += 1;
                    }
                }
            }
        }
        Ok(changed)
    }
    #[cfg(not(windows))]
    {
        let _ = blocked_clsids;
        Ok(0)
    }
}

/// Applies planned [`BlockedChange`] operations to `HKCU\...\Shell Extensions\Blocked`.
///
/// # Errors
/// Returns an error message if creating the key or writing/deleting a value fails on Windows.
pub fn apply_blocked_changes(changes: &[BlockedChange]) -> Result<(), String> {
    #[cfg(windows)]
    {
        if changes.is_empty() {
            return Ok(());
        }
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(HKCU_BLOCKED_KEY)
            .map_err(|err| format!("failed to open HKCU Blocked key: {err}"))?;
        for change in changes {
            if change.block {
                key.set_value(&change.clsid, &change.label)
                    .map_err(|err| format!("failed to block {}: {err}", change.clsid))?;
            } else {
                // Remove case-insensitively in case an existing entry used lowercase hex.
                let matching: Vec<String> = key
                    .enum_values()
                    .flatten()
                    .map(|(n, _)| n)
                    .filter(|n| normalize_clsid(n).as_deref() == Some(change.clsid.as_str()))
                    .collect();
                for exact_name in matching {
                    if let Err(err) = key.delete_value(&exact_name) {
                        if err.kind() != std::io::ErrorKind::NotFound {
                            return Err(format!("failed to unblock {exact_name}: {err}"));
                        }
                    }
                }
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = changes;
        Ok(())
    }
}

/// Returns `true` when `raw_key` is a safe single registry subkey segment for a classic verb.
#[must_use]
pub fn is_valid_verb_name(raw_key: &str) -> bool {
    let trimmed = raw_key.trim();
    !trimmed.is_empty()
        && !trimmed.starts_with('.')
        && !trimmed.contains('\\')
        && !trimmed.contains('/')
        && !trimmed.contains('\0')
}

/// Returns `true` when `item` represents a classic registry `shell` verb (no CLSID, not a
/// hardcoded `shell32.dll` desktop built-in).
#[must_use]
pub fn is_classic_shell_verb(item: &MenuItem) -> bool {
    item.probe_clsid
        .as_deref()
        .and_then(normalize_clsid)
        .is_none()
        && !item.id.starts_with("builtin_")
        && item.source != ItemSource::ShellNss
        && is_valid_verb_name(&item.raw_key)
}

/// Computes normalized relative scope keys (`"<scope>\\<verb>"`) matching `item`.
#[must_use]
pub fn classic_verb_scope_keys(item: &MenuItem) -> Vec<String> {
    if !is_classic_shell_verb(item) {
        return Vec::new();
    }
    let verb = item.raw_key.trim();
    let origin_low = item
        .protection
        .as_ref()
        .map(|p| p.origin.to_ascii_lowercase())
        .unwrap_or_default();
    let mut keys: Vec<String> = Vec::new();
    let push_unique = |out: &mut Vec<String>, scope: &str| {
        let candidate = format!("{scope}\\{verb}");
        if !out.iter().any(|k| k.eq_ignore_ascii_case(&candidate)) {
            out.push(candidate);
        }
    };

    if origin_low.contains("desktopbackground\\shell") {
        push_unique(&mut keys, "DesktopBackground\\Shell");
        return keys;
    }

    // If the scanned item carries a concrete `HKCU`/`HKLM\Software\Classes\<scope>\shell`
    // origin (e.g. a dynamically discovered ProgID or custom extension scope), use it directly.
    if let Some(origin) = item.protection.as_ref().map(|p| p.origin.as_str()) {
        let lower = origin.to_ascii_lowercase();
        if let Some(pos) = lower.find("\\classes\\") {
            let rel = &origin[pos + "\\classes\\".len()..];
            let rel_clean = rel
                .split(" (")
                .next()
                .unwrap_or(rel)
                .trim()
                .trim_end_matches('\\');
            if rel_clean.to_ascii_lowercase().ends_with("\\shell") {
                push_unique(&mut keys, rel_clean);
            }
        }
    }

    for scene in &item.scenes {
        match scene {
            SceneFilter::File => {
                push_unique(&mut keys, "*\\shell");
            }
            SceneFilter::CustomExt(ext) => {
                let clean = ext.trim().trim_start_matches('.').to_ascii_lowercase();
                if !clean.is_empty() {
                    push_unique(
                        &mut keys,
                        &format!("SystemFileAssociations\\.{clean}\\shell"),
                    );
                }
            }
            SceneFilter::Image => {
                push_unique(&mut keys, "SystemFileAssociations\\image\\shell");
                push_unique(&mut keys, "SystemFileAssociations\\.jpg\\shell");
                push_unique(&mut keys, "SystemFileAssociations\\.png\\shell");
            }
            SceneFilter::Dir => {
                push_unique(&mut keys, "Directory\\shell");
            }
            SceneFilter::Desktop => {
                push_unique(&mut keys, "Directory\\Background\\shell");
            }
            SceneFilter::All => {}
        }
    }
    if keys.is_empty() {
        if origin_low.contains("directory\\background\\shell") {
            push_unique(&mut keys, "Directory\\Background\\shell");
        } else if origin_low.contains("directory\\shell") {
            push_unique(&mut keys, "Directory\\shell");
        } else if origin_low.contains("*\\shell") {
            push_unique(&mut keys, "*\\shell");
        }
    }
    keys
}

/// Returns `true` if any matching scope of `item` currently has `LegacyDisable` under `HKCU`.
#[must_use]
pub fn is_classic_verb_hkcu_disabled(item: &MenuItem, snap: &ClassicVerbSnapshot) -> bool {
    classic_verb_scope_keys(item)
        .iter()
        .any(|k| snap.hkcu_disabled.contains(&k.to_ascii_lowercase()))
}

/// Returns `true` if any matching scope of `item` is locked hidden by `HKLM` flags
/// (`LegacyDisable`, `ProgrammaticAccessOnly`, or `Extended`).
#[must_use]
pub fn is_classic_verb_hklm_locked(item: &MenuItem, snap: &ClassicVerbSnapshot) -> bool {
    classic_verb_scope_keys(item)
        .iter()
        .any(|k| snap.hklm_locked.contains(&k.to_ascii_lowercase()))
}

/// Returns `true` if `item` is hidden by system/vendor flags (`HKLM` locked/Extended or
/// `HKCU` `ProgrammaticAccessOnly` / `HideBasedOnVelocityId`) rather than user-blocked.
#[must_use]
pub fn is_system_hidden_verb(item: &MenuItem, snap: &ClassicVerbSnapshot) -> bool {
    if item
        .probe_clsid
        .as_deref()
        .and_then(normalize_clsid)
        .is_some()
    {
        return false;
    }
    classic_verb_scope_keys(item).iter().any(|k| {
        let low = k.to_ascii_lowercase();
        snap.hklm_locked.contains(&low) || snap.hkcu_app_hidden.contains(&low)
    })
}

/// Returns `true` when `item` can be hidden or restored natively (CLSID block or classic verb).
///
/// Only hardcoded `shell32.dll` built-ins (`builtin_*` / `ItemSource::ShellNss`) return `false`.
#[must_use]
pub fn can_manage_item_native(item: &MenuItem, _snap: &ClassicVerbSnapshot) -> bool {
    if item
        .probe_clsid
        .as_deref()
        .and_then(normalize_clsid)
        .is_some()
    {
        return true;
    }
    is_classic_shell_verb(item)
}

/// Returns `true` when a hidden `item` can be restored (CLSID unblock, `HKCU` cleanup, or
/// single-UAC `HKLM` flag removal on save).
#[must_use]
pub fn can_restore_item_native(item: &MenuItem, snap: &ClassicVerbSnapshot) -> bool {
    can_manage_item_native(item, snap)
}

/// Scans `HKCU` and `HKLM` classic `shell` scopes read-only to capture current override states.
#[must_use]
pub fn read_classic_verb_snapshot() -> ClassicVerbSnapshot {
    let mut snap = ClassicVerbSnapshot::default();
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        for scope in CLASSIC_SHELL_SCOPES {
            let hkcu_path = format!("Software\\Classes\\{scope}");
            if let Ok(shell) = hkcu.open_subkey(&hkcu_path) {
                let verb_names = shell.enum_keys().flatten().take(128);
                for name in verb_names {
                    if !is_valid_verb_name(&name) {
                        continue;
                    }
                    let id = format!("{scope}\\{name}").to_ascii_lowercase();
                    snap.existing_scopes.insert(id.clone());
                    if let Ok(sub) = shell.open_subkey(&name) {
                        let found: Vec<String> = CLASSIC_HIDE_FLAGS
                            .iter()
                            .filter(|f| sub.get_raw_value(f).is_ok())
                            .map(|f| (*f).to_string())
                            .collect();
                        if !found.is_empty() {
                            if found
                                .iter()
                                .any(|f| f.eq_ignore_ascii_case(LEGACY_DISABLE_VALUE))
                            {
                                snap.hkcu_disabled.insert(id.clone());
                            }
                            if found.iter().any(|f| {
                                f.eq_ignore_ascii_case("ProgrammaticAccessOnly")
                                    || f.eq_ignore_ascii_case("HideBasedOnVelocityId")
                            }) {
                                snap.hkcu_app_hidden.insert(id.clone());
                            }
                            snap.hkcu_flags.insert(id, found);
                        }
                    }
                }
            }
            let hklm_path = format!("SOFTWARE\\Classes\\{scope}");
            if let Ok(shell) = hklm.open_subkey(&hklm_path) {
                let verb_names = shell.enum_keys().flatten().take(128);
                for name in verb_names {
                    if !is_valid_verb_name(&name) {
                        continue;
                    }
                    let id = format!("{scope}\\{name}").to_ascii_lowercase();
                    snap.existing_scopes.insert(id.clone());
                    if let Ok(sub) = shell.open_subkey(&name) {
                        let found: Vec<String> = CLASSIC_HIDE_FLAGS
                            .iter()
                            .filter(|f| sub.get_raw_value(f).is_ok())
                            .map(|f| (*f).to_string())
                            .collect();
                        let locked = found.iter().any(|f| {
                            f.eq_ignore_ascii_case(LEGACY_DISABLE_VALUE)
                                || f.eq_ignore_ascii_case("ProgrammaticAccessOnly")
                                || f.eq_ignore_ascii_case("Extended")
                        });
                        if locked {
                            snap.hklm_locked.insert(id.clone());
                        }
                        if !found.is_empty() {
                            snap.hklm_flags.insert(id, found);
                        }
                    }
                }
            }
        }
    }
    snap
}

/// Computes the minimal set of classic `shell` verb changes to match `items`'s desired
/// `Show` / `Hide` visibility.
///
/// - Hiding (`Hide`) writes `LegacyDisable = ""` strictly under `HKCU` (zero UAC).
/// - Showing (`Show` / `Group`) clears hiding flags under `HKCU` (zero UAC) and, only if
///   `HKLM` holds locking flags, queues a single-UAC `HKLM` flag-removal change.
#[must_use]
pub fn plan_classic_verb_changes(
    items: &[MenuItem],
    snap: &ClassicVerbSnapshot,
) -> Vec<ClassicVerbChange> {
    let mut changes: Vec<ClassicVerbChange> = Vec::new();
    let mut seen: HashSet<(ClassicVerbHive, String)> = HashSet::new();

    for item in items {
        if !is_classic_shell_verb(item) {
            continue;
        }
        let scene_tag = if item.scenes.len() == 1 {
            match &item.scenes[0] {
                SceneFilter::Desktop => Some("桌面"),
                SceneFilter::Dir => Some("文件夹"),
                SceneFilter::File => Some("文件"),
                SceneFilter::Image => Some("图片"),
                _ => None,
            }
        } else {
            None
        };
        let display_label = match scene_tag {
            Some(tag) => format!("{} ({tag})", item.display_zh),
            None => item.display_zh.clone(),
        };
        for scope_key in classic_verb_scope_keys(item) {
            let low = scope_key.to_ascii_lowercase();
            if !snap.existing_scopes.contains(&low) {
                continue;
            }
            let hkcu_subkey = format!("Software\\Classes\\{scope_key}");
            let hklm_subkey = format!("SOFTWARE\\Classes\\{scope_key}");
            match item.visibility {
                MenuVisibility::Hide => {
                    let already_hidden =
                        snap.hkcu_disabled.contains(&low) || snap.hklm_locked.contains(&low);
                    if !already_hidden
                        && seen.insert((ClassicVerbHive::Hkcu, hkcu_subkey.to_ascii_lowercase()))
                    {
                        changes.push(ClassicVerbChange {
                            hive: ClassicVerbHive::Hkcu,
                            hkcu_subkey,
                            label: display_label.clone(),
                            hide: true,
                            flags_to_remove: Vec::new(),
                        });
                    }
                }
                MenuVisibility::Show | MenuVisibility::Group => {
                    if let Some(flags) = snap.hkcu_flags.get(&low) {
                        if !flags.is_empty()
                            && seen
                                .insert((ClassicVerbHive::Hkcu, hkcu_subkey.to_ascii_lowercase()))
                        {
                            changes.push(ClassicVerbChange {
                                hive: ClassicVerbHive::Hkcu,
                                hkcu_subkey,
                                label: display_label.clone(),
                                hide: false,
                                flags_to_remove: flags.clone(),
                            });
                        }
                    } else if snap.hkcu_disabled.contains(&low)
                        && seen.insert((ClassicVerbHive::Hkcu, hkcu_subkey.to_ascii_lowercase()))
                    {
                        changes.push(ClassicVerbChange {
                            hive: ClassicVerbHive::Hkcu,
                            hkcu_subkey,
                            label: display_label.clone(),
                            hide: false,
                            flags_to_remove: vec![LEGACY_DISABLE_VALUE.to_string()],
                        });
                    }
                    if snap.hklm_locked.contains(&low) {
                        let flags = snap.hklm_flags.get(&low).cloned().unwrap_or_else(|| {
                            vec![
                                LEGACY_DISABLE_VALUE.to_string(),
                                "ProgrammaticAccessOnly".to_string(),
                                "Extended".to_string(),
                                "HideBasedOnVelocityId".to_string(),
                            ]
                        });
                        if !flags.is_empty()
                            && seen
                                .insert((ClassicVerbHive::Hklm, hklm_subkey.to_ascii_lowercase()))
                        {
                            changes.push(ClassicVerbChange {
                                hive: ClassicVerbHive::Hklm,
                                hkcu_subkey: hklm_subkey,
                                label: display_label.clone(),
                                hide: false,
                                flags_to_remove: flags,
                            });
                        }
                    }
                }
            }
        }
    }
    changes
}

/// Applies planned [`ClassicVerbChange`] entries.
///
/// `HKCU` changes execute directly in-process (zero UAC) and remove empty `HKCU` verb keys
/// on restore. `HKLM` flag removals run only when non-empty in one single UAC PowerShell batch.
///
/// # Errors
/// Returns an error message if writing/deleting a registry value fails or UAC is cancelled.
pub fn apply_classic_verb_changes(changes: &[ClassicVerbChange]) -> Result<(), String> {
    #[cfg(windows)]
    {
        if changes.is_empty() {
            return Ok(());
        }
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut hklm_changes: Vec<&ClassicVerbChange> = Vec::new();
        for change in changes {
            if change.hive == ClassicVerbHive::Hklm {
                hklm_changes.push(change);
                continue;
            }
            if change.hide {
                let (key, _) = hkcu
                    .create_subkey(&change.hkcu_subkey)
                    .map_err(|err| format!("failed to create {}: {err}", change.hkcu_subkey))?;
                key.set_value(LEGACY_DISABLE_VALUE, &"")
                    .map_err(|err| format!("failed to disable {}: {err}", change.hkcu_subkey))?;
            } else if let Ok(key) =
                hkcu.open_subkey_with_flags(&change.hkcu_subkey, KEY_READ | KEY_WRITE)
            {
                let to_del = if change.flags_to_remove.is_empty() {
                    vec![LEGACY_DISABLE_VALUE.to_string()]
                } else {
                    change.flags_to_remove.clone()
                };
                for flag in to_del {
                    if let Err(err) = key.delete_value(&flag) {
                        if err.kind() != std::io::ErrorKind::NotFound {
                            return Err(format!(
                                "failed to remove {flag} from {}: {err}",
                                change.hkcu_subkey
                            ));
                        }
                    }
                }
                let has_values = key.enum_values().next().is_some();
                let has_subkeys = key.enum_keys().next().is_some();
                drop(key);
                if !has_values && !has_subkeys {
                    let _ = hkcu.delete_subkey(&change.hkcu_subkey);
                }
            }
        }

        if !hklm_changes.is_empty() {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let mut script = String::from("$ErrorActionPreference = 'Stop'\n");
            for change in hklm_changes {
                let key_esc = change.hkcu_subkey.replace('\'', "''");
                let full_path = format!("Registry::{}\\{}", change.hive.full_name(), key_esc);
                for flag in &change.flags_to_remove {
                    let flag_esc = flag.replace('\'', "''");
                    script.push_str(&format!(
                        "Remove-ItemProperty -LiteralPath '{full_path}' -Name '{flag_esc}' -ErrorAction SilentlyContinue\n"
                    ));
                }
            }
            let script_path = crate::backup::write_ps1_script_unique("osm_classic_verbs", &script)
                .map_err(|err| format!("failed to write classic verb script: {err}"))?;
            let sp_esc = script_path.display().to_string().replace('\'', "''");
            let launcher = format!(
                "try {{ $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-WindowStyle','Hidden','-File','{sp_esc}') -Verb RunAs -Wait -PassThru -ErrorAction Stop; if ($null -eq $p) {{ exit 1 }}; exit $p.ExitCode }} catch {{ exit 1223 }}"
            );
            let status_res = Command::new("powershell")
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
                .status();
            let _ = std::fs::remove_file(&script_path);
            let status = status_res.map_err(|err| format!("failed to run PowerShell: {err}"))?;
            if !status.success() {
                return match status.code() {
                    Some(1223) => Err("UAC 授权已取消，系统级菜单项未修改".to_string()),
                    other => Err(format!("更新系统级菜单项失败 (exit code: {other:?})")),
                };
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = changes;
        Ok(())
    }
}

/// Restores `HKCU\...\Shell Extensions\Blocked` to match `target_blocked` exactly.
///
/// Zero `unsafe`, zero elevation required.
///
/// # Errors
/// Returns a human-readable error if updating `HKCU` fails.
pub fn restore_hkcu_blocked_snapshot(
    target_blocked: &std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    let current = read_hkcu_blocked();
    let mut changes: Vec<BlockedChange> = Vec::new();
    for (clsid, label) in &current {
        if !target_blocked.contains_key(clsid) {
            changes.push(BlockedChange {
                clsid: clsid.clone(),
                label: label.clone(),
                block: false,
            });
        }
    }
    for (clsid, label) in target_blocked {
        if !current.contains_key(clsid) {
            changes.push(BlockedChange {
                clsid: clsid.clone(),
                label: label.clone(),
                block: true,
            });
        }
    }
    apply_blocked_changes(&changes)
}

/// Restores `HKCU\Software\Classes\<scope>\<verb>\LegacyDisable` flags to match `target_disabled`.
///
/// # Errors
/// Returns a human-readable error if updating `HKCU` fails.
pub fn restore_classic_hkcu_disabled(target_disabled: &[String]) -> Result<(), String> {
    let snap = read_classic_verb_snapshot();
    let target_set: HashSet<String> = target_disabled
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    let mut changes: Vec<ClassicVerbChange> = Vec::new();
    for cur in &snap.hkcu_disabled {
        if !target_set.contains(cur) {
            changes.push(ClassicVerbChange {
                hive: ClassicVerbHive::Hkcu,
                hkcu_subkey: format!("Software\\Classes\\{cur}"),
                label: cur.clone(),
                hide: false,
                flags_to_remove: vec![LEGACY_DISABLE_VALUE.to_string()],
            });
        }
    }
    for wanted in &target_set {
        if !snap.hkcu_disabled.contains(wanted) {
            changes.push(ClassicVerbChange {
                hive: ClassicVerbHive::Hkcu,
                hkcu_subkey: format!("Software\\Classes\\{wanted}"),
                label: wanted.clone(),
                hide: true,
                flags_to_remove: Vec::new(),
            });
        }
    }
    apply_classic_verb_changes(&changes)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        can_manage_item_native, classic_verb_scope_keys, normalize_clsid, plan_blocked_changes,
        plan_classic_verb_changes, ClassicVerbSnapshot,
    };
    use crate::model::{ItemSource, MenuItem, MenuVisibility, ProtectionInfo, SceneFilter};

    fn make_item(id: &str, clsid: Option<&str>, vis: MenuVisibility) -> MenuItem {
        MenuItem {
            id: id.to_string(),
            raw_key: id.to_string(),
            display_zh: format!("显示-{id}"),
            display_en: id.to_string(),
            category_zh: String::new(),
            category_en: String::new(),
            source: ItemSource::HklmProtected,
            scenes: vec![SceneFilter::Desktop],
            visibility: vis,
            group_id: None,
            protection: None,
            in_more_options: false,
            is_dynamic: false,
            probe_clsid: clsid.map(str::to_string),
            probe_kind: clsid.map(|_| "explorer".to_string()),
            runtime_state: None,
            children: Vec::new(),
            icon_path: None,
            scene_states: std::collections::BTreeMap::new(),
            scene_order: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn normalize_clsid_validates_and_uppercases_guid() {
        assert_eq!(
            normalize_clsid(" {9f156763-7844-4dc4-b2b1-901f640f5155} "),
            Some("{9F156763-7844-4DC4-B2B1-901F640F5155}".to_string())
        );
        assert_eq!(normalize_clsid("not-a-guid"), None);
        assert_eq!(
            normalize_clsid("9f156763-7844-4dc4-b2b1-901f640f5155"),
            None
        );
        assert_eq!(
            normalize_clsid("{9f156763-7844-4dc4-b2b1-901f640f515z}"),
            None
        );
    }

    #[test]
    fn plan_blocked_changes_blocks_hidden_and_unblocks_shown_without_duplicates() {
        let term = "{9F156763-7844-4DC4-B2B1-901F640F5155}";
        let code = "{12345678-1234-1234-1234-1234567890AB}";
        let amd = "{FDADFEE3-02D1-4E7C-A511-380F4C98D73B}";
        let items = vec![
            make_item(
                "term",
                Some(&term.to_ascii_lowercase()),
                MenuVisibility::Hide,
            ),
            make_item("term_dup", Some(term), MenuVisibility::Hide),
            make_item("code", Some(code), MenuVisibility::Show),
            make_item("amd", Some(amd), MenuVisibility::Show),
            make_item("view", None, MenuVisibility::Hide),
        ];

        let mut currently = HashMap::new();
        currently.insert(code.to_ascii_lowercase(), "VS Code".to_string());

        let changes = plan_blocked_changes(&items, &currently);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].clsid, term);
        assert!(changes[0].block);
        assert_eq!(changes[1].clsid, code);
        assert!(!changes[1].block);
    }

    #[test]
    fn classic_verb_helpers_plan_hkcu_overrides_and_respect_hklm_locks() {
        let mut git_shell = make_item("hklm_dir_git_shell", None, MenuVisibility::Hide);
        git_shell.raw_key = "git_shell".to_string();
        git_shell.scenes = vec![SceneFilter::Dir, SceneFilter::Desktop];
        git_shell.protection = Some(ProtectionInfo {
            origin: "HKLM\\SOFTWARE\\Classes\\Directory\\shell".to_string(),
            reason_zh: String::new(),
            reason_en: String::new(),
        });

        let mut display = make_item("hklm_deskbg_display", None, MenuVisibility::Show);
        display.raw_key = "Display".to_string();
        display.scenes = vec![SceneFilter::Desktop];
        display.protection = Some(ProtectionInfo {
            origin: "HKLM\\SOFTWARE\\Classes\\DesktopBackground\\Shell".to_string(),
            reason_zh: String::new(),
            reason_en: String::new(),
        });

        let mut git_gui = make_item("hklm_dir_git_gui", None, MenuVisibility::Show);
        git_gui.raw_key = "git_gui".to_string();
        git_gui.scenes = vec![SceneFilter::Dir, SceneFilter::Desktop];

        assert_eq!(
            classic_verb_scope_keys(&display),
            vec!["DesktopBackground\\Shell\\Display"]
        );
        assert_eq!(
            classic_verb_scope_keys(&git_shell),
            vec![
                "Directory\\shell\\git_shell",
                "Directory\\Background\\shell\\git_shell"
            ]
        );

        let mut snap = ClassicVerbSnapshot::default();
        snap.existing_scopes
            .insert("directory\\shell\\git_shell".to_string());
        snap.existing_scopes
            .insert("directory\\background\\shell\\git_shell".to_string());
        snap.existing_scopes
            .insert("desktopbackground\\shell\\display".to_string());
        snap.hkcu_disabled
            .insert("desktopbackground\\shell\\display".to_string());
        snap.existing_scopes
            .insert("directory\\background\\shell\\git_gui".to_string());
        snap.hklm_locked
            .insert("directory\\background\\shell\\git_gui".to_string());

        assert!(can_manage_item_native(&git_shell, &snap));
        assert!(can_manage_item_native(&display, &snap));
        assert!(can_manage_item_native(&git_gui, &snap));
        assert!(!can_manage_item_native(
            &make_item("builtin_desktop_refresh", None, MenuVisibility::Show),
            &snap
        ));

        let changes = plan_classic_verb_changes(&[git_shell, display, git_gui], &snap);
        assert_eq!(changes.len(), 4);
        assert!(changes[0].hide);
        assert_eq!(
            changes[0].hkcu_subkey,
            "Software\\Classes\\Directory\\shell\\git_shell"
        );
        assert!(changes[1].hide);
        assert_eq!(
            changes[1].hkcu_subkey,
            "Software\\Classes\\Directory\\Background\\shell\\git_shell"
        );
        assert!(!changes[2].hide);
        assert_eq!(
            changes[2].hkcu_subkey,
            "Software\\Classes\\DesktopBackground\\Shell\\Display"
        );
        assert!(!changes[3].hide);
        assert_eq!(changes[3].hive, super::ClassicVerbHive::Hklm);
        assert_eq!(
            changes[3].hkcu_subkey,
            "SOFTWARE\\Classes\\Directory\\Background\\shell\\git_gui"
        );
    }

    #[test]
    fn parse_disabled_com_overlay_validates_dash_prefixed_clsid() {
        assert_eq!(
            super::parse_disabled_com_overlay("-{7ba4c740-9e81-11cf-99d3-00aa004ae837}").as_deref(),
            Some("{7BA4C740-9E81-11CF-99D3-00AA004AE837}")
        );
        assert_eq!(
            super::parse_disabled_com_overlay("{7BA4C740-9E81-11CF-99D3-00AA004AE837}"),
            None
        );
        assert_eq!(super::parse_disabled_com_overlay("-not-a-guid"), None);
    }
}
