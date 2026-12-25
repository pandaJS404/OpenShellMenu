//! Lightweight GitHub Releases version checker and browser opener.
//!
//! Queries `https://api.github.com/repos/pandaJS404/OpenShellMenu/releases/latest`
//! out-of-band using Windows's native system TLS & proxy stack (zero extra HTTP crates)
//! and parses the JSON payload strictly in Rust.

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

/// Minimum interval (7 days, in seconds) between automatic background update checks.
pub const AUTO_UPDATE_CHECK_INTERVAL_SECS: i64 = 7 * 24 * 60 * 60;

/// Returns `true` when an automatic background update check is due based on `last_checked_ts`
/// (Unix seconds) and `now_ts` (Unix seconds). Manual checks bypass this throttle.
#[must_use]
pub const fn should_auto_check_update(last_checked_ts: Option<i64>, now_ts: i64) -> bool {
    match last_checked_ts {
        None => true,
        Some(last) => now_ts.saturating_sub(last) >= AUTO_UPDATE_CHECK_INTERVAL_SECS,
    }
}

const ALLOWED_URL_PREFIX: &str = "https://github.com/pandaJS404/OpenShellMenu/";

/// Result of checking GitHub Releases against [`CURRENT_VERSION`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    /// Current locally running version (without leading `v`).
    pub current_version: String,
    /// Latest release version reported by GitHub (without leading `v`).
    pub latest_version: String,
    /// Original GitHub tag name (e.g. `v0.1.3`).
    pub tag_name: String,
    /// Web URL of the GitHub Release page.
    pub html_url: String,
    /// Direct download URL of the Windows x64 Inno Setup installer asset, if attached.
    pub installer_url: Option<String>,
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
        let cleaned = line
            .trim_start_matches('#')
            .trim()
            .replace("**", "")
            .replace('`', "");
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

    let latest_clean = parsed
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if parse_semver(&latest_clean).is_none() {
        return Err(format!("invalid release tag: {}", parsed.tag_name));
    }

    let html_url = if is_allowed_release_url(&parsed.html_url) {
        parsed.html_url
    } else {
        let candidate = format!(
            "{ALLOWED_URL_PREFIX}releases/tag/{}",
            parsed.tag_name.trim()
        );
        if is_allowed_release_url(&candidate) {
            candidate
        } else {
            RELEASES_PAGE_URL.to_string()
        }
    };

    let installer_url = parsed
        .assets
        .into_iter()
        .find(|asset| {
            let low = asset.name.to_ascii_lowercase();
            low.ends_with(".exe") && low.contains("setup")
        })
        .map(|asset| asset.browser_download_url)
        .filter(|url| is_allowed_release_url(url))
        .or_else(|| {
            let candidate = format!(
                "{ALLOWED_URL_PREFIX}releases/download/{}/OpenShellMenu-v{latest_clean}-Setup-x64.exe",
                parsed.tag_name.trim()
            );
            is_allowed_release_url(&candidate).then_some(candidate)
        });

    let current_clean = current_version
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let has_update = is_newer_version(&current_clean, &latest_clean);
    let release_notes = summarize_release_notes(&parsed.body, 8);

    Ok(UpdateInfo {
        current_version: current_clean,
        latest_version: latest_clean,
        tag_name: parsed.tag_name,
        html_url,
        installer_url,
        release_notes,
        has_update,
    })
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
        parse_github_release_json(&body, CURRENT_VERSION)
    }
    #[cfg(not(windows))]
    {
        Err("update check is only supported on Windows".to_string())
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
    use super::{
        is_allowed_release_url, is_newer_version, parse_github_release_json, parse_semver,
        summarize_release_notes, RELEASES_PAGE_URL,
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
    fn parses_github_release_json_and_picks_setup_installer() {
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
        assert_eq!(summary, "修复 / Fixed\n- 修复 A\n- 修复 B");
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
    }

    #[test]
    fn auto_update_check_throttles_to_once_every_seven_days() {
        use super::{should_auto_check_update, AUTO_UPDATE_CHECK_INTERVAL_SECS};

        let t0 = 1_700_000_000i64;
        assert!(should_auto_check_update(None, t0));
        assert!(!should_auto_check_update(Some(t0), t0));
        assert!(!should_auto_check_update(
            Some(t0),
            t0 + AUTO_UPDATE_CHECK_INTERVAL_SECS - 1
        ));
        assert!(should_auto_check_update(
            Some(t0),
            t0 + AUTO_UPDATE_CHECK_INTERVAL_SECS
        ));
        assert!(should_auto_check_update(
            Some(t0),
            t0 + AUTO_UPDATE_CHECK_INTERVAL_SECS + 86_400
        ));
        // Backward clock skew should not trigger repeated checks.
        assert!(!should_auto_check_update(Some(t0 + 3600), t0));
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
