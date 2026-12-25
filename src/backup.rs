//! Automatic backup and one-click rollback for `shell.nss` and `HKCU` OpenWith snapshots.
//!
//! Default storage location on Windows is `%LOCALAPPDATA%\OpenShellMenu\backups\`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::OpenWithEntry;
use crate::openwith_reg::OpenWithListSnapshot;

/// Maximum number of backup snapshots retained before pruning oldest entries.
pub const MAX_BACKUPS: usize = 20;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static BAK_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Native Windows 11 context-menu registry snapshot captured before applying changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeBackupState {
    /// Snapshot of `HKCU\...\Shell Extensions\Blocked` (`{CLSID}` -> label).
    #[serde(default)]
    pub blocked_clsids: BTreeMap<String, String>,
    /// Lowercase `<scope>\<verb>` keys that had `LegacyDisable` under `HKCU\Software\Classes`.
    #[serde(default)]
    pub classic_disabled_keys: Vec<String>,
    /// Dotted extensions whose `ShellNew` subkey was disabled (`.zip`, `.txt`, etc.).
    #[serde(default)]
    pub disabled_shell_new_exts: Vec<String>,
}

/// Metadata describing a stored backup snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupEntry {
    /// Directory/snapshot ID (timestamped with monotonic sequence).
    pub id: String,
    /// UTC creation time.
    pub created_at: DateTime<Utc>,
    /// Human-readable note describing why the backup was created.
    pub note: String,
    /// Path to the snapshot directory.
    pub snapshot_dir: PathBuf,
    /// True if an `HKCU` OpenWith snapshot JSON file is present.
    pub has_hkcu_snapshot: bool,
    /// Human-readable Chinese summary of the changes captured by this backup.
    #[serde(default)]
    pub summary_zh: String,
    /// Human-readable English summary of the changes captured by this backup.
    #[serde(default)]
    pub summary_en: String,
    /// True if this snapshot includes full native menu registry state (`native_state.json`).
    #[serde(default)]
    pub has_native_state: bool,
}

impl BackupEntry {
    /// Formats `created_at` in the user's local timezone (`YYYY-MM-DD HH:MM:SS`).
    #[must_use]
    pub fn local_time_label(&self) -> String {
        self.created_at
            .with_timezone(&Local)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
    }
}

/// Restored contents read from a backup snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredSnapshot {
    /// Original `shell.nss` text.
    pub nss_content: String,
    /// Original `HKCU` OpenWith entry metadata.
    pub hkcu_entries: Vec<OpenWithEntry>,
    /// Original raw `HKCU\...\OpenWithList` snapshots (`a..=z` + `MRUList`).
    pub open_with_snapshots: Vec<OpenWithListSnapshot>,
    /// Optional native Windows 11 registry state snapshot (`native_state.json`).
    pub native_state: Option<NativeBackupState>,
}

/// Errors produced by backup creation, listing, or rollback.
#[derive(Debug, Error)]
pub enum BackupError {
    /// Filesystem I/O failure.
    #[error("backup I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON serialization/deserialization failure.
    #[error("backup JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// Requested snapshot directory does not exist.
    #[error("backup snapshot not found: {0}")]
    NotFound(String),
}

/// Returns the default app data root directory (`%LOCALAPPDATA%\OpenShellMenu` on Windows).
#[must_use]
pub fn default_app_data_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data).join("OpenShellMenu");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("OpenShellMenu");
    }
    std::env::temp_dir().join("OpenShellMenu")
}

/// Returns the default backup root directory (`%LOCALAPPDATA%\OpenShellMenu\backups` on Windows).
#[must_use]
pub fn default_backup_dir() -> PathBuf {
    default_app_data_dir().join("backups")
}

/// Returns the staging directory used for temporary `shell.nss` and `imports/theme.nss` writes.
#[must_use]
pub fn default_staging_dir() -> PathBuf {
    default_app_data_dir().join("staging")
}

/// Saves a backup snapshot containing `shell.nss`, `hkcu_snapshot.json`,
/// `open_with_list_snapshots.json`, optional `native_state.json`, and `meta.json`.
///
/// # Errors
/// Returns [`BackupError`] if writing the snapshot directory or files fails.
#[allow(clippy::too_many_arguments)]
pub fn create_backup_full(
    base_dir: &Path,
    nss_content: &str,
    hkcu_entries: &[OpenWithEntry],
    open_with_snapshots: &[OpenWithListSnapshot],
    native_state: Option<&NativeBackupState>,
    note: &str,
    summary_zh: &str,
    summary_en: &str,
) -> Result<BackupEntry, BackupError> {
    fs::create_dir_all(base_dir)?;
    let now = Utc::now();
    let seq = BAK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut id = format!("{}-{seq:03}", now.format("bak-%Y%m%d-%H%M%S-%3f"));
    let mut attempt = seq + 1;
    while base_dir.join(&id).exists() {
        id = format!("{}-{attempt:03}", now.format("bak-%Y%m%d-%H%M%S-%3f"));
        attempt += 1;
    }

    let snapshot_dir = base_dir.join(&id);
    fs::create_dir_all(&snapshot_dir)?;

    write_file_atomic(&snapshot_dir.join("shell.nss"), nss_content)?;
    let hkcu_json = serde_json::to_string_pretty(hkcu_entries)?;
    write_file_atomic(&snapshot_dir.join("hkcu_snapshot.json"), &hkcu_json)?;
    let mru_json = serde_json::to_string_pretty(open_with_snapshots)?;
    write_file_atomic(
        &snapshot_dir.join("open_with_list_snapshots.json"),
        &mru_json,
    )?;
    let has_native_state = if let Some(ns) = native_state {
        let native_json = serde_json::to_string_pretty(ns)?;
        write_file_atomic(&snapshot_dir.join("native_state.json"), &native_json)?;
        true
    } else {
        false
    };

    let entry = BackupEntry {
        id,
        created_at: now,
        note: note.to_string(),
        snapshot_dir: snapshot_dir.clone(),
        has_hkcu_snapshot: true,
        summary_zh: summary_zh.to_string(),
        summary_en: summary_en.to_string(),
        has_native_state,
    };
    let meta_json = serde_json::to_string_pretty(&entry)?;
    write_file_atomic(&snapshot_dir.join("meta.json"), &meta_json)?;

    let _ = prune_old_backups(base_dir, MAX_BACKUPS);

    Ok(entry)
}

/// Saves a backup snapshot containing `shell.nss`, `hkcu_snapshot.json`,
/// `open_with_list_snapshots.json`, and `meta.json`.
///
/// # Errors
/// Returns [`BackupError`] if writing the snapshot directory or files fails.
pub fn create_backup_with_mru(
    base_dir: &Path,
    nss_content: &str,
    hkcu_entries: &[OpenWithEntry],
    open_with_snapshots: &[OpenWithListSnapshot],
    note: &str,
) -> Result<BackupEntry, BackupError> {
    create_backup_full(
        base_dir,
        nss_content,
        hkcu_entries,
        open_with_snapshots,
        None,
        note,
        "",
        "",
    )
}

/// Deletes a single backup snapshot directory safely inside `base_dir`.
///
/// Rejects path traversal attempts (e.g. `..` or path separators in `snapshot_id`).
///
/// # Errors
/// Returns [`BackupError::NotFound`] if `snapshot_id` is invalid or missing, or [`BackupError::Io`] on removal failure.
pub fn delete_backup(base_dir: &Path, snapshot_id: &str) -> Result<(), BackupError> {
    let trimmed = snapshot_id.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(BackupError::NotFound(snapshot_id.to_string()));
    }
    let target = base_dir.join(trimmed);
    if !target.is_dir() || !target.join("meta.json").is_file() {
        return Err(BackupError::NotFound(trimmed.to_string()));
    }
    fs::remove_dir_all(&target)?;
    Ok(())
}

/// Deletes all valid backup snapshot directories under `base_dir` and returns how many were removed.
///
/// # Errors
/// Returns [`BackupError`] if listing fails.
pub fn clear_backups(base_dir: &Path) -> Result<usize, BackupError> {
    let entries = list_backups(base_dir)?;
    let mut removed = 0usize;
    for entry in entries {
        if fs::remove_dir_all(&entry.snapshot_dir).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Deletes the oldest backup snapshot directories beyond `max_keep`.
///
/// Deletion errors are ignored so pruning never blocks saving new snapshots.
#[must_use]
pub fn prune_old_backups(base_dir: &Path, max_keep: usize) -> usize {
    let Ok(list) = list_backups(base_dir) else {
        return 0;
    };
    let mut removed = 0usize;
    let obsolete_entries = list.iter().skip(max_keep);
    for old in obsolete_entries {
        if fs::remove_dir_all(&old.snapshot_dir).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Saves a backup snapshot without raw `OpenWithList` snapshots.
///
/// # Errors
/// Returns [`BackupError`] if writing the snapshot directory or files fails.
pub fn create_backup(
    base_dir: &Path,
    nss_content: &str,
    hkcu_entries: &[OpenWithEntry],
    note: &str,
) -> Result<BackupEntry, BackupError> {
    create_backup_with_mru(base_dir, nss_content, hkcu_entries, &[], note)
}

/// Lists all backup snapshots under `base_dir`, ordered newest first.
///
/// # Errors
/// Returns [`BackupError`] if reading the directory fails.
pub fn list_backups(base_dir: &Path) -> Result<Vec<BackupEntry>, BackupError> {
    if !base_dir.exists() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for item in fs::read_dir(base_dir)? {
        let item = item?;
        let path = item.path();
        if !path.is_dir() {
            continue;
        }
        let meta_path = path.join("meta.json");
        if meta_path.is_file() {
            let content = fs::read_to_string(&meta_path)?;
            if let Ok(mut entry) = serde_json::from_str::<BackupEntry>(&content) {
                // Always override deserialized path with the actual directory to prevent traversal.
                entry.has_native_state =
                    entry.has_native_state || path.join("native_state.json").is_file();
                entry.snapshot_dir = path;
                entries.push(entry);
            }
        }
    }
    entries.sort_by_key(|a| std::cmp::Reverse((a.created_at, a.id.clone())));
    Ok(entries)
}

/// Writes `content` to a unique sibling temporary file and atomically renames it into place.
///
/// # Errors
/// Returns [`BackupError::Io`] if writing or renaming fails.
pub fn write_file_atomic(target: &Path, content: &str) -> Result<(), BackupError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let pid = std::process::id();
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        ".{}.{pid}.{seq}.tmp",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("openshellmenu")
    );
    let tmp_path = target.with_file_name(tmp_name);
    fs::write(&tmp_path, content)?;
    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(BackupError::Io(err));
    }
    Ok(())
}

/// Writes a temporary PowerShell script with an explicit UTF-8 BOM (`0xef 0xbb 0xbf`) into a
/// unique per-process filename under the user's private `%LOCALAPPDATA%\OpenShellMenu\tmp`
/// directory so Windows PowerShell 5.1 always decodes non-ASCII registry/path strings as UTF-8
/// and concurrent calls never collide on a shared `%TEMP%` filename.
///
/// # Errors
/// Returns [`std::io::Error`] if creating the private temp directory or writing the script fails.
pub fn write_ps1_script_unique(prefix: &str, script: &str) -> Result<PathBuf, std::io::Error> {
    let dir = default_app_data_dir().join("tmp");
    fs::create_dir_all(&dir)?;
    let pid = std::process::id();
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let safe_prefix: String = prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let stem = if safe_prefix.is_empty() {
        "script"
    } else {
        safe_prefix.as_str()
    };
    let path = dir.join(format!("{stem}_{pid}_{seq}.ps1"));
    let mut bytes = Vec::with_capacity(script.len() + 3);
    bytes.extend_from_slice(&[0xef, 0xbb, 0xbf]);
    bytes.extend_from_slice(script.as_bytes());
    fs::write(&path, bytes)?;
    Ok(path)
}

/// Restores `shell.nss`, `HKCU` OpenWith entries, and raw `OpenWithList` snapshots from a backup directory.
///
/// # Errors
/// Returns [`BackupError`] if the snapshot or required files are missing or malformed.
pub fn restore_backup(snapshot_dir: &Path) -> Result<RestoredSnapshot, BackupError> {
    let nss_path = snapshot_dir.join("shell.nss");
    if !nss_path.is_file() {
        return Err(BackupError::NotFound(nss_path.display().to_string()));
    }
    let nss_content = fs::read_to_string(&nss_path)?;
    let hkcu_path = snapshot_dir.join("hkcu_snapshot.json");
    let hkcu_entries = if hkcu_path.is_file() {
        let raw = fs::read_to_string(&hkcu_path)?;
        serde_json::from_str(&raw)?
    } else {
        Vec::new()
    };
    let mru_path = snapshot_dir.join("open_with_list_snapshots.json");
    let open_with_snapshots = if mru_path.is_file() {
        let raw = fs::read_to_string(&mru_path)?;
        serde_json::from_str(&raw)?
    } else {
        Vec::new()
    };

    let native_path = snapshot_dir.join("native_state.json");
    let native_state = if native_path.is_file() {
        let raw = fs::read_to_string(&native_path)?;
        Some(serde_json::from_str(&raw)?)
    } else {
        None
    };

    Ok(RestoredSnapshot {
        nss_content,
        hkcu_entries,
        open_with_snapshots,
        native_state,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{create_backup_with_mru, list_backups, restore_backup, MAX_BACKUPS};
    use crate::model::{ItemSource, MenuVisibility, OpenWithEntry};
    use crate::openwith_reg::parse_open_with_list;

    fn unique_temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("openshellmenu_{label}_{nanos}"))
    }

    #[test]
    fn create_list_and_restore_backup_roundtrip_with_mru() {
        let dir = unique_temp_dir("backup_test");
        let nss_orig = "// original\nitem(title=\"Keep\")\n";
        let ow = vec![OpenWithEntry {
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
        }];
        let mru = vec![parse_open_with_list(
            ".png",
            &[("a".to_string(), "ViewRS.exe".to_string())],
            "a",
        )];

        let created = create_backup_with_mru(&dir, nss_orig, &ow, &mru, "pre-save")
            .expect("backup creation succeeds");
        let second = create_backup_with_mru(&dir, nss_orig, &ow, &mru, "second-save")
            .expect("second backup creation succeeds");
        assert_ne!(
            created.id, second.id,
            "consecutive backups must not collide"
        );

        let listed = list_backups(&dir).expect("listing backups succeeds");
        assert_eq!(listed.len(), 2);

        let restored = restore_backup(&created.snapshot_dir).expect("restore succeeds");
        assert_eq!(restored.nss_content, nss_orig);
        assert_eq!(restored.hkcu_entries, ow);
        assert_eq!(restored.open_with_snapshots, mru);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_backup_native_state_delete_and_clear_roundtrip() {
        use super::{clear_backups, create_backup_full, delete_backup, NativeBackupState};
        use std::collections::BTreeMap;

        let dir = unique_temp_dir("backup_full_del");
        let mut blocked = BTreeMap::new();
        blocked.insert(
            "{E2BF9676-5F8F-435C-97EB-11607A5BEDF7}".to_string(),
            "共享".to_string(),
        );
        let native = NativeBackupState {
            blocked_clsids: blocked,
            classic_disabled_keys: vec!["directory\\background\\shell\\git_shell".to_string()],
            disabled_shell_new_exts: vec![".zip".to_string()],
        };
        let a = create_backup_full(
            &dir,
            "",
            &[],
            &[],
            Some(&native),
            "save",
            "隐藏：共享",
            "Hide: Share",
        )
        .expect("full backup a");
        let b = create_backup_full(
            &dir,
            "",
            &[],
            &[],
            Some(&native),
            "save",
            "恢复：共享",
            "Show: Share",
        )
        .expect("full backup b");
        assert!(a.has_native_state);
        assert_eq!(a.summary_zh, "隐藏：共享");
        assert_eq!(a.local_time_label().len(), 19);

        let restored = restore_backup(&a.snapshot_dir).expect("restore full");
        assert_eq!(restored.native_state.as_ref(), Some(&native));

        // Reject traversal.
        assert!(delete_backup(&dir, "../escape").is_err());

        // Delete single backup.
        delete_backup(&dir, &a.id).expect("delete a");
        let remaining = list_backups(&dir).expect("list");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, b.id);

        // Clear remaining.
        let cleared = clear_backups(&dir).expect("clear");
        assert_eq!(cleared, 1);
        assert!(list_backups(&dir).expect("list empty").is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_backup_prunes_oldest_entries_beyond_max_backups() {
        let dir = unique_temp_dir("backup_prune");
        let total = MAX_BACKUPS + 3;
        let mut created_ids = Vec::with_capacity(total);
        for i in 0..total {
            let entry = create_backup_with_mru(
                &dir,
                "// test
",
                &[],
                &[],
                &format!("bak-{i}"),
            )
            .expect("backup creation succeeds");
            created_ids.push(entry.id);
        }

        let listed = list_backups(&dir).expect("listing backups succeeds");
        assert_eq!(listed.len(), MAX_BACKUPS);
        assert!(
            !listed.iter().any(|e| e.id == created_ids[0]),
            "oldest backup should be pruned"
        );
        assert!(
            listed.iter().any(|e| e.id == created_ids[total - 1]),
            "newest backup must be retained"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_ps1_script_unique_writes_utf8_bom_and_unique_paths() {
        let p1 = super::write_ps1_script_unique("osm_test", "Write-Output '中文测试'")
            .expect("first script");
        let p2 = super::write_ps1_script_unique("osm_test", "Write-Output '中文测试'")
            .expect("second script");
        assert_ne!(p1, p2, "consecutive temp scripts must have unique names");
        let bytes = fs::read(&p1).expect("read script bytes");
        assert!(
            bytes.starts_with(&[0xef, 0xbb, 0xbf]),
            "PowerShell 5.1 script must start with UTF-8 BOM"
        );
        assert_eq!(
            std::str::from_utf8(&bytes[3..]).expect("valid utf8"),
            "Write-Output '中文测试'"
        );
        let _ = fs::remove_file(&p1);
        let _ = fs::remove_file(&p2);
    }
}
