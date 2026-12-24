//! JSON configuration import/export with strict schema version validation.

use std::fs;
use std::path::Path;

use thiserror::Error;

use crate::backup::{write_file_atomic, BackupError};
use crate::model::{AppConfig, SCHEMA_VERSION};

/// Errors returned during JSON configuration import or export.
#[derive(Debug, Error)]
pub enum ConfigIoError {
    /// Filesystem I/O failure.
    #[error("config I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Invalid or malformed JSON payload.
    #[error("invalid JSON configuration: {0}")]
    Json(#[from] serde_json::Error),
    /// Unsupported configuration schema version.
    #[error("unsupported schema_version {found} (expected {expected})")]
    UnsupportedSchema {
        /// Version read from the JSON file.
        found: u32,
        /// Version supported by this build.
        expected: u32,
    },
}

impl From<BackupError> for ConfigIoError {
    fn from(err: BackupError) -> Self {
        match err {
            BackupError::Io(io) => Self::Io(io),
            BackupError::Json(json) => Self::Json(json),
            BackupError::NotFound(msg) => {
                Self::Io(std::io::Error::new(std::io::ErrorKind::NotFound, msg))
            }
        }
    }
}

/// Serializes `config` as pretty-printed JSON.
///
/// # Errors
/// Returns [`ConfigIoError::Json`] if serialization fails.
pub fn export_config_json(config: &AppConfig) -> Result<String, ConfigIoError> {
    Ok(serde_json::to_string_pretty(config)?)
}

/// Parses and validates a JSON configuration string against [`SCHEMA_VERSION`].
///
/// # Errors
/// Returns [`ConfigIoError::Json`] if malformed or [`ConfigIoError::UnsupportedSchema`] if incompatible.
pub fn import_config_json(raw: &str) -> Result<AppConfig, ConfigIoError> {
    let config: AppConfig = serde_json::from_str(raw)?;
    if config.schema_version != SCHEMA_VERSION {
        return Err(ConfigIoError::UnsupportedSchema {
            found: config.schema_version,
            expected: SCHEMA_VERSION,
        });
    }
    Ok(config)
}

/// Returns the default persisted config JSON path (`%LOCALAPPDATA%\OpenShellMenu\config.json` on Windows).
#[must_use]
pub fn default_config_path() -> std::path::PathBuf {
    crate::backup::default_app_data_dir().join("config.json")
}

/// Writes `config` atomically to a JSON file on disk.
///
/// # Errors
/// Returns [`ConfigIoError`] if serialization or atomic writing fails.
pub fn save_config_file(path: &Path, config: &AppConfig) -> Result<(), ConfigIoError> {
    let json = export_config_json(config)?;
    write_file_atomic(path, &json)?;
    Ok(())
}

/// Reads and validates a JSON configuration file from disk.
///
/// # Errors
/// Returns [`ConfigIoError`] if reading, parsing, or schema validation fails.
pub fn load_config_file(path: &Path) -> Result<AppConfig, ConfigIoError> {
    let raw = fs::read_to_string(path)?;
    import_config_json(&raw)
}

/// Opens a native save-file dialog on Windows to pick a JSON export path.
///
/// Returns `Ok(None)` when the user cancels the dialog. On non-Windows hosts, returns
/// `Ok(Some(default_path))`.
///
/// # Errors
/// Returns an error message if spawning the dialog helper fails.
pub fn pick_export_json_path(default_path: &Path) -> Result<Option<std::path::PathBuf>, String> {
    #[cfg(windows)]
    {
        run_windows_json_dialog(true, default_path)
    }
    #[cfg(not(windows))]
    {
        Ok(Some(default_path.to_path_buf()))
    }
}

/// Opens a native open-file dialog on Windows to pick a JSON import path.
///
/// Returns `Ok(None)` when the user cancels the dialog. On non-Windows hosts, returns
/// `Ok(Some(default_path))`.
///
/// # Errors
/// Returns an error message if spawning the dialog helper fails.
pub fn pick_import_json_path(default_path: &Path) -> Result<Option<std::path::PathBuf>, String> {
    #[cfg(windows)]
    {
        run_windows_json_dialog(false, default_path)
    }
    #[cfg(not(windows))]
    {
        Ok(Some(default_path.to_path_buf()))
    }
}

/// Opens a native open-file dialog on Windows to pick a program executable for a shortcut.
///
/// Returns `Ok(None)` when the user cancels the dialog or on non-Windows hosts.
///
/// # Errors
/// Returns an error message if spawning the dialog helper fails.
pub fn pick_executable_path() -> Result<Option<std::path::PathBuf>, String> {
    #[cfg(windows)]
    {
        let script = "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             $d.Filter = 'Programs (*.exe;*.cmd;*.bat;*.lnk)|*.exe;*.cmd;*.bat;*.lnk|All files (*.*)|*.*'; \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::Write($d.FileName) }";
        let mut cmd = std::process::Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ]);
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let output = cmd
            .output()
            .map_err(|err| format!("failed to open file dialog: {err}"))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        let chosen = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if chosen.is_empty() {
            Ok(None)
        } else {
            Ok(Some(std::path::PathBuf::from(chosen)))
        }
    }
    #[cfg(not(windows))]
    {
        Ok(None)
    }
}

#[cfg(windows)]
fn run_windows_json_dialog(
    is_save: bool,
    default_path: &Path,
) -> Result<Option<std::path::PathBuf>, String> {
    let initial_dir = default_path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
        .replace('\'', "''");
    let file_name = default_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "openshellmenu-config.json".to_string())
        .replace('\'', "''");
    let dlg_class = if is_save {
        "System.Windows.Forms.SaveFileDialog"
    } else {
        "System.Windows.Forms.OpenFileDialog"
    };
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object {dlg_class}; \
         $d.Filter = 'JSON (*.json)|*.json|All files (*.*)|*.*'; \
         $d.FileName = '{file_name}'; \
         if ('{initial_dir}' -ne '' -and (Test-Path '{initial_dir}')) {{ $d.InitialDirectory = '{initial_dir}' }}; \
         if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ [Console]::Write($d.FileName) }}"
    );
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-STA",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]);
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd
        .output()
        .map_err(|err| format!("failed to open file dialog: {err}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let chosen = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if chosen.is_empty() {
        Ok(None)
    } else {
        Ok(Some(std::path::PathBuf::from(chosen)))
    }
}

#[cfg(test)]
mod tests {
    use super::{export_config_json, import_config_json, ConfigIoError};
    use crate::model::{AppConfig, Language, SurfaceEffect, ThemeMode};

    #[test]
    fn export_and_import_roundtrip_preserves_settings() {
        let config = AppConfig {
            language: Language::EnUs,
            theme: ThemeMode::LightMinimal,
            surface_effect: SurfaceEffect::LiquidGlass,
            always_run_as_admin: true,
            ..AppConfig::default()
        };

        let json = export_config_json(&config).expect("export succeeds");
        let parsed = import_config_json(&json).expect("import succeeds");
        assert_eq!(parsed, config);
    }

    #[test]
    fn import_rejects_unsupported_schema_version() {
        let config = AppConfig {
            schema_version: 99,
            ..AppConfig::default()
        };
        let json = export_config_json(&config).expect("export succeeds");
        let err = import_config_json(&json).expect_err("schema mismatch must fail");
        assert!(
            matches!(
                err,
                ConfigIoError::UnsupportedSchema {
                    found: 99,
                    expected: 1
                }
            ),
            "expected UnsupportedSchema(99), got {err:?}"
        );
    }

    #[test]
    fn import_rejects_malformed_json() {
        let err = import_config_json("{ not valid json").expect_err("malformed json must fail");
        assert!(
            matches!(err, ConfigIoError::Json(_)),
            "expected Json error, got {err:?}"
        );
    }
}
