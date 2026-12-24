//! Structured, shell-injection-free elevation helpers for saving `shell.nss`,
//! optional `imports/theme.nss`, and restarting Nilesoft Shell.
//!
//! Starts un-elevated by default; when writing to protected directories (e.g.,
//! `C:\Program Files\Nilesoft Shell\`), builds structured `Start-Process -Verb RunAs`
//! argument vectors with proper single-quote escaping.

use std::path::Path;
use std::process::Command;

/// Structured command specification ready to execute or inspect in tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    /// Executable program name (never invoked through `cmd /C` or `sh -c`).
    pub program: String,
    /// Discrete argument list passed directly to the OS process spawner.
    pub args: Vec<String>,
}

impl CommandSpec {
    /// Converts this specification into a [`std::process::Command`].
    #[must_use]
    pub fn to_command(&self) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd
    }
}

/// Builds a structured `powershell.exe` `Start-Process -Verb RunAs` command that copies
/// `staged_nss` to `target_nss`, optionally copies `staged_theme` to `target_theme`,
/// and restarts `shell.exe -restart`.
#[must_use]
pub fn build_elevated_apply_command(
    staged_nss: &Path,
    target_nss: &Path,
    shell_exe: &Path,
) -> CommandSpec {
    build_elevated_apply_command_with_theme(staged_nss, target_nss, None, None, shell_exe)
}

/// Builds an elevated copy command that also copies `imports/theme.nss` into the Shell directory.
#[must_use]
pub fn build_elevated_apply_command_with_theme(
    staged_nss: &Path,
    target_nss: &Path,
    staged_theme: Option<&Path>,
    target_theme: Option<&Path>,
    shell_exe: &Path,
) -> CommandSpec {
    let staged = escape_ps_single_quoted(&staged_nss.display().to_string());
    let target = escape_ps_single_quoted(&target_nss.display().to_string());
    let exe = escape_ps_single_quoted(&shell_exe.display().to_string());

    let mut steps = vec![format!(
        "Copy-Item -LiteralPath '{staged}' -Destination '{target}' -Force"
    )];

    if let (Some(src_theme), Some(dst_theme)) = (staged_theme, target_theme) {
        if let Some(parent) = dst_theme.parent() {
            let parent_escaped = escape_ps_single_quoted(&parent.display().to_string());
            steps.push(format!(
                "New-Item -ItemType Directory -Path '{parent_escaped}' -Force | Out-Null"
            ));
        }
        let src_escaped = escape_ps_single_quoted(&src_theme.display().to_string());
        let dst_escaped = escape_ps_single_quoted(&dst_theme.display().to_string());
        steps.push(format!(
            "Copy-Item -LiteralPath '{src_escaped}' -Destination '{dst_escaped}' -Force"
        ));
    }

    steps.push(format!("& '{exe}' -restart"));
    let inner_script = steps.join("; ");
    let inner_ps_arg = escape_ps_single_quoted(&inner_script);

    CommandSpec {
        program: "powershell.exe".to_string(),
        args: vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-WindowStyle".to_string(),
            "Hidden".to_string(),
            "-Command".to_string(),
            format!(
                "Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-Command','{inner_ps_arg}')"
            ),
        ],
    }
}

/// Builds a hidden elevated PowerShell command that ONLY copies `shell.nss` and
/// optional `imports/theme.nss` without restarting Windows Explorer (zero black screen).
#[must_use]
pub fn build_elevated_copy_only_command(
    staged_nss: &Path,
    target_nss: &Path,
    staged_theme: Option<&Path>,
    target_theme: Option<&Path>,
) -> CommandSpec {
    let staged = escape_ps_single_quoted(&staged_nss.display().to_string());
    let target = escape_ps_single_quoted(&target_nss.display().to_string());

    let mut steps = vec![format!(
        "Copy-Item -LiteralPath '{staged}' -Destination '{target}' -Force"
    )];

    if let (Some(src_theme), Some(dst_theme)) = (staged_theme, target_theme) {
        if let Some(parent) = dst_theme.parent() {
            let parent_escaped = escape_ps_single_quoted(&parent.display().to_string());
            steps.push(format!(
                "New-Item -ItemType Directory -Path '{parent_escaped}' -Force | Out-Null"
            ));
        }
        let src_escaped = escape_ps_single_quoted(&src_theme.display().to_string());
        let dst_escaped = escape_ps_single_quoted(&dst_theme.display().to_string());
        steps.push(format!(
            "Copy-Item -LiteralPath '{src_escaped}' -Destination '{dst_escaped}' -Force"
        ));
    }

    let inner_script = steps.join("; ");
    let inner_ps_arg = escape_ps_single_quoted(&inner_script);

    CommandSpec {
        program: "powershell.exe".to_string(),
        args: vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-WindowStyle".to_string(),
            "Hidden".to_string(),
            "-Command".to_string(),
            format!(
                "Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-Command','{inner_ps_arg}')"
            ),
        ],
    }
}

/// Builds a direct `shell.exe -restart` command specification.
#[must_use]
pub fn build_restart_shell_command(shell_exe: &Path) -> CommandSpec {
    CommandSpec {
        program: shell_exe.display().to_string(),
        args: vec!["-restart".to_string()],
    }
}

/// Returns whether the current process is elevated using a zero-`unsafe` check.
///
/// On Windows, probes `fltmc` (which succeeds only with administrator privileges).
/// On non-Windows platforms, returns `false`.
#[must_use]
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("fltmc")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn copy_nss_and_theme_direct(
    staged_nss: &Path,
    target_nss: &Path,
    staged_theme: Option<&Path>,
    target_theme: Option<&Path>,
) -> Result<(), std::io::Error> {
    std::fs::copy(staged_nss, target_nss)?;
    if let (Some(src_theme), Some(dst_theme)) = (staged_theme, target_theme) {
        if let Some(parent) = dst_theme.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(src_theme, dst_theme)?;
    }
    Ok(())
}

/// Applies `shell.nss` (and optional `imports/theme.nss`) cleanly without restarting
/// Explorer (zero black screen; users hot-reload via `Ctrl + Right-Click`).
///
/// Tries a direct user-permission copy first so writable locations like
/// `%LOCALAPPDATA%\OpenShellMenu\engine\` succeed with zero UAC or PowerShell popups.
/// Falls back to a hidden elevated copy only on `PermissionDenied`.
///
/// # Errors
/// Returns an error message if copying or spawning the fallback elevated helper fails.
pub fn apply_with_optional_elevation(
    staged_nss: &Path,
    target_nss: &Path,
    staged_theme: Option<&Path>,
    target_theme: Option<&Path>,
    shell_exe: &Path,
    always_run_as_admin: bool,
) -> Result<String, String> {
    #[cfg(windows)]
    {
        let _ = (shell_exe, always_run_as_admin);
        match copy_nss_and_theme_direct(staged_nss, target_nss, staged_theme, target_theme) {
            Ok(()) => return Ok("Saved shell.nss without restarting Explorer".to_string()),
            Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied && !is_elevated() => {}
            Err(err) => return Err(format!("failed to copy shell.nss: {err}")),
        }

        let spec =
            build_elevated_copy_only_command(staged_nss, target_nss, staged_theme, target_theme);
        let status = spec
            .to_command()
            .status()
            .map_err(|err| format!("failed to launch {}: {err}", spec.program))?;
        if status.success() {
            Ok("Saved shell.nss with elevation".to_string())
        } else {
            Err(format!("{} exited with status {status}", spec.program))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (shell_exe, always_run_as_admin);
        let spec =
            build_elevated_copy_only_command(staged_nss, target_nss, staged_theme, target_theme);
        Ok(format!(
            "Simulated copy-only command ({} with {} args)",
            spec.program,
            spec.args.len()
        ))
    }
}

/// Restarts Windows Explorer natively without invoking Nilesoft Shell or UAC.
///
/// Uses `taskkill /F /IM explorer.exe` (`CREATE_NO_WINDOW`) followed by `explorer.exe`.
///
/// # Errors
/// Returns an error message if spawning `explorer.exe` fails on Windows.
pub fn restart_explorer_native() -> Result<String, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "explorer.exe"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        std::thread::sleep(std::time::Duration::from_millis(350));
        Command::new("explorer.exe")
            .spawn()
            .map_err(|err| format!("failed to restart explorer.exe: {err}"))?;
        Ok("Restarted Windows Explorer".to_string())
    }
    #[cfg(not(windows))]
    {
        Ok("Simulated Explorer restart".to_string())
    }
}

/// Explicitly triggers `shell.exe -restart` (restarts Windows Explorer when user asks).
///
/// Note: Nilesoft Shell's `shell.exe -restart` returns exit code `1` on some Windows 11
/// builds even when Explorer restarts cleanly; treat both `0` and `1` as triggered.
///
/// # Errors
/// Returns an error message if launching `shell.exe -restart` fails.
pub fn restart_shell_now(shell_exe: &Path) -> Result<String, String> {
    let spec = build_restart_shell_command(shell_exe);
    #[cfg(windows)]
    {
        let status = spec
            .to_command()
            .status()
            .map_err(|err| format!("failed to launch {}: {err}", spec.program))?;
        if status.success() || status.code() == Some(1) {
            Ok("Restarted Windows Explorer".to_string())
        } else {
            Err(format!("{} exited with status {status}", spec.program))
        }
    }
    #[cfg(not(windows))]
    {
        run_command_spec(&spec, "Restarted Windows Explorer")
    }
}

/// Builds an elevated command that copies a bundled `engine\` directory into
/// `target_dir` (preserving any existing `shell.nss`) and registers/restarts `shell.exe`.
#[must_use]
pub fn build_elevated_deploy_engine_command(source_dir: &Path, target_dir: &Path) -> CommandSpec {
    let src = escape_ps_single_quoted(&source_dir.display().to_string());
    let dst = escape_ps_single_quoted(&target_dir.display().to_string());
    let exe = escape_ps_single_quoted(&target_dir.join("shell.exe").display().to_string());
    let inner_script = format!(
        "New-Item -ItemType Directory -Path '{dst}' -Force | Out-Null;          $hadNss = Test-Path -LiteralPath (Join-Path '{dst}' 'shell.nss');          Get-ChildItem -LiteralPath '{src}' -Force | Where-Object {{ $_.Name -ne 'shell.nss' }} | Copy-Item -Destination '{dst}' -Recurse -Force;          if (-not $hadNss -and (Test-Path -LiteralPath (Join-Path '{src}' 'shell.nss'))) {{              Copy-Item -LiteralPath (Join-Path '{src}' 'shell.nss') -Destination (Join-Path '{dst}' 'shell.nss') -Force          }};          & '{exe}' -register -restart"
    );
    let inner_ps_arg = escape_ps_single_quoted(&inner_script);
    CommandSpec {
        program: "powershell.exe".to_string(),
        args: vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-WindowStyle".to_string(),
            "Hidden".to_string(),
            "-Command".to_string(),
            format!(
                "Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-Command','{inner_ps_arg}')"
            ),
        ],
    }
}

/// Builds an elevated command that invokes `shell.exe` with discrete arguments
/// (for example `["-register", "-restart"]` or `["-unregister", "-restart"]`).
#[must_use]
pub fn build_elevated_shell_action_command(shell_exe: &Path, flags: &[&str]) -> CommandSpec {
    let exe = escape_ps_single_quoted(&shell_exe.display().to_string());
    let escaped_flags: Vec<String> = flags
        .iter()
        .map(|flag| format!("'{}'", escape_ps_single_quoted(flag)))
        .collect();
    let inner_script = if escaped_flags.is_empty() {
        format!("& '{exe}'")
    } else {
        format!("& '{exe}' {}", escaped_flags.join(" "))
    };
    let inner_ps_arg = escape_ps_single_quoted(&inner_script);
    CommandSpec {
        program: "powershell.exe".to_string(),
        args: vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-WindowStyle".to_string(),
            "Hidden".to_string(),
            "-Command".to_string(),
            format!(
                "Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-Command','{inner_ps_arg}')"
            ),
        ],
    }
}

/// Guard CLI flag appended when self-relaunching elevated to prevent infinite loops.
pub const ELEVATED_RELAUNCH_FLAG: &str = "--elevated-relaunch";

/// Builds a structured `Start-Process -Verb RunAs` command to relaunch `exe` elevated.
#[must_use]
pub fn build_relaunch_elevated_command(exe: &Path) -> CommandSpec {
    let escaped_exe = escape_ps_single_quoted(&exe.display().to_string());
    CommandSpec {
        program: "powershell.exe".to_string(),
        args: vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-WindowStyle".to_string(),
            "Hidden".to_string(),
            "-Command".to_string(),
            format!(
                "Start-Process -FilePath '{escaped_exe}' -Verb RunAs -ArgumentList @('{ELEVATED_RELAUNCH_FLAG}')"
            ),
        ],
    }
}

/// Relaunches the current process with UAC elevation when `always_run_as_admin` is enabled,
/// the process is not yet elevated, and [`ELEVATED_RELAUNCH_FLAG`] was not already passed.
///
/// Returns `true` if an elevated relaunch was spawned and the caller should exit immediately.
#[must_use]
pub fn relaunch_as_admin_if_configured(always_run_as_admin: bool) -> bool {
    if !always_run_as_admin || is_elevated() {
        return false;
    }
    if std::env::args().any(|arg| arg == ELEVATED_RELAUNCH_FLAG) {
        return false;
    }
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            let spec = build_relaunch_elevated_command(&exe);
            return spec.to_command().spawn().is_ok();
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Executes a [`CommandSpec`] on Windows and returns a dry-run summary elsewhere.
///
/// # Errors
/// Returns an error if spawning the process fails or it exits with a non-zero status on Windows.
pub fn run_command_spec(spec: &CommandSpec, success_label: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        let status = spec
            .to_command()
            .status()
            .map_err(|err| format!("failed to launch {}: {err}", spec.program))?;
        if status.success() {
            Ok(success_label.to_string())
        } else {
            Err(format!("{} exited with status {status}", spec.program))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = success_label;
        Ok(format!(
            "Simulated command ({} with {} args)",
            spec.program,
            spec.args.len()
        ))
    }
}

/// Builds a single elevated PowerShell command that deploys bundled `engine\`
/// files into `target_dir` (excluding `shell.nss`), writes the staged managed
/// `shell.nss` and optional `imports/theme.nss`, and executes
/// `shell.exe -register -restart` in a single UAC prompt.
#[must_use]
pub fn build_elevated_deploy_and_apply_command(
    source_dir: &Path,
    target_dir: &Path,
    staged_nss: &Path,
    staged_theme: Option<&Path>,
) -> CommandSpec {
    let src = escape_ps_single_quoted(&source_dir.display().to_string());
    let dst = escape_ps_single_quoted(&target_dir.display().to_string());
    let nss_src = escape_ps_single_quoted(&staged_nss.display().to_string());
    let nss_dst = escape_ps_single_quoted(&target_dir.join("shell.nss").display().to_string());
    let exe = escape_ps_single_quoted(&target_dir.join("shell.exe").display().to_string());

    let mut steps = vec![
        format!("New-Item -ItemType Directory -Path '{dst}' -Force | Out-Null"),
        format!(
            "Get-ChildItem -LiteralPath '{src}' -Force | Where-Object {{ $_.Name -ne 'shell.nss' }} | Copy-Item -Destination '{dst}' -Recurse -Force"
        ),
        format!("Copy-Item -LiteralPath '{nss_src}' -Destination '{nss_dst}' -Force"),
    ];

    if let Some(theme_src_path) = staged_theme {
        let theme_src = escape_ps_single_quoted(&theme_src_path.display().to_string());
        let imports_dir =
            escape_ps_single_quoted(&target_dir.join("imports").display().to_string());
        let theme_dst = escape_ps_single_quoted(
            &target_dir
                .join("imports")
                .join("theme.nss")
                .display()
                .to_string(),
        );
        steps.push(format!(
            "New-Item -ItemType Directory -Path '{imports_dir}' -Force | Out-Null"
        ));
        steps.push(format!(
            "Copy-Item -LiteralPath '{theme_src}' -Destination '{theme_dst}' -Force"
        ));
    }

    steps.push(format!("& '{exe}' -register -restart"));
    let inner_script = steps.join("; ");
    let inner_ps_arg = escape_ps_single_quoted(&inner_script);

    CommandSpec {
        program: "powershell.exe".to_string(),
        args: vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-WindowStyle".to_string(),
            "Hidden".to_string(),
            "-Command".to_string(),
            format!(
                "Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-Command','{inner_ps_arg}')"
            ),
        ],
    }
}

/// Executes a combined single-UAC deploy + managed-block write + register/restart
/// on Windows, or returns a dry-run notice elsewhere.
///
/// # Errors
/// Returns an error if copying or spawning the elevated command fails on Windows.
pub fn apply_deploy_and_nss_with_elevation(
    source_dir: &Path,
    target_dir: &Path,
    staged_nss: &Path,
    staged_theme: Option<&Path>,
) -> Result<String, String> {
    let spec =
        build_elevated_deploy_and_apply_command(source_dir, target_dir, staged_nss, staged_theme);
    run_command_spec(
        &spec,
        "Deployed engine, applied config, and registered Nilesoft Shell",
    )
}

fn escape_ps_single_quoted(raw: &str) -> String {
    raw.replace('\'', "''")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        build_elevated_apply_command, build_elevated_apply_command_with_theme,
        build_restart_shell_command,
    };

    #[test]
    fn elevated_command_uses_discrete_args_and_escapes_single_quotes() {
        let staged = Path::new("C:\\Users\\O'Brien\\AppData\\Local\\OpenShellMenu\\shell.nss");
        let target = Path::new("C:\\Program Files\\Nilesoft Shell\\shell.nss");
        let exe = Path::new("C:\\Program Files\\Nilesoft Shell\\shell.exe");

        let spec = build_elevated_apply_command(staged, target, exe);
        assert_eq!(spec.program, "powershell.exe");
        let joined = spec.args.join(" ");
        assert!(
            joined.contains("-Verb RunAs"),
            "missing -Verb RunAs: {joined}"
        );
        assert!(
            joined.contains("-NoProfile"),
            "missing -NoProfile: {joined}"
        );
        assert!(joined.contains("-Command"), "missing -Command: {joined}");
        assert!(
            joined.contains("O''''Brien"),
            "nested single quotes must be escaped for outer & inner PS strings: {joined}"
        );
        assert!(joined.contains("-restart"), "missing -restart: {joined}");
    }

    #[test]
    fn elevated_command_with_theme_creates_imports_dir_and_copies_theme() {
        let staged = Path::new("C:\\Users\\Demo\\staging\\shell.nss");
        let target = Path::new("C:\\Program Files\\Nilesoft Shell\\shell.nss");
        let staged_theme = Path::new("C:\\Users\\Demo\\staging\\imports\\theme.nss");
        let target_theme = Path::new("C:\\Program Files\\Nilesoft Shell\\imports\\theme.nss");
        let exe = Path::new("C:\\Program Files\\Nilesoft Shell\\shell.exe");

        let spec = build_elevated_apply_command_with_theme(
            staged,
            target,
            Some(staged_theme),
            Some(target_theme),
            exe,
        );
        let joined = spec.args.join(" ");
        assert!(joined.contains("New-Item -ItemType Directory"), "{joined}");
        assert!(joined.contains("theme.nss"), "{joined}");
    }

    #[test]
    fn restart_command_passes_restart_flag_directly() {
        let exe = Path::new("C:\\Program Files\\Nilesoft Shell\\shell.exe");
        let spec = build_restart_shell_command(exe);
        assert_eq!(spec.args, vec!["-restart"]);
    }

    #[test]
    fn deploy_and_apply_uses_single_uac_prompt_and_registers_shell() {
        let source = Path::new("C:\\OpenShellMenu\\engine");
        let target = Path::new("C:\\Users\\Demo\\AppData\\Local\\OpenShellMenu\\engine");
        let staged_nss = Path::new("C:\\Users\\Demo\\staging\\shell.nss");
        let staged_theme = Path::new("C:\\Users\\Demo\\staging\\imports\\theme.nss");

        let spec = super::build_elevated_deploy_and_apply_command(
            source,
            target,
            staged_nss,
            Some(staged_theme),
        );
        let joined = spec.args.join(" ");
        assert_eq!(joined.matches("-Verb RunAs").count(), 1, "{joined}");
        assert!(
            joined.contains("Get-ChildItem -LiteralPath") && joined.contains("shell.nss"),
            "{joined}"
        );
        assert!(joined.contains("theme.nss"), "{joined}");
        assert!(joined.contains("-register -restart"), "{joined}");
    }

    #[test]
    fn shell_action_command_quotes_and_escapes_individual_flags() {
        let exe = Path::new("C:\\Program Files\\Nilesoft Shell\\shell.exe");
        let spec = super::build_elevated_shell_action_command(exe, &["-register", "a'b"]);
        let joined = spec.args.join(" ");
        assert!(joined.contains("''-register''"), "{joined}");
        assert!(joined.contains("''a''''b''"), "{joined}");
    }

    #[test]
    fn relaunch_elevated_command_includes_loop_guard_flag() {
        let exe = Path::new("C:\\Users\\O'Brien\\OpenShellMenu.exe");
        let spec = super::build_relaunch_elevated_command(exe);
        let joined = spec.args.join(" ");
        assert!(joined.contains("-Verb RunAs"), "{joined}");
        assert!(joined.contains("O''Brien"), "{joined}");
        assert!(joined.contains(super::ELEVATED_RELAUNCH_FLAG), "{joined}");
    }

    #[test]
    fn copy_only_command_is_hidden_and_skips_explorer_restart() {
        let staged = Path::new("C:\\Users\\Demo\\staging\\shell.nss");
        let target = Path::new("C:\\Program Files\\Nilesoft Shell\\shell.nss");
        let spec = super::build_elevated_copy_only_command(staged, target, None, None);
        let joined = spec.args.join(" ");
        assert!(joined.contains("-WindowStyle Hidden"), "{joined}");
        assert!(joined.contains("'-WindowStyle','Hidden'"), "{joined}");
        assert!(!joined.contains("-restart"), "{joined}");
    }
}
