//! Lightweight GitHub Releases version checker, SHA-256 verifier, and in-app self-updater.
//!
//! Queries `https://api.github.com/repos/pandaJS404/OpenShellMenu/releases/latest`
//! (with automatic rate-limit-free fallback to `releases/latest` web JSON) using Windows's
//! native TLS & system proxy stack (zero extra HTTP crates) and supports direct in-app
//! download, SHA-256 verification, and automatic handoff for both Inno Setup installs and
//! portable zip deployments.

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::Deserialize;

/// Current application SemVer embedded at compile time from `Cargo.toml`.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Public GitHub repository Releases URL.
pub const RELEASES_PAGE_URL: &str = "https://github.com/pandaJS404/OpenShellMenu/releases";

/// GitHub REST API endpoint for the latest published release.
pub const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/pandaJS404/OpenShellMenu/releases/latest";

/// Rate-limit-free GitHub web JSON endpoint used as an automatic fallback when
/// `api.github.com` returns 403 rate-limit (common on shared proxy IPs).
pub const LATEST_RELEASE_WEB_URL: &str =
    "https://github.com/pandaJS404/OpenShellMenu/releases/latest";

/// Delay (in seconds) after each application launch before running the automatic background
/// update check so startup stays instantaneous with zero network contention.
pub const AUTO_UPDATE_CHECK_DELAY_SECS: u64 = 60;

const ALLOWED_URL_PREFIX: &str = "https://github.com/pandaJS404/OpenShellMenu/";

/// Deployment layout of the currently running executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMode {
    /// Installed via Inno Setup (`Setup-x64.exe`); upgraded using `/SILENT /CLOSEAPPLICATIONS`.
    InnoSetup,
    /// Portable folder (`OpenShellMenu.exe` + `osm-probe.exe`); upgraded in place from `.zip`.
    Portable,
}

/// Active phase of an in-app self-update operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateStage {
    /// Downloading the release archive or installer with live progress.
    Downloading,
    /// Verifying SHA-256 integrity against `SHA256SUMS.txt`.
    Verifying,
    /// Launching the handoff updater and preparing to restart.
    Installing,
}

/// Lock-free progress snapshot shared between the background updater thread and the GPUI thread.
#[derive(Debug, Default)]
pub struct UpdateProgress {
    /// Download percentage `0..=100`, or `255` when content length is unknown.
    percent: AtomicU8,
    /// Encoded [`UpdateStage`]: `0` = Downloading, `1` = Verifying, `2` = Installing.
    stage: AtomicU8,
}

impl UpdateProgress {
    /// Creates a new progress tracker initialized at `0%` in [`UpdateStage::Downloading`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            percent: AtomicU8::new(0),
            stage: AtomicU8::new(0),
        }
    }

    /// Updates download percentage (`None` marks indeterminate progress).
    pub fn set_percent(&self, pct: Option<u8>) {
        let encoded = pct.map_or(255, |p| p.min(100));
        self.percent.store(encoded, Ordering::Relaxed);
    }

    /// Reads the latest download percentage (`None` when indeterminate).
    #[must_use]
    pub fn percent(&self) -> Option<u8> {
        let v = self.percent.load(Ordering::Relaxed);
        (v <= 100).then_some(v)
    }

    /// Transitions the active update stage.
    pub fn set_stage(&self, stage: UpdateStage) {
        let code = match stage {
            UpdateStage::Downloading => 0,
            UpdateStage::Verifying => 1,
            UpdateStage::Installing => 2,
        };
        self.stage.store(code, Ordering::Relaxed);
    }

    /// Reads the active update stage.
    #[must_use]
    pub fn stage(&self) -> UpdateStage {
        match self.stage.load(Ordering::Relaxed) {
            1 => UpdateStage::Verifying,
            2 => UpdateStage::Installing,
            _ => UpdateStage::Downloading,
        }
    }
}

/// Result of checking GitHub Releases against [`CURRENT_VERSION`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    /// Current locally running version (without leading `v`).
    pub current_version: String,
    /// Latest release version reported by GitHub (without leading `v`).
    pub latest_version: String,
    /// Original GitHub tag name (e.g. `v0.1.5`).
    pub tag_name: String,
    /// Web URL of the GitHub Release page.
    pub html_url: String,
    /// Direct download URL of the Windows x64 Inno Setup installer asset, if attached.
    pub installer_url: Option<String>,
    /// Direct download URL of the Windows x64 portable zip asset, if attached.
    pub portable_url: Option<String>,
    /// Direct download URL of the release `SHA256SUMS.txt` file, if attached.
    pub checksums_url: Option<String>,
    /// Cleaned release notes summary suitable for compact in-app display.
    pub release_notes: String,
    /// `true` when `latest_version` is strictly newer than `current_version`.
    pub has_update: bool,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubLatestRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GithubReleaseAsset>,
}

/// Parses a SemVer string such as `"v0.1.3"`, `"0.1.3"`, or `"v1.2.3-rc.1"` into `(major, minor, patch)`.
#[must_use]
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` when `latest` is strictly greater than `current` under SemVer comparison.
#[must_use]
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

/// Validates that `url` strictly targets the official OpenShellMenu GitHub repository over HTTPS.
#[must_use]
pub fn is_allowed_release_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with(ALLOWED_URL_PREFIX)
        && !trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Detects whether an executable residing in `exe_dir` is an Inno Setup installation or a
/// portable deployment.
#[must_use]
pub fn detect_install_mode_from_dir(exe_dir: &Path) -> InstallMode {
    if exe_dir.join("unins000.exe").is_file() {
        return InstallMode::InnoSetup;
    }
    let lower = exe_dir.to_string_lossy().to_ascii_lowercase();
    if lower.contains("\\program files\\")
        || lower.contains("\\program files (x86)\\")
        || lower.contains("\\appdata\\local\\programs\\openshellmenu")
    {
        InstallMode::InnoSetup
    } else {
        InstallMode::Portable
    }
}

/// Detects the deployment mode of the currently running executable.
#[must_use]
pub fn detect_install_mode() -> InstallMode {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(detect_install_mode_from_dir))
        .unwrap_or(InstallMode::Portable)
}

/// Extracts the expected lowercase 64-hex SHA-256 digest for `asset_name` from a
/// `SHA256SUMS.txt` payload (`<hex>  <filename>` or `<hex> *<filename>`).
#[must_use]
pub fn parse_sha256sums_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim();
    if target.is_empty() {
        return None;
    }
    let clean = sums_text.trim_start_matches('\u{feff}');
    for line in clean.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name_raw) = parts.next() else {
            continue;
        };
        let name = name_raw.trim_start_matches('*');
        let valid_hash = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        if valid_hash && name.eq_ignore_ascii_case(target) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Extracts the `## [version]` section from `CHANGELOG.md` (stopping at the next `## [` heading).
#[must_use]
pub fn extract_changelog_section(changelog_md: &str, version: &str) -> String {
    let clean_ver = version.trim().trim_start_matches(['v', 'V']);
    if clean_ver.is_empty() {
        return String::new();
    }
    let header_prefix = format!("## [{clean_ver}]");
    let mut in_section = false;
    let mut lines = Vec::new();
    for raw_line in changelog_md.trim_start_matches('\u{feff}').lines() {
        let trimmed = raw_line.trim();
        if !in_section {
            if trimmed.starts_with(&header_prefix) {
                in_section = true;
            }
            continue;
        }
        if trimmed.starts_with("## [") {
            break;
        }
        lines.push(raw_line);
    }
    lines.join("\n").trim().to_string()
}

/// Extracts a concise plain-text preview from a Markdown GitHub Release body (stopping before
/// the download footer or `Full Changelog` separator).
#[must_use]
pub fn summarize_release_notes(body: &str, max_lines: usize) -> String {
    let mut out = Vec::new();
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line == "---"
            || line.starts_with("### 下载说明")
            || line.starts_with("**Full Changelog**")
        {
            break;
        }
        if line.is_empty() {
            continue;
        }
        let cleaned = if line.starts_with("### ") || line.starts_with("## ") {
            format!(
                "### {}",
                line.trim_start_matches('#')
                    .trim()
                    .replace("**", "")
                    .replace('`', "")
            )
        } else {
            line.trim_start_matches('#')
                .trim()
                .replace("**", "")
                .replace('`', "")
        };
        if !cleaned.is_empty() {
            out.push(cleaned);
            if out.len() >= max_lines {
                break;
            }
        }
    }
    out.join("\n")
}

/// Parses a GitHub `/releases/latest` JSON response against `current_version`.
///
/// # Errors
/// Returns a descriptive error string if the JSON is malformed or missing a valid SemVer tag.
pub fn parse_github_release_json(json: &str, current_version: &str) -> Result<UpdateInfo, String> {
    let clean_json = json.trim_start_matches('\u{feff}').trim();
    let parsed: GithubLatestRelease =
        serde_json::from_str(clean_json).map_err(|err| format!("invalid release JSON: {err}"))?;

    let tag_trimmed = parsed.tag_name.trim();
    let latest_clean = tag_trimmed.trim_start_matches(['v', 'V']).to_string();
    if parse_semver(&latest_clean).is_none() {
        return Err(format!("invalid release tag: {}", parsed.tag_name));
    }

    let html_url = if is_allowed_release_url(&parsed.html_url) {
        parsed.html_url
    } else {
        let candidate = format!("{ALLOWED_URL_PREFIX}releases/tag/{tag_trimmed}");
        if is_allowed_release_url(&candidate) {
            candidate
        } else {
            RELEASES_PAGE_URL.to_string()
        }
    };

    let installer_url = parsed
        .assets
        .iter()
        .find(|asset| {
            let low = asset.name.to_ascii_lowercase();
            low.ends_with(".exe") && low.contains("setup")
        })
        .map(|asset| asset.browser_download_url.clone())
        .filter(|url| is_allowed_release_url(url))
        .or_else(|| {
            let candidate = format!(
                "{ALLOWED_URL_PREFIX}releases/download/{tag_trimmed}/OpenShellMenu-v{latest_clean}-Setup-x64.exe"
            );
            is_allowed_release_url(&candidate).then_some(candidate)
        });

    let portable_url = parsed
        .assets
        .iter()
        .find(|asset| {
            let low = asset.name.to_ascii_lowercase();
            low.ends_with(".zip") && low.contains("portable")
        })
        .map(|asset| asset.browser_download_url.clone())
        .filter(|url| is_allowed_release_url(url))
        .or_else(|| {
            let candidate = format!(
                "{ALLOWED_URL_PREFIX}releases/download/{tag_trimmed}/OpenShellMenu-v{latest_clean}-win-x64-portable.zip"
            );
            is_allowed_release_url(&candidate).then_some(candidate)
        });

    let checksums_url = parsed
        .assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|asset| asset.browser_download_url.clone())
        .filter(|url| is_allowed_release_url(url))
        .or_else(|| {
            let candidate =
                format!("{ALLOWED_URL_PREFIX}releases/download/{tag_trimmed}/SHA256SUMS.txt");
            is_allowed_release_url(&candidate).then_some(candidate)
        });

    let current_clean = current_version
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let has_update = is_newer_version(&current_clean, &latest_clean);
    let release_notes = summarize_release_notes(&parsed.body, 32);

    Ok(UpdateInfo {
        current_version: current_clean,
        latest_version: latest_clean,
        tag_name: parsed.tag_name,
        html_url,
        installer_url,
        portable_url,
        checksums_url,
        release_notes,
        has_update,
    })
}

fn escape_ps_single_quoted(raw: &str) -> String {
    raw.replace('\'', "''")
}

/// Builds the detached PowerShell script that applies an Inno Setup upgrade after the current
/// process exits and relaunches the upgraded executable.
#[must_use]
pub fn build_installer_update_script(pid: u32, setup_exe: &Path, current_exe: &Path) -> String {
    let setup = escape_ps_single_quoted(&setup_exe.to_string_lossy());
    let app_exe = escape_ps_single_quoted(&current_exe.to_string_lossy());
    format!(
        "$ErrorActionPreference = 'Stop'\r\n\
         for ($i = 0; $i -lt 40; $i++) {{\r\n\
           if (-not (Get-Process -Id {pid} -ErrorAction SilentlyContinue)) {{ break }}\r\n\
           Start-Sleep -Milliseconds 250\r\n\
         }}\r\n\
         $p = Start-Process -FilePath '{setup}' -ArgumentList '/SILENT','/CLOSEAPPLICATIONS','/NORESTART','/SP-' -Wait -PassThru\r\n\
         if ($p -and $p.ExitCode -eq 0 -and (Test-Path -LiteralPath '{app_exe}')) {{\r\n\
           Start-Sleep -Milliseconds 300\r\n\
           Start-Process -FilePath '{app_exe}'\r\n\
         }}\r\n\
         Remove-Item -LiteralPath '{setup}' -Force -ErrorAction SilentlyContinue\r\n\
         Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n"
    )
}

/// Builds the detached PowerShell script that replaces a portable OpenShellMenu folder from an
/// extracted staging directory after `pid` exits and relaunches `OpenShellMenu.exe`.
#[must_use]
pub fn build_portable_update_script(
    pid: u32,
    source_dir: &Path,
    target_dir: &Path,
    zip_path: &Path,
    stage_root: &Path,
) -> String {
    let src = escape_ps_single_quoted(&source_dir.to_string_lossy());
    let dst = escape_ps_single_quoted(&target_dir.to_string_lossy());
    let zip = escape_ps_single_quoted(&zip_path.to_string_lossy());
    let stage = escape_ps_single_quoted(&stage_root.to_string_lossy());
    let relaunch = escape_ps_single_quoted(&target_dir.join("OpenShellMenu.exe").to_string_lossy());
    format!(
        "$ErrorActionPreference = 'Stop'\r\n\
         for ($i = 0; $i -lt 80; $i++) {{\r\n\
           if (-not (Get-Process -Id {pid} -ErrorAction SilentlyContinue)) {{ break }}\r\n\
           Start-Sleep -Milliseconds 250\r\n\
         }}\r\n\
         Start-Sleep -Milliseconds 300\r\n\
         $files = Get-ChildItem -LiteralPath '{src}' -Force\r\n\
         foreach ($item in $files) {{\r\n\
           Copy-Item -LiteralPath $item.FullName -Destination '{dst}' -Recurse -Force\r\n\
         }}\r\n\
         if (Test-Path -LiteralPath '{relaunch}') {{\r\n\
           Start-Process -FilePath '{relaunch}'\r\n\
         }}\r\n\
         Remove-Item -LiteralPath '{stage}' -Recurse -Force -ErrorAction SilentlyContinue\r\n\
         Remove-Item -LiteralPath '{zip}' -Force -ErrorAction SilentlyContinue\r\n\
         Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n"
    )
}

/// Fetches the latest published GitHub Release and compares it with [`CURRENT_VERSION`].
///
/// # Errors
/// Returns an error string when the network request fails, times out, or returns invalid JSON.
pub fn check_for_updates() -> Result<UpdateInfo, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let script = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             $ua = 'OpenShellMenu/{CURRENT_VERSION}'; \
             try {{ \
               $r = Invoke-WebRequest -UseBasicParsing -TimeoutSec 7 -Headers @{{ 'User-Agent' = $ua; 'Accept' = 'application/vnd.github+json' }} -Uri '{LATEST_RELEASE_API_URL}'; \
               [Console]::Out.Write($r.Content); exit 0 \
             }} catch {{ \
               $r2 = Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 -Headers @{{ 'User-Agent' = $ua; 'Accept' = 'application/json' }} -Uri '{LATEST_RELEASE_WEB_URL}'; \
               [Console]::Out.Write($r2.Content); exit 0 \
             }}"
        );

        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &script,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("failed to launch update check: {err}"))?;

        let out_handle = child.stdout.take().map(|mut s| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = std::io::Read::read_to_end(&mut s, &mut buf);
                buf
            })
        });
        let err_handle = child.stderr.take().map(|mut s| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = std::io::Read::read_to_end(&mut s, &mut buf);
                buf
            })
        });

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) if std::time::Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("update check timed out".to_string());
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("update check failed: {err}"));
                }
            }
        };

        let stdout_bytes = out_handle.and_then(|h| h.join().ok()).unwrap_or_default();
        let stderr_bytes = err_handle.and_then(|h| h.join().ok()).unwrap_or_default();

        if !status.success() {
            let stderr = String::from_utf8_lossy(&stderr_bytes).trim().to_string();
            let brief = stderr
                .lines()
                .next()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("request failed");
            return Err(brief.to_string());
        }

        let body = String::from_utf8_lossy(&stdout_bytes);
        let mut info = parse_github_release_json(&body, CURRENT_VERSION)?;

        // When `api.github.com` is rate-limited and falls back to the web JSON endpoint, `body`
        // is empty. Fetch `CHANGELOG.md` directly from the release tag on `raw.githubusercontent.com`
        // (rate-limit-free) so the update modal always displays full release notes.
        if info.release_notes.trim().is_empty() && !info.tag_name.trim().is_empty() {
            let safe_tag: String = info
                .tag_name
                .trim()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                .collect();
            if !safe_tag.is_empty() {
                let raw_changelog_url = format!(
                    "https://raw.githubusercontent.com/pandaJS404/OpenShellMenu/{safe_tag}/CHANGELOG.md"
                );
                let cl_script = format!(
                    "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
                     [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
                     $r = Invoke-WebRequest -UseBasicParsing -TimeoutSec 6 -Headers @{{ 'User-Agent' = 'OpenShellMenu/{CURRENT_VERSION}' }} -Uri '{raw_changelog_url}'; \
                     [Console]::Out.Write($r.Content)"
                );
                if let Ok(out) = Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-WindowStyle",
                        "Hidden",
                        "-Command",
                        &cl_script,
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                {
                    if out.status.success() {
                        let cl_md = String::from_utf8_lossy(&out.stdout);
                        let section = extract_changelog_section(&cl_md, &info.latest_version);
                        if !section.is_empty() {
                            info.release_notes = summarize_release_notes(&section, 32);
                        }
                    }
                }
            }
        }

        Ok(info)
    }
    #[cfg(not(windows))]
    {
        Err("update check is only supported on Windows".to_string())
    }
}

/// Downloads the appropriate release artifact for the current installation mode, verifies its
/// SHA-256 digest against `SHA256SUMS.txt` when available, and spawns a detached handoff script
/// so the caller can exit cleanly and let the updated version relaunch automatically.
///
/// # Errors
/// Returns an error string when URL validation, download, checksum verification, archive
/// extraction, or handoff launch fails.
pub fn download_and_launch_update(
    info: &UpdateInfo,
    progress: &UpdateProgress,
) -> Result<InstallMode, String> {
    #[cfg(windows)]
    {
        use std::io::BufRead;
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let current_exe = std::env::current_exe()
            .map_err(|err| format!("failed to resolve current executable path: {err}"))?;
        let exe_dir = current_exe
            .parent()
            .ok_or_else(|| "failed to resolve executable directory".to_string())?
            .to_path_buf();

        let preferred_mode = detect_install_mode_from_dir(&exe_dir);
        let (mode, download_url) = match preferred_mode {
            InstallMode::InnoSetup => {
                if let Some(url) = info.installer_url.as_deref() {
                    (InstallMode::InnoSetup, url.to_string())
                } else if let Some(url) = info.portable_url.as_deref() {
                    (InstallMode::Portable, url.to_string())
                } else {
                    return Err("no downloadable release asset found".to_string());
                }
            }
            InstallMode::Portable => {
                if let Some(url) = info.portable_url.as_deref() {
                    (InstallMode::Portable, url.to_string())
                } else if let Some(url) = info.installer_url.as_deref() {
                    (InstallMode::InnoSetup, url.to_string())
                } else {
                    return Err("no downloadable release asset found".to_string());
                }
            }
        };

        if !is_allowed_release_url(&download_url) {
            return Err("blocked disallowed update download URL".to_string());
        }

        let asset_name = download_url
            .rsplit('/')
            .next()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "invalid update asset filename".to_string())?
            .to_string();

        let updates_dir = crate::backup::default_app_data_dir().join("updates");
        std::fs::create_dir_all(&updates_dir)
            .map_err(|err| format!("failed to prepare updates directory: {err}"))?;
        let part_path = updates_dir.join(format!("{asset_name}.part"));
        let final_path = updates_dir.join(&asset_name);

        // 1. Stream-download the asset while reporting real-time percentage progress.
        progress.set_stage(UpdateStage::Downloading);
        progress.set_percent(Some(0));

        let ps_url = escape_ps_single_quoted(&download_url);
        let ps_part = escape_ps_single_quoted(&part_path.to_string_lossy());
        let ps_sums_url = info
            .checksums_url
            .as_deref()
            .filter(|u| is_allowed_release_url(u))
            .map(escape_ps_single_quoted)
            .unwrap_or_default();

        let download_script = format!(
            "$ErrorActionPreference = 'Stop'\r\n\
             [Console]::OutputEncoding = [System.Text.Encoding]::UTF8\r\n\
             [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12\r\n\
             $req = [System.Net.HttpWebRequest]::Create('{ps_url}')\r\n\
             $req.UserAgent = 'OpenShellMenu/{CURRENT_VERSION}'\r\n\
             $req.AllowAutoRedirect = $true\r\n\
             $req.Timeout = 30000\r\n\
             $req.ReadWriteTimeout = 60000\r\n\
             $resp = $req.GetResponse()\r\n\
             try {{\r\n\
               $total = [int64]$resp.ContentLength\r\n\
               $inStream = $resp.GetResponseStream()\r\n\
               $outStream = [System.IO.File]::Open('{ps_part}', [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write, [System.IO.FileShare]::None)\r\n\
               try {{\r\n\
                 $buf = New-Object byte[] 65536\r\n\
                 $readTotal = [int64]0\r\n\
                 $lastPct = -1\r\n\
                 while (($n = $inStream.Read($buf, 0, $buf.Length)) -gt 0) {{\r\n\
                   $outStream.Write($buf, 0, $n)\r\n\
                   $readTotal += $n\r\n\
                   if ($total -gt 0) {{\r\n\
                     $pct = [int][Math]::Min(100, [Math]::Floor(($readTotal * 100.0) / $total))\r\n\
                     if ($pct -ne $lastPct) {{\r\n\
                       $lastPct = $pct\r\n\
                       [Console]::Out.WriteLine(\"PROGRESS:$pct\")\r\n\
                       [Console]::Out.Flush()\r\n\
                     }}\r\n\
                   }} elseif ($lastPct -eq -1) {{\r\n\
                     $lastPct = 255\r\n\
                     [Console]::Out.WriteLine('PROGRESS:255')\r\n\
                     [Console]::Out.Flush()\r\n\
                   }}\r\n\
                 }}\r\n\
               }} finally {{\r\n\
                 $outStream.Dispose()\r\n\
                 $inStream.Dispose()\r\n\
               }}\r\n\
             }} finally {{\r\n\
               $resp.Close()\r\n\
             }}\r\n\
             [Console]::Out.WriteLine('STAGE:VERIFY')\r\n\
             [Console]::Out.Flush()\r\n\
             $actualHash = (Get-FileHash -LiteralPath '{ps_part}' -Algorithm SHA256).Hash.ToLowerInvariant()\r\n\
             [Console]::Out.WriteLine(\"HASH:$actualHash\")\r\n\
             if ('{ps_sums_url}' -ne '') {{\r\n\
               try {{\r\n\
                 $sr = Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 -Headers @{{ 'User-Agent' = 'OpenShellMenu/{CURRENT_VERSION}' }} -Uri '{ps_sums_url}'\r\n\
                 foreach ($ln in ($sr.Content -split \"`r?`n\")) {{\r\n\
                   if ($ln.Trim() -ne '') {{ [Console]::Out.WriteLine(\"SUM:$ln\") }}\r\n\
                 }}\r\n\
               }} catch {{}}\r\n\
             }}\r\n"
        );

        let dl_script_path =
            crate::backup::write_ps1_script_unique("osm-download", &download_script)
                .map_err(|err| format!("failed to stage download script: {err}"))?;

        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&dl_script_path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| {
                let _ = std::fs::remove_file(&dl_script_path);
                format!("failed to start download: {err}")
            })?;

        let err_handle = child.stderr.take().map(|mut s| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = std::io::Read::read_to_end(&mut s, &mut buf);
                buf
            })
        });

        let mut actual_hash = String::new();
        let mut sums_lines = Vec::new();
        if let Some(stdout) = child.stdout.take() {
            let reader = std::io::BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if let Some(pct_str) = trimmed.strip_prefix("PROGRESS:") {
                    if let Ok(pct) = pct_str.parse::<u8>() {
                        if pct <= 100 {
                            progress.set_percent(Some(pct));
                        } else {
                            progress.set_percent(None);
                        }
                    }
                } else if trimmed == "STAGE:VERIFY" {
                    progress.set_stage(UpdateStage::Verifying);
                    progress.set_percent(Some(100));
                } else if let Some(h) = trimmed.strip_prefix("HASH:") {
                    actual_hash = h.trim().to_ascii_lowercase();
                } else if let Some(s) = trimmed.strip_prefix("SUM:") {
                    sums_lines.push(s.to_string());
                }
            }
        }

        let status = child
            .wait()
            .map_err(|err| format!("download wait failed: {err}"))?;
        let _ = std::fs::remove_file(&dl_script_path);
        let stderr_bytes = err_handle.and_then(|h| h.join().ok()).unwrap_or_default();

        if !status.success() {
            let _ = std::fs::remove_file(&part_path);
            let stderr = String::from_utf8_lossy(&stderr_bytes).trim().to_string();
            let brief = stderr
                .lines()
                .next()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("download failed");
            return Err(brief.to_string());
        }

        // 2. Verify SHA-256 checksum when SHA256SUMS.txt lists this artifact.
        progress.set_stage(UpdateStage::Verifying);
        if !sums_lines.is_empty() {
            let sums_text = sums_lines.join("\n");
            if let Some(expected_hash) = parse_sha256sums_for_asset(&sums_text, &asset_name) {
                if actual_hash != expected_hash {
                    let _ = std::fs::remove_file(&part_path);
                    return Err("SHA-256 checksum mismatch; aborted update".to_string());
                }
            }
        }

        if final_path.exists() {
            let _ = std::fs::remove_file(&final_path);
        }
        std::fs::rename(&part_path, &final_path)
            .map_err(|err| format!("failed to finalize downloaded update file: {err}"))?;

        // 3. Prepare and spawn detached handoff updater.
        progress.set_stage(UpdateStage::Installing);
        let pid = std::process::id();
        let handoff_script = match mode {
            InstallMode::InnoSetup => build_installer_update_script(pid, &final_path, &current_exe),
            InstallMode::Portable => {
                let stage_root = updates_dir.join(format!("stage-v{}", info.latest_version));
                if stage_root.exists() {
                    let _ = std::fs::remove_dir_all(&stage_root);
                }
                std::fs::create_dir_all(&stage_root)
                    .map_err(|err| format!("failed to create update staging dir: {err}"))?;

                let ps_zip = escape_ps_single_quoted(&final_path.to_string_lossy());
                let ps_stage = escape_ps_single_quoted(&stage_root.to_string_lossy());
                let extract_cmd = format!(
                    "$ErrorActionPreference = 'Stop'; Expand-Archive -LiteralPath '{ps_zip}' -DestinationPath '{ps_stage}' -Force"
                );
                let out = Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-WindowStyle",
                        "Hidden",
                        "-Command",
                        &extract_cmd,
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                    .map_err(|err| format!("failed to extract update zip: {err}"))?;
                if !out.status.success() {
                    let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    return Err(format!("failed to extract update zip: {err_msg}"));
                }

                // Locate directory containing `OpenShellMenu.exe` (flat or single top-level dir).
                let source_dir = if stage_root.join("OpenShellMenu.exe").is_file() {
                    stage_root.clone()
                } else {
                    let mut nested = None;
                    if let Ok(rd) = std::fs::read_dir(&stage_root) {
                        for entry in rd.flatten() {
                            let cand = entry.path();
                            if cand.is_dir() && cand.join("OpenShellMenu.exe").is_file() {
                                nested = Some(cand);
                                break;
                            }
                        }
                    }
                    nested.ok_or_else(|| {
                        "downloaded zip does not contain OpenShellMenu.exe".to_string()
                    })?
                };

                build_portable_update_script(pid, &source_dir, &exe_dir, &final_path, &stage_root)
            }
        };

        let handoff_path =
            crate::backup::write_ps1_script_unique("osm-apply-update", &handoff_script)
                .map_err(|err| format!("failed to stage update launcher: {err}"))?;

        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&handoff_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("failed to launch update handoff: {err}"))?;

        Ok(mode)
    }
    #[cfg(not(windows))]
    {
        let _ = (info, progress);
        Err("in-app self-update is only supported on Windows".to_string())
    }
}

/// Opens a validated OpenShellMenu GitHub Release URL in the user's default web browser.
///
/// # Errors
/// Returns an error if the URL fails allowlist validation or the OS launcher fails.
pub fn open_url_in_browser(url: &str) -> Result<(), String> {
    if !is_allowed_release_url(url) {
        return Err("blocked disallowed update URL".to_string());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        Command::new("explorer.exe")
            .arg(url.trim())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("failed to open browser: {err}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        build_installer_update_script, build_portable_update_script, detect_install_mode_from_dir,
        is_allowed_release_url, is_newer_version, parse_github_release_json, parse_semver,
        parse_sha256sums_for_asset, summarize_release_notes, InstallMode, UpdateProgress,
        UpdateStage, AUTO_UPDATE_CHECK_DELAY_SECS, RELEASES_PAGE_URL,
    };

    #[test]
    fn semver_parsing_and_comparison_work() {
        assert_eq!(parse_semver("v0.1.2"), Some((0, 1, 2)));
        assert_eq!(parse_semver("0.1.3-beta.1"), Some((0, 1, 3)));
        assert_eq!(parse_semver("bad"), None);

        assert!(is_newer_version("0.1.2", "v0.1.3"));
        assert!(is_newer_version("0.1.9", "0.2.0"));
        assert!(is_newer_version("0.9.9", "1.0.0"));
        assert!(!is_newer_version("0.1.2", "v0.1.2"));
        assert!(!is_newer_version("0.1.3", "0.1.2"));
    }

    #[test]
    fn parses_github_release_json_and_picks_setup_portable_and_checksums() {
        let sample = r####"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/pandaJS404/OpenShellMenu/releases/tag/v0.2.0",
            "body": "### 改进 / Changed\n- **打开方式分组**：更清爽\n\n---\n\n### 下载说明 / Downloads\n- Setup.exe",
            "assets": [
                {
                    "name": "OpenShellMenu-v0.2.0-win-x64-portable.zip",
                    "browser_download_url": "https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.2.0/OpenShellMenu-v0.2.0-win-x64-portable.zip"
                },
                {
                    "name": "OpenShellMenu-v0.2.0-Setup-x64.exe",
                    "browser_download_url": "https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.2.0/OpenShellMenu-v0.2.0-Setup-x64.exe"
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.2.0/SHA256SUMS.txt"
                }
            ]
        }"####;

        let info = parse_github_release_json(sample, "0.1.2").expect("valid json");
        assert!(info.has_update);
        assert_eq!(info.latest_version, "0.2.0");
        assert_eq!(info.tag_name, "v0.2.0");
        assert_eq!(
            info.installer_url.as_deref(),
            Some("https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.2.0/OpenShellMenu-v0.2.0-Setup-x64.exe")
        );
        assert_eq!(
            info.portable_url.as_deref(),
            Some("https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.2.0/OpenShellMenu-v0.2.0-win-x64-portable.zip")
        );
        assert_eq!(
            info.checksums_url.as_deref(),
            Some("https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.2.0/SHA256SUMS.txt")
        );
        assert!(info.release_notes.contains("打开方式分组"));
        assert!(!info.release_notes.contains("Setup.exe"));
    }

    #[test]
    fn url_validation_blocks_arbitrary_schemes_and_hosts() {
        assert!(is_allowed_release_url(RELEASES_PAGE_URL));
        assert!(is_allowed_release_url(
            "https://github.com/pandaJS404/OpenShellMenu/releases/tag/v0.1.2"
        ));
        assert!(!is_allowed_release_url(
            "https://evil.example.com/setup.exe"
        ));
        assert!(!is_allowed_release_url("cmd.exe /c calc"));
        assert!(!is_allowed_release_url(
            "https://github.com/pandaJS404/OpenShellMenu/releases & calc"
        ));
    }

    #[test]
    fn summarize_release_notes_stops_before_download_footer() {
        let md = "### 修复 / Fixed\n- 修复 A\n- 修复 B\n\n---\n### 下载说明 / Downloads\n- xxx";
        let summary = summarize_release_notes(md, 6);
        assert_eq!(summary, "### 修复 / Fixed\n- 修复 A\n- 修复 B");

        let changelog = "# Changelog\n\n## [0.1.5] - 2026-12-25\n\n### 修复 / Fixed\n- 修复打开方式\n\n## [0.1.4] - 2026-12-24\n- 旧版本\n";
        let sec = super::extract_changelog_section(changelog, "v0.1.5");
        assert!(sec.contains("修复打开方式"));
        assert!(!sec.contains("旧版本"));
    }

    #[test]
    fn parses_rate_limit_free_web_release_fallback_json() {
        let web_json = r#"{"id":495884436,"tag_name":"v0.1.3","update_url":"/pandaJS404/OpenShellMenu/releases/tag/v0.1.3"}"#;
        let info = parse_github_release_json(web_json, "0.1.2").expect("valid web json");
        assert!(info.has_update);
        assert_eq!(info.latest_version, "0.1.3");
        assert_eq!(
            info.html_url,
            "https://github.com/pandaJS404/OpenShellMenu/releases/tag/v0.1.3"
        );
        assert_eq!(
            info.installer_url.as_deref(),
            Some("https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.1.3/OpenShellMenu-v0.1.3-Setup-x64.exe")
        );
        assert_eq!(
            info.portable_url.as_deref(),
            Some("https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.1.3/OpenShellMenu-v0.1.3-win-x64-portable.zip")
        );
        assert_eq!(
            info.checksums_url.as_deref(),
            Some("https://github.com/pandaJS404/OpenShellMenu/releases/download/v0.1.3/SHA256SUMS.txt")
        );
    }

    #[test]
    fn auto_update_delay_is_one_minute_and_progress_tracks_stages() {
        assert_eq!(AUTO_UPDATE_CHECK_DELAY_SECS, 60);

        let prog = UpdateProgress::new();
        assert_eq!(prog.percent(), Some(0));
        assert_eq!(prog.stage(), UpdateStage::Downloading);
        prog.set_percent(Some(57));
        assert_eq!(prog.percent(), Some(57));
        prog.set_percent(None);
        assert_eq!(prog.percent(), None);
        prog.set_stage(UpdateStage::Verifying);
        assert_eq!(prog.stage(), UpdateStage::Verifying);
        prog.set_stage(UpdateStage::Installing);
        assert_eq!(prog.stage(), UpdateStage::Installing);
    }

    #[test]
    fn parse_sha256sums_handles_bom_star_prefix_and_case_insensitivity() {
        let hash_setup = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        let hash_zip = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let body = format!(
            "\u{feff}{hash_setup}  OpenShellMenu-v0.1.5-Setup-x64.exe\r\n\
             {hash_zip} *OpenShellMenu-v0.1.5-win-x64-portable.zip\r\n"
        );

        assert_eq!(
            parse_sha256sums_for_asset(&body, "openshellmenu-v0.1.5-setup-x64.exe").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(
            parse_sha256sums_for_asset(&body, "OpenShellMenu-v0.1.5-win-x64-portable.zip")
                .as_deref(),
            Some(hash_zip)
        );
        assert_eq!(parse_sha256sums_for_asset(&body, "other.exe"), None);
    }

    #[test]
    fn detect_install_mode_and_handoff_scripts_escape_paths() {
        assert_eq!(
            detect_install_mode_from_dir(Path::new(r"C:\Program Files\OpenShellMenu")),
            InstallMode::InnoSetup
        );
        assert_eq!(
            detect_install_mode_from_dir(Path::new(r"D:\Tools\OpenShellMenu")),
            InstallMode::Portable
        );

        let setup_ps = build_installer_update_script(
            4242,
            Path::new(r"C:\Users\O'Brien\setup.exe"),
            Path::new(r"C:\Program Files\OpenShellMenu\OpenShellMenu.exe"),
        );
        assert!(setup_ps.contains("Get-Process -Id 4242"));
        assert!(setup_ps.contains("O''Brien"));
        assert!(setup_ps.contains("'/SILENT'"));

        let portable_ps = build_portable_update_script(
            9999,
            Path::new(r"C:\tmp\stage"),
            Path::new(r"D:\App's\OpenShellMenu"),
            Path::new(r"C:\tmp\pkg.zip"),
            Path::new(r"C:\tmp\stage"),
        );
        assert!(portable_ps.contains("Get-Process -Id 9999"));
        assert!(portable_ps.contains("App''s"));
        assert!(portable_ps.contains("OpenShellMenu.exe"));
    }

    #[test]
    fn live_check_for_updates_succeeds_when_enabled() {
        if std::env::var_os("OSM_LIVE_UPDATE_TEST").is_none() {
            return;
        }
        let info = super::check_for_updates().expect("live update check should succeed");
        assert!(parse_semver(&info.latest_version).is_some());
        assert!(is_allowed_release_url(&info.html_url));
    }
}
