//! Native GPUI `=0.3.0` desktop studio interface for **OpenShellMenu**.
//!
//! Features a dual-layer Windows 11 context-menu live preview (primary modern menu +
//! classic *Show more options*), grouped-by-extension *Open with* editing, real cached
//! Windows application icons, full snapshot backup/rollback, and bilingual localization.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::prelude::{
    FluentBuilder, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled,
};
use gpui::{
    div, img, px, rgb, rgba, svg, AnyElement, Context, FocusHandle, IntoElement, KeyDownEvent,
    MouseButton, ObjectFit, Render, SharedString, StyledImage, Window, WindowControlArea,
};
use openshellmenu::backup;
use openshellmenu::backup::{BackupEntry, NativeBackupState};
use openshellmenu::blocked_reg;
use openshellmenu::config_io;
use openshellmenu::elevate;
use openshellmenu::i18n;
use openshellmenu::model::{
    AppConfig, Language, MenuBackend, MenuVisibility, RuntimeState, SceneFilter, StatusFilter,
    ThemeMode, ToolbarAction,
};
use openshellmenu::openwith_reg;
use openshellmenu::openwith_reg::{
    OpenWithListSnapshot, OpenWithOutcome, PlannedOpenWith, RegistryAction,
};
use openshellmenu::scanner;
use openshellmenu::shell_new_reg;
use openshellmenu::studio_view;
use openshellmenu::theme::ThemePalette;
use openshellmenu::updater::{self, UpdateInfo};

fn collect_open_with_exts(custom_extensions: &[String]) -> Vec<String> {
    let mut exts: Vec<String> = scanner::DEFAULT_OPENWITH_EXTS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    for raw in custom_extensions {
        let clean = raw.trim().trim_start_matches('.').to_ascii_lowercase();
        if clean.is_empty() {
            continue;
        }
        let dotted = format!(".{clean}");
        if !exts.iter().any(|e| e.eq_ignore_ascii_case(&dotted)) {
            exts.push(dotted);
        }
    }
    exts
}

fn capture_mru_for_exts(exts: &[String]) -> Vec<OpenWithListSnapshot> {
    let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
    openwith_reg::capture_open_with_list_snapshots(&refs)
}

/// Active side/overlay drawer view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveDrawer {
    /// No drawer open.
    None,
    /// Planned HKCU Blocked & OpenWith changes preview.
    Diff,
    /// Backup history and one-click rollback.
    Backups,
    /// Theme, language, glass effect, elevation, and JSON import/export settings.
    Settings,
    /// Dedicated release-notes & direct in-app update dialog.
    Update,
}

/// Auto-dismissing toast notification shown centered at the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastNotice {
    /// Text message to display.
    pub message: String,
    /// Timestamp after which the toast auto-dismisses.
    pub expires_at: Instant,
}

/// Active inline text input target handled via `focus_handle` + `on_key_down`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum InputTarget {
    Search,
    AddCustomExt,
}

/// Two-step inline confirmation target for destructive backup deletion actions.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingBackupDelete {
    One(String),
    All,
}

/// Async GitHub Releases update-check and in-app self-update status.
#[derive(Debug, Clone, PartialEq, Eq)]
enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate(UpdateInfo),
    Available(UpdateInfo),
    Updating {
        info: UpdateInfo,
        percent: Option<u8>,
        stage: updater::UpdateStage,
    },
    UpdateFailed {
        info: UpdateInfo,
        error: String,
    },
    Error(String),
}

/// Root GPUI view state for OpenShellMenu.
pub struct OpenShellMenuApp {
    config: AppConfig,
    active_scene: SceneFilter,
    search_query: String,
    active_drawer: ActiveDrawer,
    backups: Vec<BackupEntry>,
    backups_loaded: bool,
    backups_loading: bool,
    pending_backup_delete: Option<PendingBackupDelete>,
    update_state: UpdateCheckState,
    current_mru_snapshots: Vec<OpenWithListSnapshot>,
    original_mru_snapshots: Vec<OpenWithListSnapshot>,
    cached_blocked_plan: Vec<blocked_reg::BlockedChange>,
    cached_classic_plan: Vec<blocked_reg::ClassicVerbChange>,
    cached_shell_new_plan: Vec<shell_new_reg::ShellNewChange>,
    cached_hkcu_plan: Option<Vec<PlannedOpenWith>>,
    hkcu_blocked_snapshot: std::collections::HashMap<String, String>,
    classic_verb_snapshot: blocked_reg::ClassicVerbSnapshot,
    shell_new_snapshot: shell_new_reg::ShellNewSnapshot,
    diff_dirty: bool,
    toast: Option<ToastNotice>,
    toast_seq: u64,
    is_demo_data: bool,
    tree_open_with_open: bool,
    focus_handle: FocusHandle,
    active_input: Option<InputTarget>,
    input_buf: String,
    preview_more_options: bool,
    preview_show_dynamic: bool,
    preview_show_system_hidden: bool,
    preview_expanded_submenus: HashSet<String>,
    open_with_selected_ext: Option<String>,
    is_loading: bool,
    is_applying: bool,
    config_path: PathBuf,
}

/// Maps a scanned or built-in menu item to a crisp monochrome outline SVG asset path.
fn menu_item_icon(item: &openshellmenu::model::MenuItem) -> &'static str {
    let k = item.raw_key.trim().to_ascii_lowercase();
    let label = item.display_zh.trim().to_ascii_lowercase();
    match k.as_str() {
        "view" => "assets/ic-grid.svg",
        "sort_by" => "assets/ic-sort.svg",
        "refresh" => "assets/ic-refresh.svg",
        "undo" => "assets/ic-undo.svg",
        "new" => "assets/ic-plus-circle.svg",
        "display" => "assets/ic-display.svg",
        "personalize" => "assets/ic-palette.svg",
        "new_folder" | "workfolders" | "pintohomefile" | "addtofavorites" | "img_add_favorites"
        | "dir_open" | "open_new_tab" | "open_new_window" | "pin_to_start" | "pintostartscreen"
        | "file_open" => "assets/ic-folder.svg",
        "copy_as_path" | "copyaspath" | "copyaspathmenu" | "file_copy_as_path" => {
            "assets/ic-copy.svg"
        }
        "dir_properties"
        | "file_properties"
        | "properties"
        | "file_open_with"
        | "classic_create_shortcut"
        | "img_ai_actions" => "assets/ic-app.svg",
        "classic_previous_versions" => "assets/ic-undo.svg",
        "classic_cut" => "assets/ic-cut.svg",
        "classic_copy" => "assets/ic-copy.svg",
        "classic_delete" => "assets/ic-trash.svg",
        "classic_rename" => "assets/ic-edit.svg",
        "sendto" | "img_share_with" => "assets/ic-share.svg",
        "lenovosafemenu" => "assets/ic-shield.svg",
        "openterminalhere" | "cmd" | "powershell" | "wsl" => "assets/ic-terminal.svg",
        "openwithcode" | "vscode" | "code" | "anycode" | "zcode.openinzcode" | "git_gui"
        | "git_shell" | "openprojectincodex" => "assets/ic-code.svg",
        "bandizipshellmenu"
        | "bandizipshellextension"
        | "aabdzctx"
        | "bandizip"
        | "compress"
        | "compress_to"
        | "file_compress_to" => "assets/ic-archive.svg",
        "powerrenamecommand" | "powerrenameext" | "powerrename" | "openinnotepad"
        | "notepadedit" | "editstickers" => "assets/ic-edit.svg",
        "editinpaint"
        | "paintedit"
        | "ashelledit"
        | "shelledit"
        | "photosedit"
        | "rotate"
        | "rotate90"
        | "img_rotate_right"
        | "img_rotate_left"
        | "img_set_wallpaper"
        | "setdesktopwallpaper"
        | "imageresizer" => "assets/ic-image.svg",
        "share" | "sharewith" | "sharing" | "oppoconnectshare" => "assets/ic-share.svg",
        "updateencryptionsettings"
        | "updateencryptionsettingswork"
        | "decrypt"
        | "open with encryptionmenu" => "assets/ic-shield.svg",
        _ if k.contains("amd") || label.contains("amd") => "assets/ic-image.svg",
        _ if k.contains("bandizip") => "assets/ic-archive.svg",
        _ if k.contains("code") || k.contains("git") => "assets/ic-code.svg",
        _ if k.contains("terminal") || k.contains("shell") => "assets/ic-terminal.svg",
        _ if k.contains("share") || k.contains("connect") => "assets/ic-share.svg",
        _ => "assets/ic-app.svg",
    }
}

/// Renders a real extracted Windows PNG icon when available, falling back to an outline SVG.
///
/// For pure-white AppX glyphs (such as OpenAI Codex), falls back to the monochrome outline SVG
/// in light mode so the icon remains clearly legible on white surfaces.
fn render_menu_icon(
    item: &openshellmenu::model::MenuItem,
    fallback_color: gpui::Rgba,
    is_dark: bool,
) -> AnyElement {
    let white_glyph_on_light = !is_dark && item.raw_key.eq_ignore_ascii_case("openprojectincodex");
    if !white_glyph_on_light {
        if let Some(p) = item.icon_path.as_deref().filter(|s| !s.trim().is_empty()) {
            return img(PathBuf::from(p))
                .w(px(16.0))
                .h(px(16.0))
                .flex_none()
                .object_fit(ObjectFit::Contain)
                .into_any_element();
        }
    }
    svg()
        .path(menu_item_icon(item))
        .size(px(16.0))
        .flex_none()
        .text_color(fallback_color)
        .into_any_element()
}

/// Renders a real extracted Windows PNG icon for an `OpenWithEntry`, falling back to `ic-file.svg`.
fn render_open_with_icon(
    entry: &openshellmenu::model::OpenWithEntry,
    fallback_color: gpui::Rgba,
) -> AnyElement {
    if let Some(p) = entry.icon_path.as_deref().filter(|s| !s.trim().is_empty()) {
        return img(PathBuf::from(p))
            .w(px(15.0))
            .h(px(15.0))
            .flex_none()
            .object_fit(ObjectFit::Contain)
            .into_any_element();
    }
    svg()
        .path("assets/ic-file.svg")
        .size(px(14.0))
        .flex_none()
        .text_color(fallback_color)
        .into_any_element()
}

/// Detects whether Windows currently uses light app theme (`AppsUseLightTheme != 0`).
fn detect_windows_default_theme() -> ThemeMode {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) =
            hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        {
            if let Ok(v) = key.get_value::<u32, _>("AppsUseLightTheme") {
                return if v != 0 {
                    ThemeMode::LightMinimal
                } else {
                    ThemeMode::DarkMatte
                };
            }
        }
    }
    ThemeMode::DarkMatte
}

impl OpenShellMenuApp {
    /// Loads saved config synchronously so the very first frame renders in the exact
    /// light/dark theme without flashing, then runs registry scan and probing asynchronously.
    #[must_use]
    pub fn new(cx: &mut Context<Self>) -> Self {
        let config_path = config_io::default_config_path();
        let mut initial_config =
            config_io::load_config_file(&config_path).unwrap_or_else(|_| AppConfig {
                theme: detect_windows_default_theme(),
                ..AppConfig::default()
            });
        initial_config.backend = MenuBackend::NativeWin11;
        initial_config
            .items
            .retain(|i| i.id != "builtin_desktop_new_folder");
        // Keep the very first frame instant (zero synchronous registry walks on UI thread);
        // the background startup task immediately loads real snapshots asynchronously.
        let initial_blocked = std::collections::HashMap::new();
        let initial_classic = blocked_reg::ClassicVerbSnapshot::default();
        let initial_shell_new = shell_new_reg::ShellNewSnapshot::default();

        let initial_mru_baselines = initial_config.open_with_mru_baselines.clone();

        let app = Self {
            config: initial_config,
            active_scene: SceneFilter::Desktop,
            search_query: String::new(),
            active_drawer: ActiveDrawer::None,
            backups: Vec::new(),
            backups_loaded: false,
            backups_loading: false,
            pending_backup_delete: None,
            update_state: UpdateCheckState::Idle,
            current_mru_snapshots: Vec::new(),
            original_mru_snapshots: initial_mru_baselines,
            cached_blocked_plan: Vec::new(),
            cached_classic_plan: Vec::new(),
            cached_shell_new_plan: Vec::new(),
            cached_hkcu_plan: None,
            hkcu_blocked_snapshot: initial_blocked,
            classic_verb_snapshot: initial_classic,
            shell_new_snapshot: initial_shell_new,
            diff_dirty: true,
            toast: None,
            toast_seq: 0,
            is_demo_data: cfg!(not(windows)),
            tree_open_with_open: true,
            focus_handle: cx.focus_handle(),
            active_input: None,
            input_buf: String::new(),
            preview_more_options: false,
            preview_show_dynamic: false,
            preview_show_system_hidden: false,
            preview_expanded_submenus: HashSet::new(),
            open_with_selected_ext: None,
            is_loading: true,
            is_applying: false,
            config_path,
        };

        let startup_exts = collect_open_with_exts(&app.config.custom_extensions);
        let startup_exts_sync = startup_exts.clone();
        let startup_custom_exts = app.config.custom_extensions.clone();
        let cached_icon_paths: Vec<String> = app
            .config
            .items
            .iter()
            .filter_map(|i| i.icon_path.clone())
            .chain(
                app.config
                    .open_with_items
                    .iter()
                    .filter_map(|e| e.icon_path.clone()),
            )
            .collect();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    let mut scan = scanner::scan_all();
                    if !startup_custom_exts.is_empty() {
                        let extra_items =
                            scanner::scan_custom_ext_shell_items(&startup_custom_exts);
                        for extra in extra_items {
                            scanner::merge_menu_item(&mut scan.main_items, extra);
                        }
                        let extra_ow = scanner::scan_open_with_for_exts(&startup_custom_exts);
                        scanner::merge_open_with_entries(&mut scan.open_with_items, extra_ow);
                    }
                    scanner::probe_dynamic_items_for_scenes(
                        &mut scan.main_items,
                        &startup_custom_exts,
                    );
                    let current_mru = capture_mru_for_exts(&startup_exts);
                    let backup_dir = backup::default_backup_dir();
                    let backup_mru = backup::list_backups(&backup_dir)
                        .ok()
                        .and_then(|list| list.into_iter().next())
                        .and_then(|entry| backup::restore_backup(&entry.snapshot_dir).ok())
                        .map(|snap| snap.open_with_snapshots)
                        .unwrap_or_default();
                    let hkcu_blocked = blocked_reg::read_hkcu_blocked();
                    let classic_snap = blocked_reg::read_classic_verb_snapshot();
                    let shell_new_snap = shell_new_reg::read_shell_new_snapshot();
                    let missing_icons: HashSet<String> = cached_icon_paths
                        .into_iter()
                        .filter(|p| !std::path::Path::new(p).is_file())
                        .collect();
                    (
                        scan,
                        current_mru,
                        backup_mru,
                        hkcu_blocked,
                        classic_snap,
                        shell_new_snap,
                        missing_icons,
                    )
                })
                .await;

            let _ = this.update(cx, |state, cx| {
                let (
                    scan,
                    current_mru,
                    backup_mru,
                    hkcu_blocked,
                    classic_snap,
                    shell_new_snap,
                    missing_icons,
                ) = loaded;
                let config = &mut state.config;
                if !missing_icons.is_empty() {
                    for it in &mut config.items {
                        if it
                            .icon_path
                            .as_deref()
                            .is_some_and(|p| missing_icons.contains(p))
                        {
                            it.icon_path = None;
                        }
                    }
                    for ow in &mut config.open_with_items {
                        if ow
                            .icon_path
                            .as_deref()
                            .is_some_and(|p| missing_icons.contains(p))
                        {
                            ow.icon_path = None;
                        }
                    }
                }
                if config.items.is_empty() {
                    config.items = scan.main_items;
                } else {
                    // Migrate legacy merged multi-scene classic `shell` items out so each scene
                    // gets its own independent toggle without losing user settings.
                    config
                        .items
                        .retain(|i| !(scanner::is_per_scene_classic_verb(i) && i.scenes.len() > 1));
                    // Refresh live runtime_state / probe metadata / cascading children
                    // without overwriting user theme or unsaved edits.
                    for fresh in &scan.main_items {
                        let fresh_per_scene = scanner::is_per_scene_classic_verb(fresh);
                        if let Some(cur) = config.items.iter_mut().find(|i| {
                            if !i.raw_key.eq_ignore_ascii_case(&fresh.raw_key) {
                                return false;
                            }
                            if fresh_per_scene && scanner::is_per_scene_classic_verb(i) {
                                i.scenes == fresh.scenes
                            } else {
                                true
                            }
                        }) {
                            cur.in_more_options = fresh.in_more_options;
                            cur.is_dynamic = fresh.is_dynamic;
                            cur.scenes = fresh.scenes.clone();
                            if scanner::lookup_friendly_name(&fresh.raw_key).is_some()
                                || cur.display_zh.eq_ignore_ascii_case(&cur.raw_key)
                            {
                                cur.display_zh = fresh.display_zh.clone();
                                cur.display_en = fresh.display_en.clone();
                            }
                            if cur.probe_clsid.is_none() {
                                cur.probe_clsid = fresh.probe_clsid.clone();
                                cur.probe_kind = fresh.probe_kind.clone();
                            }
                            if fresh.runtime_state.is_some() {
                                cur.runtime_state = fresh.runtime_state;
                            }
                            if !fresh.scene_states.is_empty() {
                                cur.scene_states = fresh.scene_states.clone();
                            }
                            if !fresh.scene_order.is_empty() {
                                cur.scene_order = fresh.scene_order.clone();
                            }
                            if fresh.icon_path.is_some() {
                                cur.icon_path = fresh.icon_path.clone();
                            }
                            for child in &fresh.children {
                                if !cur
                                    .children
                                    .iter()
                                    .any(|c| c.raw_key.eq_ignore_ascii_case(&child.raw_key))
                                {
                                    cur.children.push(child.clone());
                                }
                            }
                            if cur.raw_key.eq_ignore_ascii_case("new") {
                                cur.children.sort_by_key(scanner::shell_new_sort_key);
                            }
                        } else {
                            // Always merge newly discovered registry/COM/AppX/built-in items on launch.
                            scanner::merge_menu_item(&mut config.items, fresh.clone());
                        }
                    }
                }
                // Remove stale synthetic `builtin_desktop_new_folder` persisted by older builds.
                config
                    .items
                    .retain(|i| i.id != "builtin_desktop_new_folder");
                if config.backend == MenuBackend::NativeWin11 {
                    for item in &mut config.items {
                        let valid_clsid = item
                            .probe_clsid
                            .as_deref()
                            .and_then(blocked_reg::normalize_clsid);
                        match valid_clsid {
                            Some(clsid) => {
                                item.visibility = if hkcu_blocked.contains_key(&clsid) {
                                    MenuVisibility::Hide
                                } else {
                                    MenuVisibility::Show
                                };
                            }
                            None if item.id.starts_with("builtin_") => {
                                // Built-in shell32 items cannot be blocked natively;
                                // reset any stale hidden state back to Show.
                                item.visibility = MenuVisibility::Show;
                            }
                            None if blocked_reg::is_classic_shell_verb(item) => {
                                // Sync classic verb visibility symmetrically with actual registry flags.
                                let hidden_now =
                                    blocked_reg::is_classic_verb_hkcu_disabled(item, &classic_snap)
                                        || blocked_reg::is_classic_verb_hklm_locked(
                                            item,
                                            &classic_snap,
                                        )
                                        || blocked_reg::is_system_hidden_verb(item, &classic_snap);
                                item.visibility = if hidden_now {
                                    MenuVisibility::Hide
                                } else {
                                    MenuVisibility::Show
                                };
                            }
                            _ => {}
                        }
                    }
                }
                if config.open_with_items.is_empty() {
                    config.open_with_items = scan.open_with_items;
                } else {
                    scanner::sync_open_with_entries(
                        &mut config.open_with_items,
                        scan.open_with_items,
                        &startup_exts_sync,
                    );
                }
                state.is_demo_data = scan.is_demo_data;
                // Sync `New` submenu child visibility symmetrically with actual `ShellNew.osm_disabled` keys.
                for item in &mut state.config.items {
                    if item.raw_key.eq_ignore_ascii_case("new") {
                        for child in &mut item.children {
                            if let Some(ext) = shell_new_reg::ext_from_child_raw_key(&child.raw_key)
                            {
                                child.visibility =
                                    if shell_new_reg::is_ext_disabled(&shell_new_snap, &ext) {
                                        MenuVisibility::Hide
                                    } else {
                                        MenuVisibility::Show
                                    };
                            }
                        }
                    }
                }
                state.hkcu_blocked_snapshot = hkcu_blocked;
                state.classic_verb_snapshot = classic_snap;
                state.shell_new_snapshot = shell_new_snap;
                openwith_reg::merge_mru_snapshots(&mut state.original_mru_snapshots, &backup_mru);
                openwith_reg::merge_mru_snapshots(&mut state.original_mru_snapshots, &current_mru);
                openwith_reg::merge_mru_snapshots(
                    &mut state.config.open_with_mru_baselines,
                    &state.original_mru_snapshots,
                );
                state.current_mru_snapshots = current_mru;
                state.is_loading = false;
                state.mark_config_dirty();
                cx.notify();
            });
        })
        .detach();

        // Schedule a one-shot silent background update check 1 minute after launch.
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(updater::AUTO_UPDATE_CHECK_DELAY_SECS))
                .await;
            let _ = this.update(cx, |state, cx| {
                if matches!(state.update_state, UpdateCheckState::Idle) {
                    state.check_for_updates_async(true, cx);
                }
            });
        })
        .detach();

        app
    }

    fn check_for_updates_async(&mut self, silent: bool, cx: &mut Context<Self>) {
        if matches!(
            self.update_state,
            UpdateCheckState::Checking | UpdateCheckState::Updating { .. }
        ) {
            return;
        }
        if !silent {
            self.update_state = UpdateCheckState::Checking;
            cx.notify();
        }
        let lang = self.config.language;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { updater::check_for_updates() })
                .await;
            let _ = this.update(cx, |app, cx| {
                let t = i18n::strings(lang);
                match result {
                    Ok(info) if info.has_update => {
                        let notice =
                            format!("{}v{}", t.update_available_prefix, info.latest_version);
                        app.update_state = UpdateCheckState::Available(info);
                        app.config.last_update_check_ts = Some(chrono::Utc::now().timestamp());
                        app.persist_config_async(cx);
                        if !silent || app.active_drawer == ActiveDrawer::None {
                            app.active_drawer = ActiveDrawer::Update;
                        }
                        if !silent {
                            app.show_toast(notice, cx);
                        }
                    }
                    Ok(info) => {
                        app.update_state = UpdateCheckState::UpToDate(info);
                        app.config.last_update_check_ts = Some(chrono::Utc::now().timestamp());
                        app.persist_config_async(cx);
                        if !silent {
                            app.show_toast(t.update_up_to_date, cx);
                        }
                    }
                    Err(err) => {
                        if !silent {
                            let msg = format!("{}{err}", t.update_check_failed_prefix);
                            app.update_state = UpdateCheckState::Error(err);
                            app.show_error_toast(msg, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start_in_app_update(&mut self, info: UpdateInfo, cx: &mut Context<Self>) {
        if matches!(self.update_state, UpdateCheckState::Updating { .. }) {
            return;
        }
        let lang = self.config.language;
        self.update_state = UpdateCheckState::Updating {
            info: info.clone(),
            percent: Some(0),
            stage: updater::UpdateStage::Downloading,
        };
        cx.notify();

        let progress = std::sync::Arc::new(updater::UpdateProgress::new());
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

        // Poll download/verify progress smoothly on the UI loop until the background task ends.
        let poll_progress = std::sync::Arc::clone(&progress);
        let poll_done = std::sync::Arc::clone(&done);
        let poll_info = info.clone();
        cx.spawn(async move |this, cx| {
            while !poll_done.load(std::sync::atomic::Ordering::Relaxed) {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                if poll_done.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let pct = poll_progress.percent();
                let stg = poll_progress.stage();
                let info_snap = poll_info.clone();
                let _ = this.update(cx, |app, cx| {
                    if matches!(app.update_state, UpdateCheckState::Updating { .. }) {
                        app.update_state = UpdateCheckState::Updating {
                            info: info_snap,
                            percent: pct,
                            stage: stg,
                        };
                        cx.notify();
                    }
                });
            }
        })
        .detach();

        let bg_info = info.clone();
        let bg_progress = std::sync::Arc::clone(&progress);
        let bg_done = std::sync::Arc::clone(&done);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let res = updater::download_and_launch_update(&bg_info, &bg_progress);
                    bg_done.store(true, std::sync::atomic::Ordering::Relaxed);
                    res
                })
                .await;

            match result {
                Ok(_mode) => {
                    let _ = this.update(cx, |app, cx| {
                        let t = i18n::strings(lang);
                        app.update_state = UpdateCheckState::Updating {
                            info: info.clone(),
                            percent: Some(100),
                            stage: updater::UpdateStage::Installing,
                        };
                        app.show_toast(t.update_installing, cx);
                        cx.notify();
                    });
                    cx.background_executor()
                        .timer(Duration::from_millis(350))
                        .await;
                    cx.update(|cx| {
                        cx.quit();
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |app, cx| {
                        let t = i18n::strings(lang);
                        app.update_state = UpdateCheckState::UpdateFailed {
                            info: info.clone(),
                            error: err.clone(),
                        };
                        app.show_error_toast(format!("{}{err}", t.update_apply_failed_prefix), cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn open_release_url(&mut self, url: &str, cx: &mut Context<Self>) {
        if let Err(err) = updater::open_url_in_browser(url) {
            self.show_error_toast(err, cx);
            cx.notify();
        }
    }

    fn toggle_open_with_visibility(&mut self, oid: &str) {
        let restored_pair =
            if let Some(ow) = self.config.open_with_items.iter_mut().find(|e| e.id == oid) {
                let restoring = ow.visibility == MenuVisibility::Hide;
                ow.visibility = if restoring {
                    MenuVisibility::Show
                } else {
                    MenuVisibility::Hide
                };
                let pair = (restoring && ow.registry_scope.contains("OpenWithList"))
                    .then(|| (ow.extension.clone(), ow.raw_name.clone()));
                self.mark_config_dirty();
                pair
            } else {
                None
            };
        if let Some((ext, raw_name)) = restored_pair {
            openwith_reg::ensure_mru_baseline_entry(
                &mut self.original_mru_snapshots,
                &ext,
                &raw_name,
            );
            openwith_reg::ensure_mru_baseline_entry(
                &mut self.config.open_with_mru_baselines,
                &ext,
                &raw_name,
            );
        }
    }

    fn persist_config_async(&self, cx: &mut Context<Self>) {
        let config_path = self.config_path.clone();
        let config_snapshot = self.config.clone();
        let lang = self.config.language;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { config_io::save_config_file(&config_path, &config_snapshot) })
                .await;
            if let Err(err) = res {
                let _ = this.update(cx, |app, cx| {
                    let prefix = i18n::strings(lang).err_config_save;
                    app.show_error_toast(format!("{prefix}{err}"), cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn export_json_with_dialog(&mut self, cx: &mut Context<Self>) {
        let default_path = self.config_path.clone();
        let config_snapshot = self.config.clone();
        let lang = self.config.language;
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let picked = config_io::pick_export_json_path(&default_path)?;
                    let Some(target) = picked else {
                        return Ok::<_, String>(None);
                    };
                    config_io::save_config_file(&target, &config_snapshot)
                        .map_err(|e| e.to_string())?;
                    Ok(Some(target))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                let t = i18n::strings(lang);
                match outcome {
                    Ok(Some(_)) => app.show_toast(t.toast_exported, cx),
                    Ok(None) => app.show_toast(t.toast_cancelled, cx),
                    Err(err) => app.show_error_toast(format!("{}{err}", t.err_export_failed), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn import_json_with_dialog(&mut self, cx: &mut Context<Self>) {
        let default_path = self.config_path.clone();
        let lang = self.config.language;
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let picked = config_io::pick_import_json_path(&default_path)?;
                    let Some(target) = picked else {
                        return Ok::<_, String>(None);
                    };
                    let parsed = config_io::load_config_file(&target).map_err(|e| e.to_string())?;
                    Ok(Some(parsed))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                let t = i18n::strings(lang);
                match outcome {
                    Ok(Some(parsed)) => {
                        app.config = parsed;
                        app.mark_config_dirty();
                        app.show_toast(t.toast_imported, cx);
                    }
                    Ok(None) => app.show_toast(t.toast_cancelled, cx),
                    Err(err) => app.show_error_toast(format!("{}{err}", t.err_import_failed), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn commit_active_input(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.active_input.take() else {
            return;
        };
        let value = std::mem::take(&mut self.input_buf);
        match target {
            InputTarget::Search => {}
            InputTarget::AddCustomExt => {
                let norm = value.trim().trim_start_matches('.').to_ascii_lowercase();
                if !norm.is_empty()
                    && !self
                        .config
                        .custom_extensions
                        .iter()
                        .any(|e| e.trim().trim_start_matches('.').eq_ignore_ascii_case(&norm))
                {
                    self.config.custom_extensions.push(norm.clone());
                    let dotted = format!(".{norm}");
                    self.active_scene = SceneFilter::CustomExt(norm);
                    self.mark_config_dirty();

                    let mut items_snapshot = self.config.items.clone();
                    cx.spawn(async move |this, cx| {
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                let extra_items = scanner::scan_custom_ext_shell_items(
                                    std::slice::from_ref(&dotted),
                                );
                                for extra in extra_items {
                                    scanner::merge_menu_item(&mut items_snapshot, extra);
                                }
                                scanner::probe_dynamic_items_for_scenes(
                                    &mut items_snapshot,
                                    std::slice::from_ref(&dotted),
                                );
                                let scanned_ow =
                                    scanner::scan_open_with_for_exts(std::slice::from_ref(&dotted));
                                let fresh_mru = capture_mru_for_exts(std::slice::from_ref(&dotted));
                                (items_snapshot, scanned_ow, fresh_mru)
                            })
                            .await;

                        let _ = this.update(cx, |state, cx| {
                            let (probed_items, scanned_ow, fresh_mru) = result;
                            for fresh in probed_items {
                                if let Some(cur) = state
                                    .config
                                    .items
                                    .iter_mut()
                                    .find(|i| i.raw_key.eq_ignore_ascii_case(&fresh.raw_key))
                                {
                                    for (k, v) in &fresh.scene_states {
                                        cur.scene_states.insert(k.clone(), *v);
                                    }
                                    for (k, v) in &fresh.scene_order {
                                        cur.scene_order.insert(k.clone(), *v);
                                    }
                                    if fresh.icon_path.is_some() && cur.icon_path.is_none() {
                                        cur.icon_path = fresh.icon_path.clone();
                                    }
                                    for sc in &fresh.scenes {
                                        if !cur.scenes.contains(sc) {
                                            cur.scenes.push(sc.clone());
                                        }
                                    }
                                } else {
                                    scanner::merge_menu_item(&mut state.config.items, fresh);
                                }
                            }
                            scanner::merge_open_with_entries(
                                &mut state.config.open_with_items,
                                scanned_ow,
                            );
                            openwith_reg::merge_mru_snapshots(
                                &mut state.original_mru_snapshots,
                                &fresh_mru,
                            );
                            openwith_reg::merge_mru_snapshots(
                                &mut state.current_mru_snapshots,
                                &fresh_mru,
                            );
                            state.mark_config_dirty();
                            cx.notify();
                        });
                    })
                    .detach();
                }
            }
        }
    }

    fn active_input_mut(&mut self, target: &InputTarget) -> Option<&mut String> {
        match target {
            InputTarget::Search => Some(&mut self.search_query),
            _ => Some(&mut self.input_buf),
        }
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.active_input.clone() else {
            return;
        };
        let key = event.keystroke.key.as_str();
        let mods = &event.keystroke.modifiers;

        if key == "escape" {
            self.active_input = None;
            self.input_buf.clear();
            cx.notify();
            return;
        }
        if key == "enter" {
            self.commit_active_input(cx);
            cx.notify();
            return;
        }
        if key == "backspace" {
            if let Some(buf) = self.active_input_mut(&target) {
                buf.pop();
            }
            cx.notify();
            return;
        }
        if mods.control && key.eq_ignore_ascii_case("v") {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text() {
                    let single_line = text.replace(['\r', '\n'], "");
                    if let Some(buf) = self.active_input_mut(&target) {
                        buf.push_str(&single_line);
                    }
                    cx.notify();
                }
            }
            return;
        }
        if !mods.control && !mods.alt && !mods.platform {
            if key == "space" {
                if let Some(buf) = self.active_input_mut(&target) {
                    buf.push(' ');
                }
                cx.notify();
            } else if let Some(ch) = event.keystroke.key_char.as_deref() {
                if !ch.is_empty() && ch.chars().all(|c| !c.is_control()) {
                    if let Some(buf) = self.active_input_mut(&target) {
                        buf.push_str(ch);
                    }
                    cx.notify();
                }
            }
        }
    }

    fn restart_explorer_now(&mut self, cx: &mut Context<Self>) {
        let lang = self.config.language;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { elevate::restart_explorer_native() })
                .await;
            let _ = this.update(cx, |app, cx| {
                let t = i18n::strings(lang);
                match res {
                    Ok(_) => app.show_toast(t.toast_explorer_restarted, cx),
                    Err(err) => app.show_error_toast(format!("{}{err}", t.err_apply_failed), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ensure_backups_loaded(&mut self, cx: &mut Context<Self>) {
        if self.backups_loaded || self.backups_loading {
            return;
        }
        self.backups_loading = true;
        let backup_dir = backup::default_backup_dir();
        cx.spawn(async move |this, cx| {
            let (backups, latest_mru) = cx
                .background_executor()
                .spawn(async move {
                    let list = backup::list_backups(&backup_dir).unwrap_or_default();
                    let mru = list
                        .first()
                        .and_then(|entry| backup::restore_backup(&entry.snapshot_dir).ok())
                        .map(|snap| snap.open_with_snapshots)
                        .unwrap_or_default();
                    (list, mru)
                })
                .await;

            let _ = this.update(cx, |state, cx| {
                state.backups = backups;
                openwith_reg::merge_mru_snapshots(&mut state.original_mru_snapshots, &latest_mru);
                state.backups_loaded = true;
                state.backups_loading = false;
                state.mark_config_dirty();
                cx.notify();
            });
        })
        .detach();
    }

    fn ensure_diff_loaded(&mut self) {
        if !self.diff_dirty && self.cached_hkcu_plan.is_some() {
            return;
        }
        self.cached_blocked_plan =
            blocked_reg::plan_blocked_changes(&self.config.items, &self.hkcu_blocked_snapshot);
        self.cached_classic_plan =
            blocked_reg::plan_classic_verb_changes(&self.config.items, &self.classic_verb_snapshot);
        self.cached_shell_new_plan =
            shell_new_reg::plan_shell_new_changes(&self.config.items, &self.shell_new_snapshot);
        let mut hkcu_plan = openwith_reg::plan_open_with_changes_with_snapshots(
            &self.config.open_with_items,
            &self.current_mru_snapshots,
            &self.original_mru_snapshots,
        );
        for action in openwith_reg::plan_open_with_assoc_overrides(&self.config.open_with_items) {
            hkcu_plan.push(PlannedOpenWith {
                id: "ow_assoc_override".to_string(),
                outcome: OpenWithOutcome::Planned(action),
            });
        }
        self.cached_hkcu_plan = Some(hkcu_plan);
        self.diff_dirty = false;
    }

    fn invalidate_diff_cache(&mut self) {
        self.diff_dirty = true;
        if self.active_drawer == ActiveDrawer::Diff {
            self.ensure_diff_loaded();
        }
    }

    fn mark_config_dirty(&mut self) {
        self.invalidate_diff_cache();
    }

    fn perform_rescan(&mut self, cx: &mut Context<Self>) {
        if self.is_loading {
            return;
        }
        self.is_loading = true;
        let rescan_exts = collect_open_with_exts(&self.config.custom_extensions);
        let rescan_exts_sync = rescan_exts.clone();
        let rescan_custom_exts = self.config.custom_extensions.clone();
        cx.spawn(async move |this, cx| {
            let (scan, current_mru, hkcu_blocked, classic_snap, shell_new_snap) = cx
                .background_executor()
                .spawn(async move {
                    let mut s = scanner::scan_all();
                    if !rescan_custom_exts.is_empty() {
                        let extra_items = scanner::scan_custom_ext_shell_items(&rescan_custom_exts);
                        for extra in extra_items {
                            scanner::merge_menu_item(&mut s.main_items, extra);
                        }
                        let extra_ow = scanner::scan_open_with_for_exts(&rescan_custom_exts);
                        scanner::merge_open_with_entries(&mut s.open_with_items, extra_ow);
                    }
                    scanner::probe_dynamic_items_for_scenes(&mut s.main_items, &rescan_custom_exts);
                    let m = capture_mru_for_exts(&rescan_exts);
                    let blocked = blocked_reg::read_hkcu_blocked();
                    let classic = blocked_reg::read_classic_verb_snapshot();
                    let sn = shell_new_reg::read_shell_new_snapshot();
                    (s, m, blocked, classic, sn)
                })
                .await;

            let _ = this.update(cx, |state, cx| {
                state.is_demo_data = scan.is_demo_data;
                state
                    .config
                    .items
                    .retain(|i| !(scanner::is_per_scene_classic_verb(i) && i.scenes.len() > 1));
                for fresh in scan.main_items {
                    let fresh_per_scene = scanner::is_per_scene_classic_verb(&fresh);
                    if let Some(cur) = state.config.items.iter_mut().find(|i| {
                        if !i.raw_key.eq_ignore_ascii_case(&fresh.raw_key) {
                            return false;
                        }
                        if fresh_per_scene && scanner::is_per_scene_classic_verb(i) {
                            i.scenes == fresh.scenes
                        } else {
                            true
                        }
                    }) {
                        cur.in_more_options = fresh.in_more_options;
                        cur.is_dynamic = fresh.is_dynamic;
                        cur.scenes = fresh.scenes.clone();
                        if scanner::lookup_friendly_name(&fresh.raw_key).is_some()
                            || cur.display_zh.eq_ignore_ascii_case(&cur.raw_key)
                        {
                            cur.display_zh = fresh.display_zh.clone();
                            cur.display_en = fresh.display_en.clone();
                        }
                        if cur.probe_clsid.is_none() {
                            cur.probe_clsid = fresh.probe_clsid.clone();
                            cur.probe_kind = fresh.probe_kind.clone();
                        }
                        if fresh.runtime_state.is_some() {
                            cur.runtime_state = fresh.runtime_state;
                        }
                        if !fresh.scene_states.is_empty() {
                            cur.scene_states = fresh.scene_states.clone();
                        }
                        if !fresh.scene_order.is_empty() {
                            cur.scene_order = fresh.scene_order.clone();
                        }
                        if fresh.icon_path.is_some() {
                            cur.icon_path = fresh.icon_path.clone();
                        }
                    }
                    scanner::merge_menu_item(&mut state.config.items, fresh);
                }
                scanner::sync_open_with_entries(
                    &mut state.config.open_with_items,
                    scan.open_with_items,
                    &rescan_exts_sync,
                );
                state
                    .config
                    .items
                    .retain(|i| i.id != "builtin_desktop_new_folder");
                openwith_reg::merge_mru_snapshots(&mut state.original_mru_snapshots, &current_mru);
                state.current_mru_snapshots = current_mru;
                state.hkcu_blocked_snapshot = hkcu_blocked;
                state.classic_verb_snapshot = classic_snap;
                state.shell_new_snapshot = shell_new_snap;
                state.is_loading = false;
                state.mark_config_dirty();
                let msg = i18n::strings(state.config.language).toast_rescanned;
                state.show_toast(msg, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn show_toast_with_duration(
        &mut self,
        msg: impl Into<String>,
        duration: Duration,
        cx: &mut Context<Self>,
    ) {
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let seq = self.toast_seq;
        self.toast = Some(ToastNotice {
            message: msg.into(),
            expires_at: Instant::now() + duration,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(duration).await;
            let _ = this.update(cx, |state, cx| {
                if state.toast_seq == seq {
                    state.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn show_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast_with_duration(msg, Duration::from_millis(2800), cx);
    }

    fn show_error_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast_with_duration(msg, Duration::from_millis(4500), cx);
    }

    fn prune_expired_toast(&mut self) {
        if let Some(toast) = &self.toast {
            if Instant::now() >= toast.expires_at {
                self.toast = None;
            }
        }
    }

    fn perform_save_and_apply(&mut self, cx: &mut Context<Self>) {
        if self.is_applying {
            return;
        }
        let backup_dir = backup::default_backup_dir();
        let original_baseline = self.original_mru_snapshots.clone();
        let config_path = self.config_path.clone();
        let config_snapshot = self.config.clone();
        let lang = self.config.language;
        self.is_applying = true;

        let save_exts = collect_open_with_exts(&self.config.custom_extensions);
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let t = i18n::strings(lang);
                    let hkcu_snap =
                        openwith_reg::capture_hkcu_snapshot(&config_snapshot.open_with_items);
                    let current_mru = capture_mru_for_exts(&save_exts);
                    let mut merged_baseline = original_baseline;
                    openwith_reg::merge_mru_snapshots(&mut merged_baseline, &current_mru);

                    let currently_blocked = blocked_reg::read_hkcu_blocked();
                    let blocked_changes = blocked_reg::plan_blocked_changes(
                        &config_snapshot.items,
                        &currently_blocked,
                    );
                    let classic_before = blocked_reg::read_classic_verb_snapshot();
                    let classic_changes = blocked_reg::plan_classic_verb_changes(
                        &config_snapshot.items,
                        &classic_before,
                    );
                    let shell_new_before = shell_new_reg::read_shell_new_snapshot();
                    let shell_new_changes = shell_new_reg::plan_shell_new_changes(
                        &config_snapshot.items,
                        &shell_new_before,
                    );
                    let ow_plan = openwith_reg::plan_open_with_changes_with_snapshots(
                        &config_snapshot.open_with_items,
                        &current_mru,
                        &merged_baseline,
                    );
                    let mut actions = Vec::new();
                    for planned in ow_plan {
                        if let OpenWithOutcome::Planned(action) = planned.outcome {
                            actions.push(action);
                        }
                    }
                    actions.extend(openwith_reg::plan_open_with_assoc_overrides(
                        &config_snapshot.open_with_items,
                    ));

                    let has_any_change = !blocked_changes.is_empty()
                        || !classic_changes.is_empty()
                        || !shell_new_changes.is_empty()
                        || !actions.is_empty();

                    if has_any_change {
                        let (summary_zh, summary_en) = summarize_backup_changes(
                            &blocked_changes,
                            &classic_changes,
                            &shell_new_changes,
                            actions.len(),
                        );
                        let native_state = capture_native_backup_state(
                            &currently_blocked,
                            &classic_before,
                            &shell_new_before,
                        );
                        if let Err(err) = backup::create_backup_full(
                            &backup_dir,
                            "",
                            &hkcu_snap,
                            &merged_baseline,
                            Some(&native_state),
                            "auto-before-native-save",
                            &summary_zh,
                            &summary_en,
                        ) {
                            return Err(format!("{}{err}", t.err_backup_failed));
                        }
                    }

                    if let Err(err) = blocked_reg::apply_blocked_changes(&blocked_changes) {
                        return Err(format!("{}{err}", t.err_apply_failed));
                    }
                    let post_blocked = blocked_reg::read_hkcu_blocked();
                    let com_overlays_changed =
                        match blocked_reg::sync_hkcu_com_handler_overlays(&post_blocked) {
                            Ok(n) => n,
                            Err(err) => return Err(format!("{}{err}", t.err_apply_failed)),
                        };
                    if let Err(err) = blocked_reg::apply_classic_verb_changes(&classic_changes) {
                        return Err(format!("{}{err}", t.err_apply_failed));
                    }
                    if let Err(err) = shell_new_reg::apply_shell_new_changes(&shell_new_changes) {
                        return Err(format!("{}{err}", t.err_apply_failed));
                    }
                    if let Err(err) = openwith_reg::apply_hkcu_plan(&actions) {
                        return Err(format!("{}{err}", t.err_hkcu_update));
                    }
                    if !actions.is_empty()
                        || !shell_new_changes.is_empty()
                        || com_overlays_changed > 0
                    {
                        scanner::notify_shell_assoc_changed();
                    }

                    let mut config_to_save = config_snapshot;
                    config_to_save.open_with_mru_baselines = merged_baseline.clone();
                    if let Err(err) = config_io::save_config_file(&config_path, &config_to_save) {
                        return Err(format!("{}{err}", t.err_config_save));
                    }

                    let post_classic = blocked_reg::read_classic_verb_snapshot();
                    let post_shell_new = shell_new_reg::read_shell_new_snapshot();
                    let backups = backup::list_backups(&backup_dir).unwrap_or_default();
                    let post_mru = capture_mru_for_exts(&save_exts);
                    Ok((
                        backups,
                        merged_baseline,
                        post_mru,
                        post_blocked,
                        post_classic,
                        post_shell_new,
                    ))
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.is_applying = false;
                let t = i18n::strings(lang);
                match outcome {
                    Ok((
                        backups,
                        merged_baseline,
                        post_mru,
                        post_blocked,
                        post_classic,
                        post_shell_new,
                    )) => {
                        app.backups = backups;
                        app.backups_loaded = true;
                        app.config.open_with_mru_baselines = merged_baseline.clone();
                        app.original_mru_snapshots = merged_baseline;
                        app.current_mru_snapshots = post_mru;
                        app.hkcu_blocked_snapshot = post_blocked;
                        app.classic_verb_snapshot = post_classic;
                        app.shell_new_snapshot = post_shell_new;
                        app.mark_config_dirty();
                        app.show_toast(t.toast_saved_native, cx);
                    }
                    Err(err_msg) => {
                        app.show_error_toast(err_msg, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn surface_bg(&self, palette: ThemePalette) -> gpui::Rgba {
        rgb(palette.bg_surface)
    }

    fn render_header(&self, palette: ThemePalette, cx: &mut Context<Self>) -> impl IntoElement {
        let t = i18n::strings(self.config.language);
        let surface = self.surface_bg(palette);

        let caption_btn_hover = if self.config.theme == ThemeMode::DarkMatte {
            rgba(0xffff_ff18)
        } else {
            rgba(0x0000_0012)
        };

        div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(46.0))
            .pl(px(14.0))
            .bg(surface)
            .border_b_1()
            .border_color(rgb(palette.border))
            .child(
                div()
                    .id("app-logo")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        img("assets/icon.png")
                            .w(px(24.0))
                            .h(px(24.0))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(
                        div()
                            .id("header-version-pill")
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(5.0))
                            .text_size(px(11.0))
                            .text_color(rgb(palette.text_muted))
                            .hover(|s| s.bg(rgb(palette.bg_surface_hover)))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_drawer = ActiveDrawer::Settings;
                                cx.notify();
                            }))
                            .child(format!("v{}", updater::CURRENT_VERSION)),
                    )
                    .when_some(
                        match &self.update_state {
                            UpdateCheckState::Available(info)
                            | UpdateCheckState::UpdateFailed { info, .. } => {
                                Some(if self.config.language == Language::ZhCn {
                                    format!("新版本 v{}", info.latest_version)
                                } else {
                                    format!("Update v{}", info.latest_version)
                                })
                            }
                            UpdateCheckState::Updating { percent, stage, .. } => {
                                Some(match stage {
                                    updater::UpdateStage::Downloading => match percent {
                                        Some(p) if self.config.language == Language::ZhCn => {
                                            format!("下载中 {p}%")
                                        }
                                        Some(p) => format!("Downloading {p}%"),
                                        None if self.config.language == Language::ZhCn => {
                                            "下载中…".to_string()
                                        }
                                        None => "Downloading…".to_string(),
                                    },
                                    updater::UpdateStage::Verifying => {
                                        if self.config.language == Language::ZhCn {
                                            "校验中…".to_string()
                                        } else {
                                            "Verifying…".to_string()
                                        }
                                    }
                                    updater::UpdateStage::Installing => {
                                        if self.config.language == Language::ZhCn {
                                            "正在更新…".to_string()
                                        } else {
                                            "Updating…".to_string()
                                        }
                                    }
                                })
                            }
                            _ => None,
                        },
                        |row, badge| {
                            row.child(
                                div()
                                    .id("header-update-pill")
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(99.0))
                                    .bg(rgba((palette.accent << 8) | 0x22))
                                    .border_1()
                                    .border_color(rgba((palette.accent << 8) | 0x66))
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(palette.accent))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_drawer = ActiveDrawer::Update;
                                        cx.notify();
                                    }))
                                    .child(badge),
                            )
                        },
                    )
                    .when(self.is_demo_data, |row| {
                        row.child(
                            div()
                                .px(px(6.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(rgb(palette.border))
                                .text_size(px(11.0))
                                .text_color(rgb(palette.text_muted))
                                .child(t.demo_badge),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w(px(24.0))
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .pr(px(10.0))
                    .child(self.header_button(
                        "btn-rescan",
                        t.btn_rescan,
                        false,
                        palette,
                        cx.listener(|this, _, _, cx| {
                            this.perform_rescan(cx);
                            cx.notify();
                        }),
                    ))
                    .child(self.header_button(
                        "btn-diff",
                        t.btn_preview_diff,
                        self.active_drawer == ActiveDrawer::Diff,
                        palette,
                        cx.listener(|this, _, _, cx| {
                            this.active_drawer = if this.active_drawer == ActiveDrawer::Diff {
                                ActiveDrawer::None
                            } else {
                                this.ensure_diff_loaded();
                                ActiveDrawer::Diff
                            };
                            cx.notify();
                        }),
                    ))
                    .child(self.header_button(
                        "btn-backups",
                        t.btn_backups,
                        self.active_drawer == ActiveDrawer::Backups,
                        palette,
                        cx.listener(|this, _, _, cx| {
                            this.pending_backup_delete = None;
                            this.active_drawer = if this.active_drawer == ActiveDrawer::Backups {
                                ActiveDrawer::None
                            } else {
                                this.ensure_backups_loaded(cx);
                                ActiveDrawer::Backups
                            };
                            cx.notify();
                        }),
                    ))
                    .child(self.header_button(
                        "btn-settings",
                        t.btn_settings,
                        self.active_drawer == ActiveDrawer::Settings,
                        palette,
                        cx.listener(|this, _, _, cx| {
                            this.active_drawer = if this.active_drawer == ActiveDrawer::Settings {
                                ActiveDrawer::None
                            } else {
                                ActiveDrawer::Settings
                            };
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .id("btn-save-apply")
                            .w(px(108.0))
                            .h(px(28.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .bg(rgb(palette.accent))
                            .text_color(rgb(palette.on_accent))
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.perform_save_and_apply(cx);
                                cx.notify();
                            }))
                            .child(if self.is_applying {
                                t.btn_applying
                            } else {
                                t.btn_save_apply
                            }),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .h_full()
                    .child(div().w(px(1.0)).h(px(18.0)).bg(rgb(palette.border)))
                    .child(
                        div()
                            .id("win-min")
                            .w(px(46.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(palette.text_primary))
                            .cursor_pointer()
                            .hover(move |s| s.bg(caption_btn_hover))
                            .window_control_area(WindowControlArea::Min)
                            .on_click(|_, window, _| {
                                window.minimize_window();
                            })
                            .child(
                                svg()
                                    .path("assets/win-min.svg")
                                    .size(px(12.0))
                                    .flex_none()
                                    .text_color(rgb(palette.text_primary)),
                            ),
                    )
                    .child(
                        div()
                            .id("win-max")
                            .w(px(46.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(palette.text_primary))
                            .cursor_pointer()
                            .hover(move |s| s.bg(caption_btn_hover))
                            .window_control_area(WindowControlArea::Max)
                            .on_click(|_, window, _| {
                                window.zoom_window();
                            })
                            .child(
                                svg()
                                    .path("assets/win-max.svg")
                                    .size(px(12.0))
                                    .flex_none()
                                    .text_color(rgb(palette.text_primary)),
                            ),
                    )
                    .child(
                        div()
                            .id("win-close")
                            .w(px(46.0))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(palette.text_primary))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x00e8_1123)).text_color(rgb(0x00ff_ffff)))
                            .window_control_area(WindowControlArea::Close)
                            .on_click(|_, window, _| {
                                window.remove_window();
                            })
                            .child(
                                svg()
                                    .path("assets/win-close.svg")
                                    .size(px(12.0))
                                    .flex_none()
                                    .text_color(rgb(palette.text_primary)),
                            ),
                    ),
            )
    }

    fn header_button(
        &self,
        id: &'static str,
        label: &'static str,
        active: bool,
        palette: ThemePalette,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let hover_bg = if self.config.theme == ThemeMode::DarkMatte {
            rgba(0xffff_ff14)
        } else {
            rgba(0x0000_000f)
        };
        let active_bg = if self.config.theme == ThemeMode::DarkMatte {
            rgba(0x8ab4_f824)
        } else {
            rgba(0x1a73_e818)
        };
        div()
            .id(id)
            .h(px(28.0))
            .px(px(10.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(if active { active_bg } else { rgba(0x0000_0000) })
            .hover(move |s| s.bg(if active { active_bg } else { hover_bg }))
            .text_size(px(13.0))
            .when(active, |el| el.font_weight(gpui::FontWeight::MEDIUM))
            .text_color(if active {
                rgb(palette.accent)
            } else {
                rgb(palette.text_primary)
            })
            .cursor_pointer()
            .on_click(on_click)
            .child(label)
    }

    fn cell_group(&self, palette: ThemePalette) -> gpui::Div {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(px(10.0))
            .bg(rgb(palette.bg_surface))
            .border_1()
            .border_color(rgb(palette.border))
            .overflow_hidden()
    }

    fn cell_row(&self, palette: ThemePalette, has_divider: bool) -> gpui::Div {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .px(px(14.0))
            .py(px(11.0))
            .when(has_divider, |el| {
                el.border_b_1().border_color(rgb(palette.border))
            })
    }

    fn render_controls_bar(
        &self,
        palette: ThemePalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = i18n::strings(self.config.language);
        let mut scenes: Vec<(SceneFilter, String)> = vec![
            (SceneFilter::Desktop, t.scene_desktop.to_string()),
            (SceneFilter::Dir, t.scene_dir.to_string()),
            (SceneFilter::File, t.scene_file.to_string()),
            (SceneFilter::Image, t.scene_image.to_string()),
        ];
        for ext in &self.config.custom_extensions {
            let trimmed = ext.trim().trim_start_matches('.').to_ascii_lowercase();
            if !trimmed.is_empty() {
                scenes.push((
                    SceneFilter::CustomExt(trimmed.clone()),
                    format!(".{trimmed}"),
                ));
            }
        }

        let tab_hover_bg = if self.config.theme == ThemeMode::DarkMatte {
            rgba(0xffff_ff0d)
        } else {
            rgba(0x0000_0008)
        };
        let search_bg = if self.config.theme == ThemeMode::DarkMatte {
            rgba(0xffff_ff0d)
        } else {
            rgb(0xffff_ffff)
        };

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .px(px(28.0))
            .py(px(8.0))
            .bg(rgb(palette.bg_surface))
            .border_b_1()
            .border_color(rgb(palette.border))
            // Borderless underline scene tabs (+ remove/add custom extensions)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .children(scenes.into_iter().enumerate().map(|(idx, (scene, label))| {
                        let is_active = self.active_scene == scene;
                        let scene_clone = scene.clone();
                        let custom_ext_opt = match &scene {
                            SceneFilter::CustomExt(ext) => Some(ext.clone()),
                            _ => None,
                        };
                        let mut tab = div()
                            .id(SharedString::from(format!("scene-tab-{idx}")))
                            .h(px(32.0))
                            .px(px(10.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .rounded_t(px(6.0))
                            .border_b_2()
                            .border_color(if is_active {
                                rgba((palette.accent << 8) | 0xff)
                            } else {
                                rgba(0x0000_0000)
                            })
                            .hover(move |s| s.bg(tab_hover_bg))
                            .text_size(px(13.0))
                            .when(is_active, |el| el.font_weight(gpui::FontWeight::MEDIUM))
                            .text_color(if is_active {
                                rgb(palette.text_primary)
                            } else {
                                rgb(palette.text_muted)
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_scene = scene_clone.clone();
                                this.preview_more_options = false;
                                cx.notify();
                            }))
                            .child(label);
                        if let Some(ext_del) = custom_ext_opt {
                            tab = tab.child(
                                div()
                                    .id(SharedString::from(format!("ext-del-{idx}")))
                                    .text_size(px(11.0))
                                    .text_color(rgb(palette.text_muted))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.config.custom_extensions.retain(|e| {
                                                !e.trim()
                                                    .trim_start_matches('.')
                                                    .eq_ignore_ascii_case(&ext_del)
                                            });
                                            if matches!(
                                                &this.active_scene,
                                                SceneFilter::CustomExt(cur)
                                                    if cur.eq_ignore_ascii_case(&ext_del)
                                            ) {
                                                this.active_scene = SceneFilter::File;
                                            }
                                            this.mark_config_dirty();
                                            cx.stop_propagation();
                                            cx.notify();
                                        }),
                                    )
                                    .child("×"),
                            );
                        }
                        tab
                    }))
                    .child(if self.active_input == Some(InputTarget::AddCustomExt) {
                        div()
                            .id("ext-input-box")
                            .h(px(26.0))
                            .w(px(78.0))
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(rgb(palette.accent))
                            .text_size(px(12.0))
                            .text_color(if self.input_buf.is_empty() {
                                rgb(palette.text_muted)
                            } else {
                                rgb(palette.text_primary)
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(if self.input_buf.is_empty() {
                                t.placeholder_ext.to_string()
                            } else {
                                format!("{}|", self.input_buf)
                            })
                    } else {
                        div()
                            .id("btn-add-ext")
                            .w(px(26.0))
                            .h(px(26.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .hover(move |s| s.bg(tab_hover_bg))
                            .text_size(px(15.0))
                            .text_color(rgb(palette.text_muted))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    this.active_input = Some(InputTarget::AddCustomExt);
                                    this.input_buf.clear();
                                    window.focus(&this.focus_handle, cx);
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                            .child("+")
                    }),
            )
            // Right: clean search pill with leading outline icon
            .child({
                let is_search_focused = self.active_input == Some(InputTarget::Search);
                div()
                    .id("search-box")
                    .w(px(210.0))
                    .h(px(30.0))
                    .px(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .rounded(px(8.0))
                    .bg(search_bg)
                    .border_1()
                    .border_color(if is_search_focused {
                        rgb(palette.accent)
                    } else {
                        rgb(palette.border)
                    })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.active_input = Some(InputTarget::Search);
                            window.focus(&this.focus_handle, cx);
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .child(
                        svg()
                            .path("assets/ic-search.svg")
                            .size(px(13.0))
                            .flex_none()
                            .text_color(rgb(palette.text_muted)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_size(px(12.5))
                            .text_color(if self.search_query.is_empty() {
                                rgb(palette.text_muted)
                            } else {
                                rgb(palette.text_primary)
                            })
                            .child(if self.search_query.is_empty() && !is_search_focused {
                                t.search_placeholder.to_string()
                            } else if is_search_focused {
                                format!("{}|", self.search_query)
                            } else {
                                self.search_query.clone()
                            }),
                    )
                    .when(!self.search_query.is_empty(), |el| {
                        el.child(
                            div()
                                .id("search-clear")
                                .flex_none()
                                .text_size(px(13.0))
                                .text_color(rgb(palette.text_muted))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.search_query.clear();
                                        cx.stop_propagation();
                                        cx.notify();
                                    }),
                                )
                                .child("×"),
                        )
                    })
            })
    }

    fn render_menu_studio(
        &self,
        palette: ThemePalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = i18n::strings(self.config.language);
        let is_dark = self.config.theme == ThemeMode::DarkMatte;

        let view = studio_view::build_studio_view(
            &self.config.items,
            &self.active_scene,
            self.preview_more_options,
            &self.search_query,
            &self.classic_verb_snapshot,
        );
        let shown_primary = view.shown_primary;
        let shown_classic = view.shown_classic;
        let dynamic_items = view.dynamic_items;
        let hidden_items = view.hidden_items;
        let system_hidden_items = view.system_hidden_items;

        let filtered_ow: Vec<_> = scanner::filter_open_with_by_scene(
            &self.config.open_with_items,
            &self.active_scene,
            StatusFilter::All,
            &self.search_query,
        )
        .into_iter()
        .cloned()
        .collect();

        // Group filtered OpenWith entries by extension for compact per-format switching.
        let mut ow_ext_counts: std::collections::BTreeMap<String, (usize, usize)> =
            std::collections::BTreeMap::new();
        for entry in &filtered_ow {
            let ext_key = entry.extension.trim().to_ascii_lowercase();
            let slot = ow_ext_counts.entry(ext_key).or_insert((0, 0));
            slot.1 += 1;
            if entry.visibility != MenuVisibility::Hide {
                slot.0 += 1;
            }
        }
        let ow_ext_groups: Vec<(String, usize, usize)> = ow_ext_counts
            .into_iter()
            .map(|(ext, (shown, total))| (ext, shown, total))
            .collect();
        let ow_is_multi_ext = !matches!(self.active_scene, SceneFilter::CustomExt(_))
            && ow_ext_groups.len() > 1
            && self.search_query.trim().is_empty();
        let ow_active_ext: Option<String> = if ow_is_multi_ext {
            self.open_with_selected_ext
                .as_ref()
                .filter(|sel| ow_ext_groups.iter().any(|(e, _, _)| e == *sel))
                .cloned()
                .or_else(|| {
                    let preferred: &[&str] = match self.active_scene {
                        SceneFilter::Image => &[".jpg", ".png", ".jpeg", ".webp"],
                        _ => &[".docx", ".pdf", ".txt", ".xlsx", ".zip"],
                    };
                    preferred
                        .iter()
                        .find(|&&p| ow_ext_groups.iter().any(|(e, _, _)| e == p))
                        .map(|&p| p.to_string())
                })
                .or_else(|| ow_ext_groups.first().map(|(e, _, _)| e.clone()))
        } else {
            None
        };

        // Refined Studio Colors (Arke / Win11 aesthetic)
        let canvas_bg = if is_dark {
            rgb(0x0011_1214)
        } else {
            rgb(0x00f4_f5f7)
        };
        let menu_card_bg = if is_dark {
            rgb(0x001f_2023)
        } else {
            rgb(0x00ff_ffff)
        };
        let side_panel_bg = if is_dark {
            rgb(0x0018_191b)
        } else {
            rgb(0x00fa_fbfc)
        };
        let card_border = if is_dark {
            rgb(0x002e_3033)
        } else {
            rgb(0x00e5_e7eb)
        };
        let hover_bg = if is_dark {
            rgba(0xffff_ff0e)
        } else {
            rgba(0x0000_0007)
        };
        let divider_col = if is_dark {
            rgb(0x002d_2f33)
        } else {
            rgb(0x00ec_eff2)
        };
        let sub_bg = if is_dark {
            rgba(0x0000_0024)
        } else {
            rgb(0x00f4_f6f8)
        };

        let active_list = if self.preview_more_options {
            &shown_classic
        } else {
            &shown_primary
        };

        // ─── LEFT CARD: Authentic Floating Windows 11 Context Menu ───
        let mut menu_card = div()
            .w(px(368.0))
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(14.0))
            .bg(menu_card_bg)
            .border_1()
            .border_color(card_border)
            .shadow_lg()
            .overflow_hidden();

        if self.preview_more_options {
            menu_card = menu_card.child(
                div()
                    .id("studio-back-primary")
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(16.0))
                    .py(px(11.0))
                    .border_b_1()
                    .border_color(divider_col)
                    .hover(move |s| s.bg(hover_bg))
                    .text_size(px(13.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(rgb(palette.accent))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.preview_more_options = false;
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .child("←")
                    .child(t.preview_back),
            );
        } else if self.active_scene != SceneFilter::Desktop {
            // Reference-style vertical icon + label top quick-action strip (read-only preview)
            let mut strip_items: Vec<(&'static str, &'static str)> = vec![
                (
                    "assets/ic-cut.svg",
                    i18n::toolbar_action_label(self.config.language, ToolbarAction::Cut),
                ),
                (
                    "assets/ic-copy.svg",
                    i18n::toolbar_action_label(self.config.language, ToolbarAction::Copy),
                ),
                (
                    "assets/ic-edit.svg",
                    i18n::toolbar_action_label(self.config.language, ToolbarAction::Rename),
                ),
            ];
            let share_hidden = self.config.items.iter().any(|i| {
                (i.raw_key.eq_ignore_ascii_case("modernsharing")
                    || i.probe_clsid.as_deref().is_some_and(|c| {
                        c.eq_ignore_ascii_case("{E2BF9676-5F8F-435C-97EB-11607A5BEDF7}")
                    }))
                    && i.visibility == MenuVisibility::Hide
            });
            if !matches!(self.active_scene, SceneFilter::Dir) && !share_hidden {
                strip_items.push((
                    "assets/ic-share.svg",
                    i18n::toolbar_action_label(self.config.language, ToolbarAction::Share),
                ));
            }
            strip_items.push((
                "assets/ic-trash.svg",
                i18n::toolbar_action_label(self.config.language, ToolbarAction::Delete),
            ));
            let mut strip = div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .px(px(12.0))
                .py(px(10.0))
                .border_b_1()
                .border_color(divider_col);
            for (icon_path, lbl) in strip_items {
                strip = strip.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(5.0))
                        .py(px(4.0))
                        .rounded(px(8.0))
                        .child(
                            svg()
                                .path(icon_path)
                                .size(px(17.0))
                                .flex_none()
                                .text_color(rgb(palette.text_primary)),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(palette.text_muted))
                                .child(lbl),
                        ),
                );
            }
            menu_card = menu_card.child(strip);
        }

        let mut items_box = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .p(px(6.0))
            .gap(px(1.0));

        if active_list.is_empty() {
            items_box = items_box.child(
                div()
                    .px(px(14.0))
                    .py(px(28.0))
                    .flex()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(rgb(palette.text_muted))
                    .child(if self.is_loading {
                        t.loading
                    } else {
                        t.empty_results
                    }),
            );
        } else {
            let mut prev_tier: Option<u8> = None;
            for item in active_list {
                let tier = if self.preview_more_options {
                    studio_view::classic_sort_key(item, &self.active_scene).0
                } else {
                    scanner::win_menu_sort_key(item, &self.active_scene).0
                };
                if let Some(pt) = prev_tier {
                    if tier != pt {
                        items_box = items_box
                            .child(div().mx(px(10.0)).my(px(4.0)).h(px(1.0)).bg(divider_col));
                    }
                }
                prev_tier = Some(tier);

                let item_id = item.id.clone();
                let key_low = item.raw_key.trim().to_ascii_lowercase();
                let title = scanner::friendly_menu_display_name(item, self.config.language);
                let is_bandizip_folder = matches!(self.active_scene, SceneFilter::Desktop)
                    && matches!(
                        key_low.as_str(),
                        "bandizipshellmenu" | "bandizipshellextension"
                    );
                let has_builtin_sub = scanner::has_builtin_preview_submenu(&item.raw_key);
                let has_children = !item.children.is_empty();
                let has_ow_sub = matches!(key_low.as_str(), "file_open_with" | "open with")
                    && !filtered_ow.is_empty();
                let has_sub = has_children || has_builtin_sub || has_ow_sub;
                let is_sub_open = has_sub && self.preview_expanded_submenus.contains(&item.id);
                let can_hide = studio_view::can_hide_in_active_view(
                    item,
                    &self.active_scene,
                    self.preview_more_options,
                    &self.classic_verb_snapshot,
                );
                let shortcut_hint = match key_low.as_str() {
                    "undo" => Some("Ctrl+Z"),
                    "dir_open" | "file_open" => Some("Enter"),
                    "copy_as_path" | "copyaspath" | "file_copy_as_path" => Some("Ctrl+Shift+C"),
                    "dir_properties" | "file_properties" | "properties" => Some("Alt+Enter"),
                    _ => None,
                };
                let shown_children: Vec<_> = item
                    .children
                    .iter()
                    .filter(|c| c.visibility == MenuVisibility::Show)
                    .cloned()
                    .collect();

                let btn_hover_bg = if is_dark {
                    rgba(0xffff_ff18)
                } else {
                    rgba(0x0000_0010)
                };
                let click_id = item_id.clone();
                let hide_btn_id = item_id.clone();
                let icon_fallback = if can_hide || has_sub {
                    rgb(palette.text_primary)
                } else {
                    rgb(palette.text_muted)
                };
                let row = div()
                    .id(SharedString::from(format!("studio-item-{item_id}")))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .when(has_sub, |el| {
                        el.hover(move |s| s.bg(hover_bg))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if !this.preview_expanded_submenus.insert(click_id.clone()) {
                                        this.preview_expanded_submenus.remove(&click_id);
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap(px(11.0))
                            .overflow_hidden()
                            .child(render_menu_icon(item, icon_fallback, is_dark))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_size(px(13.5))
                                    .text_color(rgb(palette.text_primary))
                                    .child(title),
                            )
                            .when(is_bandizip_folder, |r| {
                                r.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(11.0))
                                        .text_color(rgb(palette.text_muted))
                                        .child(t.bandizip_new_folder_hint),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when_some(shortcut_hint, |r, hint| {
                                r.child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgb(palette.text_muted))
                                        .child(hint),
                                )
                            })
                            .when(has_children, |r| {
                                let total_children = item.children.len();
                                let shown_count = shown_children.len();
                                let label = if shown_count < total_children {
                                    format!("{shown_count}/{total_children}")
                                } else {
                                    format!("{shown_count}")
                                };
                                r.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(rgb(palette.text_muted))
                                        .child(label),
                                )
                            })
                            .when(has_ow_sub, |r| {
                                let label = if ow_is_multi_ext {
                                    let n = ow_ext_groups.len();
                                    if self.config.language == Language::ZhCn {
                                        format!("{n} 种格式")
                                    } else {
                                        format!("{n} types")
                                    }
                                } else {
                                    let total_ow = filtered_ow.len();
                                    let shown_ow = filtered_ow
                                        .iter()
                                        .filter(|e| e.visibility != MenuVisibility::Hide)
                                        .count();
                                    if shown_ow < total_ow {
                                        format!("{shown_ow}/{total_ow}")
                                    } else {
                                        format!("{shown_ow}")
                                    }
                                };
                                r.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(rgb(palette.text_muted))
                                        .child(label),
                                )
                            })
                            .when(has_sub, |r| {
                                r.child(
                                    svg()
                                        .path("assets/ic-chevron-right.svg")
                                        .size(px(14.0))
                                        .flex_none()
                                        .text_color(rgb(palette.text_muted)),
                                )
                            })
                            .when_some(
                                can_hide
                                    .then(|| {
                                        let shared = studio_view::shared_clsid_scenes(item);
                                        if shared.is_empty() {
                                            None
                                        } else {
                                            Some(if self.config.language == Language::ZhCn {
                                                format!("{}场景同步", shared.len())
                                            } else {
                                                format!("{} scenes", shared.len())
                                            })
                                        }
                                    })
                                    .flatten(),
                                |r, badge| {
                                    r.child(
                                        div()
                                            .flex_none()
                                            .px(px(5.0))
                                            .py(px(1.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(palette.bg_surface_hover))
                                            .text_size(px(10.0))
                                            .text_color(rgb(palette.text_muted))
                                            .child(badge),
                                    )
                                },
                            )
                            .when(can_hide, |r| {
                                r.child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "studio-hide-{hide_btn_id}"
                                        )))
                                        .w(px(28.0))
                                        .h(px(28.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(card_border)
                                        .hover(move |s| s.bg(btn_hover_bg))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                let mut notice: Option<String> = None;
                                                let lang = this.config.language;
                                                let cur_scene = this.active_scene.clone();
                                                if let Some(it) = this
                                                    .config
                                                    .items
                                                    .iter_mut()
                                                    .find(|i| i.id == hide_btn_id)
                                                {
                                                    it.visibility = MenuVisibility::Hide;
                                                    let name = scanner::friendly_menu_display_name(
                                                        it, lang,
                                                    );
                                                    notice = Some(format_visibility_scope_toast(
                                                        it, &name, true, &cur_scene, lang,
                                                    ));
                                                    this.mark_config_dirty();
                                                }
                                                if let Some(msg) = notice {
                                                    this.show_toast(msg, cx);
                                                }
                                                cx.stop_propagation();
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            svg()
                                                .path("assets/ic-eye-off.svg")
                                                .size(px(14.0))
                                                .flex_none()
                                                .text_color(rgb(palette.text_muted)),
                                        ),
                                )
                            })
                            .when(!has_sub && !can_hide, |r| {
                                r.child(
                                    div()
                                        .w(px(28.0))
                                        .h(px(28.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("assets/ic-lock.svg")
                                                .size(px(12.5))
                                                .flex_none()
                                                .text_color(rgb(palette.text_muted))
                                                .opacity(0.32),
                                        ),
                                )
                            }),
                    );

                items_box = items_box.child(row);

                if is_sub_open {
                    let mut sub_box = div()
                        .w_full()
                        .min_w_0()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .px(px(28.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(sub_bg);
                    if has_ow_sub {
                        if ow_is_multi_ext {
                            let mut chip_bar = div()
                                .w_full()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(5.0))
                                .pb(px(7.0))
                                .mb(px(3.0))
                                .border_b_1()
                                .border_color(divider_col);
                            for (ext, shown, total) in &ow_ext_groups {
                                let is_sel = ow_active_ext.as_deref() == Some(ext.as_str());
                                let chip_ext = ext.clone();
                                let has_hidden = shown < total;
                                let count_txt = if has_hidden {
                                    format!("{shown}/{total}")
                                } else {
                                    format!("{total}")
                                };
                                let chip_bg = if is_sel {
                                    rgba((palette.accent << 8) | 0x1a)
                                } else {
                                    rgba(0x0000_0000)
                                };
                                let chip_border = if is_sel {
                                    rgba((palette.accent << 8) | 0x66)
                                } else {
                                    card_border
                                };
                                chip_bar = chip_bar.child(
                                    div()
                                        .id(SharedString::from(format!("studio-ow-ext-chip-{ext}")))
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded(px(6.0))
                                        .bg(chip_bg)
                                        .border_1()
                                        .border_color(chip_border)
                                        .hover(move |s| s.bg(btn_hover_bg))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.open_with_selected_ext =
                                                    Some(chip_ext.clone());
                                                cx.stop_propagation();
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .font_weight(if is_sel {
                                                    gpui::FontWeight::SEMIBOLD
                                                } else {
                                                    gpui::FontWeight::NORMAL
                                                })
                                                .text_color(if is_sel {
                                                    rgb(palette.accent)
                                                } else {
                                                    rgb(palette.text_primary)
                                                })
                                                .child(ext.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(if has_hidden || is_sel {
                                                    rgb(palette.accent)
                                                } else {
                                                    rgb(palette.text_muted)
                                                })
                                                .child(count_txt),
                                        ),
                                );
                            }
                            sub_box = sub_box.child(chip_bar);
                        }

                        let show_ext_badge = !ow_is_multi_ext
                            && !matches!(self.active_scene, SceneFilter::CustomExt(_))
                            && ow_ext_groups.len() > 1;
                        let mut ordered_ow: Vec<_> = filtered_ow
                            .iter()
                            .filter(|e| {
                                ow_active_ext
                                    .as_deref()
                                    .is_none_or(|sel| e.extension.eq_ignore_ascii_case(sel))
                            })
                            .cloned()
                            .collect();
                        ordered_ow.sort_by_key(|e| {
                            (
                                e.visibility == MenuVisibility::Hide,
                                e.extension.to_ascii_lowercase(),
                                scanner::friendly_open_with_display_name(e, self.config.language)
                                    .to_ascii_lowercase(),
                            )
                        });
                        for entry in ordered_ow {
                            let oid = entry.id.clone();
                            let name = scanner::friendly_open_with_display_name(
                                &entry,
                                self.config.language,
                            );
                            let mut probe = entry.clone();
                            probe.visibility = MenuVisibility::Hide;
                            let is_prot = matches!(
                                openwith_reg::evaluate_entry(&probe),
                                OpenWithOutcome::Protected(_)
                            );
                            let is_hidden = entry.visibility == MenuVisibility::Hide;
                            sub_box = sub_box.child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .py(px(3.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_1()
                                            .min_w_0()
                                            .items_center()
                                            .gap(px(7.0))
                                            .overflow_hidden()
                                            .child(render_open_with_icon(
                                                &entry,
                                                if is_hidden {
                                                    rgb(palette.text_muted)
                                                } else {
                                                    rgb(palette.text_primary)
                                                },
                                            ))
                                            .when(show_ext_badge, |r| {
                                                r.child(
                                                    div()
                                                        .flex_none()
                                                        .text_size(px(10.5))
                                                        .text_color(rgb(palette.text_muted))
                                                        .child(entry.extension.clone()),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_size(px(12.5))
                                                    .text_color(if is_hidden {
                                                        rgb(palette.text_muted)
                                                    } else {
                                                        rgb(palette.text_primary)
                                                    })
                                                    .child(name),
                                            ),
                                    )
                                    .child(if is_prot {
                                        div()
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .flex_none()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                svg()
                                                    .path("assets/ic-lock.svg")
                                                    .size(px(12.5))
                                                    .flex_none()
                                                    .text_color(rgb(palette.danger)),
                                            )
                                            .into_any_element()
                                    } else {
                                        div()
                                            .id(SharedString::from(format!(
                                                "studio-ow-inline-btn-{oid}"
                                            )))
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .flex_none()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(6.0))
                                            .border_1()
                                            .border_color(if is_hidden {
                                                rgba((palette.accent << 8) | 0x44)
                                            } else {
                                                card_border
                                            })
                                            .hover(move |s| s.bg(btn_hover_bg))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.toggle_open_with_visibility(&oid);
                                                    cx.stop_propagation();
                                                    cx.notify();
                                                }),
                                            )
                                            .child(if is_hidden {
                                                svg()
                                                    .path("assets/ic-eye.svg")
                                                    .size(px(13.5))
                                                    .flex_none()
                                                    .text_color(rgb(palette.accent))
                                            } else {
                                                svg()
                                                    .path("assets/ic-eye-off.svg")
                                                    .size(px(13.5))
                                                    .flex_none()
                                                    .text_color(rgb(palette.text_muted))
                                            })
                                            .into_any_element()
                                    }),
                            );
                        }
                    } else if has_children {
                        if item.children.is_empty() {
                            sub_box = sub_box.child(
                                div()
                                    .py(px(4.0))
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.text_muted))
                                    .child(t.empty_results),
                            );
                        } else {
                            let is_new_menu = key_low == "new";
                            let mut ordered_children = item.children.clone();
                            ordered_children.sort_by_key(|c| c.visibility == MenuVisibility::Hide);
                            for child in ordered_children {
                                let c_title = match self.config.language {
                                    Language::ZhCn => child.display_zh.clone(),
                                    Language::EnUs => child.display_en.clone(),
                                };
                                let c_hidden = child.visibility == MenuVisibility::Hide;
                                let cid = child.id.clone();
                                let pid = item_id.clone();
                                let can_toggle_child = is_new_menu
                                    && shell_new_reg::ext_from_child_raw_key(&child.raw_key)
                                        .is_some_and(|ext| {
                                            shell_new_reg::can_toggle_ext(
                                                &self.shell_new_snapshot,
                                                &ext,
                                            )
                                        });
                                sub_box = sub_box.child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .py(px(3.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_size(px(12.5))
                                                .text_color(if c_hidden {
                                                    rgb(palette.text_muted)
                                                } else {
                                                    rgb(palette.text_primary)
                                                })
                                                .child(c_title),
                                        )
                                        .when(can_toggle_child, |r| {
                                            r.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "studio-child-btn-{cid}"
                                                    )))
                                                    .w(px(26.0))
                                                    .h(px(26.0))
                                                    .flex_none()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded(px(6.0))
                                                    .border_1()
                                                    .border_color(if c_hidden {
                                                        rgba((palette.accent << 8) | 0x44)
                                                    } else {
                                                        card_border
                                                    })
                                                    .hover(move |s| s.bg(btn_hover_bg))
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            if let Some(parent) = this
                                                                .config
                                                                .items
                                                                .iter_mut()
                                                                .find(|i| i.id == pid)
                                                            {
                                                                if let Some(ch) = parent
                                                                    .children
                                                                    .iter_mut()
                                                                    .find(|c| c.id == cid)
                                                                {
                                                                    ch.visibility = if ch.visibility
                                                                        == MenuVisibility::Hide
                                                                    {
                                                                        MenuVisibility::Show
                                                                    } else {
                                                                        MenuVisibility::Hide
                                                                    };
                                                                    this.mark_config_dirty();
                                                                }
                                                            }
                                                            cx.stop_propagation();
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child(if c_hidden {
                                                        svg()
                                                            .path("assets/ic-eye.svg")
                                                            .size(px(13.5))
                                                            .flex_none()
                                                            .text_color(rgb(palette.accent))
                                                    } else {
                                                        svg()
                                                            .path("assets/ic-eye-off.svg")
                                                            .size(px(13.5))
                                                            .flex_none()
                                                            .text_color(rgb(palette.text_muted))
                                                    }),
                                            )
                                        }),
                                );
                            }
                        }
                    } else {
                        for label in scanner::builtin_preview_submenu_items(
                            &item.raw_key,
                            self.config.language,
                        ) {
                            sub_box = sub_box.child(
                                div()
                                    .w_full()
                                    .py(px(4.0))
                                    .text_size(px(12.5))
                                    .text_color(rgb(palette.text_muted))
                                    .child(*label),
                            );
                        }
                    }
                    items_box = items_box.child(sub_box);
                }
            }
        }
        menu_card = menu_card.child(items_box);

        if !self.preview_more_options && !shown_classic.is_empty() {
            menu_card = menu_card.child(
                div()
                    .id("studio-open-more")
                    .w_full()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(18.0))
                    .py(px(11.0))
                    .border_t_1()
                    .border_color(divider_col)
                    .hover(move |s| s.bg(hover_bg))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.preview_more_options = true;
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(11.0))
                            .child(
                                svg()
                                    .path("assets/ic-more.svg")
                                    .size(px(16.0))
                                    .flex_none()
                                    .text_color(rgb(palette.text_primary)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .text_color(rgb(palette.text_primary))
                                    .child(t.badge_more_options),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(palette.text_muted))
                                    .child(format!("{}", shown_classic.len())),
                            )
                            .child(
                                svg()
                                    .path("assets/ic-chevron-right.svg")
                                    .size(px(14.0))
                                    .flex_none()
                                    .text_color(rgb(palette.text_muted)),
                            ),
                    ),
            );
        }

        // ─── RIGHT COLUMN: Calm "Hidden items" panel + Dynamic + OpenWith ───
        let mut right_col = div()
            .flex_1()
            .min_w(px(280.0))
            .max_w(px(460.0))
            .flex()
            .flex_col()
            .gap(px(16.0));

        // 1. Always-visible "不显示的项目" card matching the reference aesthetic
        let mut hidden_card = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(14.0))
            .bg(side_panel_bg)
            .border_1()
            .border_color(card_border)
            .p(px(16.0))
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(6.0))
                    .pb(px(4.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.text_primary))
                            .child(t.hidden_panel_title),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgb(palette.text_muted))
                            .child(format!("{}", hidden_items.len())),
                    ),
            );

        if hidden_items.is_empty() {
            hidden_card = hidden_card.child(
                div()
                    .px(px(6.0))
                    .py(px(16.0))
                    .text_size(px(12.5))
                    .text_color(rgb(palette.text_muted))
                    .child(t.hidden_empty_hint),
            );
        } else {
            let btn_hover_bg = if is_dark {
                rgba(0xffff_ff18)
            } else {
                rgba(0x0000_0010)
            };
            let mut h_list = div().w_full().flex().flex_col().gap(px(2.0));
            for h in hidden_items {
                let hid = h.id.clone();
                let h_title = scanner::friendly_menu_display_name(&h, self.config.language);
                let can_restore_h =
                    blocked_reg::can_restore_item_native(&h, &self.classic_verb_snapshot);
                h_list = h_list.child(
                    div()
                        .id(SharedString::from(format!("studio-restore-{hid}")))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap(px(10.0))
                                .overflow_hidden()
                                .child(render_menu_icon(&h, rgb(palette.text_muted), is_dark))
                                .child(
                                    div()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_size(px(13.0))
                                        .text_color(rgb(palette.text_muted))
                                        .child(h_title),
                                ),
                        )
                        .child(if can_restore_h {
                            div()
                                .id(SharedString::from(format!("studio-restore-btn-{hid}")))
                                .w(px(28.0))
                                .h(px(28.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(rgba((palette.accent << 8) | 0x44))
                                .hover(move |s| s.bg(btn_hover_bg))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        let mut notice: Option<String> = None;
                                        let lang = this.config.language;
                                        let cur_scene = this.active_scene.clone();
                                        if let Some(it) =
                                            this.config.items.iter_mut().find(|i| i.id == hid)
                                        {
                                            it.visibility = MenuVisibility::Show;
                                            let name =
                                                scanner::friendly_menu_display_name(it, lang);
                                            notice = Some(format_visibility_scope_toast(
                                                it, &name, false, &cur_scene, lang,
                                            ));
                                            this.mark_config_dirty();
                                        }
                                        if let Some(msg) = notice {
                                            this.show_toast(msg, cx);
                                        }
                                        cx.stop_propagation();
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    svg()
                                        .path("assets/ic-eye.svg")
                                        .size(px(14.5))
                                        .flex_none()
                                        .text_color(rgb(palette.accent)),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .w(px(28.0))
                                .h(px(28.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path("assets/ic-lock.svg")
                                        .size(px(12.5))
                                        .flex_none()
                                        .text_color(rgb(palette.text_muted)),
                                )
                                .into_any_element()
                        }),
                );
            }
            hidden_card = hidden_card.child(h_list);
        }

        if !system_hidden_items.is_empty() {
            let sys_open = self.preview_show_system_hidden;
            hidden_card = hidden_card.child(
                div()
                    .mt(px(4.0))
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(divider_col)
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("studio-toggle-sys-hidden")
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(6.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .hover(move |s| s.bg(hover_bg))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.preview_show_system_hidden =
                                        !this.preview_show_system_hidden;
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.text_muted))
                                    .child(t.system_hidden_title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(palette.text_muted))
                                    .child(format!(
                                        "{} {}",
                                        system_hidden_items.len(),
                                        if sys_open { "▾" } else { "▸" }
                                    )),
                            ),
                    )
                    .when(sys_open, |el| {
                        let btn_hover_bg = if is_dark {
                            rgba(0xffff_ff18)
                        } else {
                            rgba(0x0000_0010)
                        };
                        let mut s_list = div().w_full().flex().flex_col().gap(px(2.0));
                        for s in system_hidden_items {
                            let sid = s.id.clone();
                            let stitle =
                                scanner::friendly_menu_display_name(&s, self.config.language);
                            let can_restore_s = blocked_reg::can_restore_item_native(
                                &s,
                                &self.classic_verb_snapshot,
                            );
                            s_list = s_list.child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_1()
                                            .min_w_0()
                                            .items_center()
                                            .gap(px(10.0))
                                            .overflow_hidden()
                                            .child(render_menu_icon(
                                                &s,
                                                rgb(palette.text_muted),
                                                is_dark,
                                            ))
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_size(px(12.5))
                                                    .text_color(rgb(palette.text_muted))
                                                    .child(stitle),
                                            ),
                                    )
                                    .child(if can_restore_s {
                                        div()
                                            .id(SharedString::from(format!(
                                                "studio-sys-restore-btn-{sid}"
                                            )))
                                            .w(px(28.0))
                                            .h(px(28.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(6.0))
                                            .border_1()
                                            .border_color(rgba((palette.accent << 8) | 0x44))
                                            .hover(move |st| st.bg(btn_hover_bg))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    let mut notice: Option<String> = None;
                                                    let lang = this.config.language;
                                                    let cur_scene = this.active_scene.clone();
                                                    if let Some(it) = this
                                                        .config
                                                        .items
                                                        .iter_mut()
                                                        .find(|i| i.id == sid)
                                                    {
                                                        it.visibility = MenuVisibility::Show;
                                                        let name =
                                                            scanner::friendly_menu_display_name(
                                                                it, lang,
                                                            );
                                                        notice =
                                                            Some(format_visibility_scope_toast(
                                                                it, &name, false, &cur_scene, lang,
                                                            ));
                                                        this.mark_config_dirty();
                                                    }
                                                    if let Some(msg) = notice {
                                                        this.show_toast(msg, cx);
                                                    }
                                                    cx.stop_propagation();
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                svg()
                                                    .path("assets/ic-eye.svg")
                                                    .size(px(14.5))
                                                    .flex_none()
                                                    .text_color(rgb(palette.accent)),
                                            )
                                            .into_any_element()
                                    } else {
                                        div()
                                            .w(px(28.0))
                                            .h(px(28.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                svg()
                                                    .path("assets/ic-lock.svg")
                                                    .size(px(12.0))
                                                    .flex_none()
                                                    .text_color(rgb(palette.text_muted)),
                                            )
                                            .into_any_element()
                                    }),
                            );
                        }
                        el.child(s_list)
                    }),
            );
        }
        right_col = right_col.child(hidden_card);

        // 2. Dynamic / conditional extensions card (collapsed by default)
        if !dynamic_items.is_empty() {
            let mut dyn_card = div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .rounded(px(14.0))
                .bg(side_panel_bg)
                .border_1()
                .border_color(card_border)
                .overflow_hidden()
                .child(
                    div()
                        .id("studio-dyn-toggle")
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(18.0))
                        .py(px(12.0))
                        .hover(move |s| s.bg(hover_bg))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.preview_show_dynamic = !this.preview_show_dynamic;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(palette.text_primary))
                                .child(t.preview_dynamic_section),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(rgb(palette.text_muted))
                                .child(format!(
                                    "{} {}",
                                    dynamic_items.len(),
                                    if self.preview_show_dynamic {
                                        "▾"
                                    } else {
                                        "▸"
                                    }
                                )),
                        ),
                );
            if self.preview_show_dynamic {
                let btn_hover_bg = if is_dark {
                    rgba(0xffff_ff18)
                } else {
                    rgba(0x0000_0010)
                };
                let mut d_list = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .px(px(10.0))
                    .pb(px(10.0))
                    .gap(px(2.0));
                for d in dynamic_items {
                    let did = d.id.clone();
                    let can_hide_d =
                        blocked_reg::can_manage_item_native(&d, &self.classic_verb_snapshot);
                    let title = scanner::friendly_menu_display_name(&d, self.config.language);
                    let (badge_txt, badge_fg) = match d.runtime_state {
                        Some(RuntimeState::Visible) => (t.badge_dynamic_visible, palette.success),
                        Some(RuntimeState::Hidden) => (t.badge_dynamic_hidden, palette.text_muted),
                        Some(RuntimeState::Disabled) => (t.badge_dynamic_disabled, palette.warning),
                        None | Some(RuntimeState::Unknown) => (t.badge_dynamic, palette.warning),
                    };
                    d_list = d_list.child(
                        div()
                            .id(SharedString::from(format!("studio-dyn-{did}")))
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap(px(10.0))
                                    .overflow_hidden()
                                    .child(render_menu_icon(&d, rgb(palette.text_muted), is_dark))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_size(px(13.0))
                                            .text_color(
                                                if d.runtime_state == Some(RuntimeState::Hidden) {
                                                    rgb(palette.text_muted)
                                                } else {
                                                    rgb(palette.text_primary)
                                                },
                                            )
                                            .child(title),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgb(badge_fg))
                                            .child(badge_txt),
                                    )
                                    .when(can_hide_d, |r| {
                                        r.child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "studio-dyn-btn-{did}"
                                                )))
                                                .w(px(28.0))
                                                .h(px(28.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(6.0))
                                                .border_1()
                                                .border_color(card_border)
                                                .hover(move |s| s.bg(btn_hover_bg))
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        if let Some(it) = this
                                                            .config
                                                            .items
                                                            .iter_mut()
                                                            .find(|i| i.id == did)
                                                        {
                                                            it.visibility = MenuVisibility::Hide;
                                                            this.mark_config_dirty();
                                                        }
                                                        cx.stop_propagation();
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(
                                                    svg()
                                                        .path("assets/ic-eye-off.svg")
                                                        .size(px(13.5))
                                                        .flex_none()
                                                        .text_color(rgb(palette.text_muted)),
                                                ),
                                        )
                                    }),
                            ),
                    );
                }
                dyn_card = dyn_card.child(d_list);
            }
            right_col = right_col.child(dyn_card);
        }

        // 3. OpenWith card on scenes where "Open with" is not inline-expandable on the left card
        if !filtered_ow.is_empty()
            && !matches!(
                self.active_scene,
                SceneFilter::File | SceneFilter::Image | SceneFilter::CustomExt(_)
            )
        {
            let mut ow_card = div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .rounded(px(14.0))
                .bg(side_panel_bg)
                .border_1()
                .border_color(card_border)
                .overflow_hidden()
                .child(
                    div()
                        .id("studio-ow-toggle")
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(18.0))
                        .py(px(12.0))
                        .hover(move |s| s.bg(hover_bg))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.tree_open_with_open = !this.tree_open_with_open;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(palette.text_primary))
                                .child(t.col_open_with),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(rgb(palette.text_muted))
                                .child(format!(
                                    "{} {}",
                                    filtered_ow.len(),
                                    if self.tree_open_with_open {
                                        "▾"
                                    } else {
                                        "▸"
                                    }
                                )),
                        ),
                );
            if self.tree_open_with_open {
                let btn_hover_bg = if is_dark {
                    rgba(0xffff_ff18)
                } else {
                    rgba(0x0000_0010)
                };
                let mut ow_list = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .px(px(10.0))
                    .pb(px(10.0))
                    .gap(px(2.0));
                for entry in filtered_ow {
                    let oid = entry.id.clone();
                    let name =
                        scanner::friendly_open_with_display_name(&entry, self.config.language);
                    let mut probe = entry.clone();
                    probe.visibility = MenuVisibility::Hide;
                    let is_prot = matches!(
                        openwith_reg::evaluate_entry(&probe),
                        OpenWithOutcome::Protected(_)
                    );
                    let is_hidden = entry.visibility == MenuVisibility::Hide;
                    let row = div()
                        .id(SharedString::from(format!("studio-ow-{oid}")))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap(px(8.0))
                                .overflow_hidden()
                                .child(render_open_with_icon(
                                    &entry,
                                    if is_hidden {
                                        rgb(palette.text_muted)
                                    } else {
                                        rgb(palette.text_primary)
                                    },
                                ))
                                .child(
                                    div()
                                        .flex_none()
                                        .text_size(px(11.0))
                                        .text_color(rgb(palette.text_muted))
                                        .child(entry.extension),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_size(px(12.5))
                                        .text_color(if is_hidden {
                                            rgb(palette.text_muted)
                                        } else {
                                            rgb(palette.text_primary)
                                        })
                                        .child(name),
                                ),
                        )
                        .child(if is_prot {
                            div()
                                .w(px(28.0))
                                .h(px(28.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path("assets/ic-lock.svg")
                                        .size(px(13.0))
                                        .flex_none()
                                        .text_color(rgb(palette.danger)),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .id(SharedString::from(format!("studio-ow-btn-{oid}")))
                                .w(px(28.0))
                                .h(px(28.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(if is_hidden {
                                    card_border
                                } else {
                                    rgba((palette.accent << 8) | 0x44)
                                })
                                .hover(move |s| s.bg(btn_hover_bg))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        this.toggle_open_with_visibility(&oid);
                                        cx.stop_propagation();
                                        cx.notify();
                                    }),
                                )
                                .child(if is_hidden {
                                    svg()
                                        .path("assets/ic-eye-off.svg")
                                        .size(px(14.0))
                                        .flex_none()
                                        .text_color(rgb(palette.text_muted))
                                } else {
                                    svg()
                                        .path("assets/ic-eye.svg")
                                        .size(px(14.0))
                                        .flex_none()
                                        .text_color(rgb(palette.accent))
                                })
                                .into_any_element()
                        });
                    ow_list = ow_list.child(row);
                }
                ow_card = ow_card.child(ow_list);
            }
            right_col = right_col.child(ow_card);
        }

        div()
            .id("studio-scroll")
            .flex_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            .when(self.active_drawer == ActiveDrawer::None, |el| {
                el.overflow_y_scroll()
            })
            .when(self.active_drawer != ActiveDrawer::None, |el| {
                el.overflow_hidden()
            })
            .bg(canvas_bg)
            .px(px(32.0))
            .py(px(28.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(20.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(860.0))
                    .flex()
                    .flex_row()
                    .items_start()
                    .justify_center()
                    .gap(px(28.0))
                    .child(menu_card)
                    .child(right_col),
            )
    }

    fn render_drawer(&self, palette: ThemePalette, cx: &mut Context<Self>) -> impl IntoElement {
        let t = i18n::strings(self.config.language);
        let surface = self.surface_bg(palette);

        let is_dark = self.config.theme == ThemeMode::DarkMatte;
        let add_bg = if is_dark {
            rgba(0x34a8_532e)
        } else {
            rgba(0xe6f4_eaff)
        };
        let add_fg = if is_dark {
            rgb(0x81c995)
        } else {
            rgb(0x137333)
        };
        let del_bg = if is_dark {
            rgba(0xea43_352e)
        } else {
            rgba(0xfce8_e6ff)
        };
        let del_fg = if is_dark {
            rgb(0xf28b82)
        } else {
            rgb(0xc5221f)
        };

        let body = match self.active_drawer {
            ActiveDrawer::None => div(),
            ActiveDrawer::Diff => {
                let hkcu_plan = self.cached_hkcu_plan.as_deref().unwrap_or(&[]);
                let mut container = div().flex().flex_col().gap(px(14.0));

                // 1. Planned HKCU\...\Shell Extensions\Blocked + classic shell verb overrides + ShellNew
                let blocked_list = &self.cached_blocked_plan;
                let classic_list = &self.cached_classic_plan;
                let sn_list = &self.cached_shell_new_plan;
                let total_main_changes = blocked_list.len() + classic_list.len() + sn_list.len();
                let blocked_group = if total_main_changes == 0 {
                    self.cell_group(palette).child(
                        self.cell_row(palette, false).child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(palette.text_muted))
                                .child(t.diff_no_changes),
                        ),
                    )
                } else {
                    let mut g = self.cell_group(palette);
                    let mut row_idx = 0;
                    for change in blocked_list {
                        let (badge, fg, bg) = if change.block {
                            (t.diff_action_hide, del_fg, del_bg)
                        } else {
                            (t.diff_action_show, add_fg, add_bg)
                        };
                        g = g.child(
                            self.cell_row(palette, row_idx + 1 < total_main_changes)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .text_color(rgb(palette.text_primary))
                                                .child(change.label.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(rgb(palette.text_muted))
                                                .child(change.clsid.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(5.0))
                                        .bg(bg)
                                        .text_size(px(11.5))
                                        .text_color(fg)
                                        .child(badge),
                                ),
                        );
                        row_idx += 1;
                    }
                    for change in classic_list {
                        let (badge, fg, bg) = if change.hide {
                            (t.diff_action_hide, del_fg, del_bg)
                        } else {
                            (t.diff_action_show, add_fg, add_bg)
                        };
                        let uac_note = if change.hive == blocked_reg::ClassicVerbHive::Hklm {
                            " (UAC)"
                        } else {
                            ""
                        };
                        g = g.child(
                            self.cell_row(palette, row_idx + 1 < total_main_changes)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .text_color(rgb(palette.text_primary))
                                                .child(format!("{}{}", change.label, uac_note)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(rgb(palette.text_muted))
                                                .child(format!(
                                                    "{}\\{}",
                                                    change.hive.short_name(),
                                                    change.hkcu_subkey
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(5.0))
                                        .bg(bg)
                                        .text_size(px(11.5))
                                        .text_color(fg)
                                        .child(badge),
                                ),
                        );
                        row_idx += 1;
                    }
                    for change in sn_list {
                        let (badge, fg, bg) = if change.hide {
                            (t.diff_action_hide, del_fg, del_bg)
                        } else {
                            (t.diff_action_show, add_fg, add_bg)
                        };
                        let uac_note = if change.hive == shell_new_reg::ShellNewHive::Hklm {
                            " (UAC)"
                        } else {
                            ""
                        };
                        g = g.child(
                            self.cell_row(palette, row_idx + 1 < total_main_changes)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .text_color(rgb(palette.text_primary))
                                                .child(format!(
                                                    "{} · {}{}",
                                                    change.ext, change.label, uac_note
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(rgb(palette.text_muted))
                                                .child(format!(
                                                    "{}\\{}\\ShellNew",
                                                    change.hive.short_name(),
                                                    change.parent_subkey
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(5.0))
                                        .bg(bg)
                                        .text_size(px(11.5))
                                        .text_color(fg)
                                        .child(badge),
                                ),
                        );
                        row_idx += 1;
                    }
                    g
                };
                container = container.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .px(px(4.0))
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(palette.text_muted))
                                .child(t.col_main_menu),
                        )
                        .child(blocked_group),
                );

                // 2. Planned HKCU OpenWith changes (deduplicated so MRU + NoOpenWith on the same
                //    app/extension show one clean human-readable row instead of internal IDs).
                let mut active_hkcu: Vec<(String, String, &'static str, gpui::Rgba, gpui::Rgba)> =
                    Vec::new();
                for planned in hkcu_plan {
                    let is_restore = matches!(
                        &planned.outcome,
                        OpenWithOutcome::Planned(
                            RegistryAction::RestoreHkcuMruEntry { .. }
                                | RegistryAction::RemoveHkcuNoOpenWithOverride { .. }
                        )
                    );
                    let is_planned = matches!(&planned.outcome, OpenWithOutcome::Planned(_));
                    if !is_planned {
                        continue;
                    }
                    let (ext, friendly) = if let Some(entry) = self
                        .config
                        .open_with_items
                        .iter()
                        .find(|e| e.id == planned.id)
                    {
                        (
                            entry.extension.clone(),
                            scanner::friendly_open_with_display_name(entry, self.config.language),
                        )
                    } else if let OpenWithOutcome::Planned(
                        RegistryAction::WriteHkcuNoOpenWithOverride { app_id, .. }
                        | RegistryAction::RemoveHkcuNoOpenWithOverride { app_id, .. },
                    ) = &planned.outcome
                    {
                        let target_vis = if is_restore {
                            MenuVisibility::Show
                        } else {
                            MenuVisibility::Hide
                        };
                        let matched_entries: Vec<&openshellmenu::model::OpenWithEntry> = self
                            .config
                            .open_with_items
                            .iter()
                            .filter(|e| {
                                e.raw_name.eq_ignore_ascii_case(app_id)
                                    && e.visibility == target_vis
                            })
                            .collect();
                        let fallback_entry = matched_entries.first().copied().or_else(|| {
                            self.config
                                .open_with_items
                                .iter()
                                .find(|e| e.raw_name.eq_ignore_ascii_case(app_id))
                        });
                        let friendly_name = fallback_entry.map_or_else(
                            || scanner::friendly_open_with_name(app_id, self.config.language),
                            |e| scanner::friendly_open_with_display_name(e, self.config.language),
                        );
                        let mut exts: Vec<String> = matched_entries
                            .iter()
                            .map(|e| e.extension.clone())
                            .collect();
                        exts.sort();
                        exts.dedup();
                        let ext_label = if exts.is_empty() {
                            fallback_entry
                                .map(|e| e.extension.clone())
                                .unwrap_or_default()
                        } else {
                            exts.join(" / ")
                        };
                        (ext_label, friendly_name)
                    } else {
                        (String::new(), planned.id.clone())
                    };
                    let (badge, fg, bg) = if is_restore {
                        (t.diff_action_show, add_fg, add_bg)
                    } else {
                        (t.diff_action_hide, del_fg, del_bg)
                    };
                    if !active_hkcu
                        .iter()
                        .any(|(e, n, b, _, _)| e == &ext && n == &friendly && *b == badge)
                    {
                        active_hkcu.push((ext, friendly, badge, fg, bg));
                    }
                }

                if !active_hkcu.is_empty() {
                    let h_len = active_hkcu.len();
                    let mut hg = self.cell_group(palette);
                    for (idx, (ext, name, badge, fg, bg)) in active_hkcu.into_iter().enumerate() {
                        let label = if ext.is_empty() {
                            name
                        } else {
                            format!("{ext} · {name}")
                        };
                        hg = hg.child(
                            self.cell_row(palette, idx + 1 < h_len)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(13.0))
                                        .text_color(rgb(palette.text_primary))
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(5.0))
                                        .bg(bg)
                                        .text_size(px(11.5))
                                        .text_color(fg)
                                        .child(badge),
                                ),
                        );
                    }
                    container = container.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .px(px(4.0))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(palette.text_muted))
                                    .child(t.diff_hkcu_section),
                            )
                            .child(hg),
                    );
                }

                container
            }
            ActiveDrawer::Backups => {
                let is_zh = self.config.language == Language::ZhCn;
                let mut container = div().flex().flex_col().gap(px(10.0));

                if !self.backups_loading && !self.backups.is_empty() {
                    let total_baks = self.backups.len();
                    let count_label = if is_zh {
                        format!("共 {total_baks} 份备份（按时间倒序）")
                    } else {
                        format!("{total_baks} snapshots (newest first)")
                    };
                    let clear_label = if is_zh { "清空全部" } else { "Clear all" };
                    let cancel_label = if is_zh { "取消" } else { "Cancel" };
                    let confirm_clear_label = if is_zh {
                        format!("确认清空 ({total_baks})")
                    } else {
                        format!("Confirm clear ({total_baks})")
                    };
                    let confirming_all =
                        self.pending_backup_delete == Some(PendingBackupDelete::All);
                    let header_action = if confirming_all {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("cancel-clear-all-backups")
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(palette.border))
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.text_primary))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(palette.bg_surface_hover)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pending_backup_delete = None;
                                        cx.notify();
                                    }))
                                    .child(cancel_label),
                            )
                            .child(
                                div()
                                    .id("confirm-clear-all-backups")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(palette.danger))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(palette.on_accent))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.is_applying {
                                            return;
                                        }
                                        this.pending_backup_delete = None;
                                        let backup_dir = backup::default_backup_dir();
                                        let is_zh = this.config.language == Language::ZhCn;
                                        cx.spawn(async move |this, cx| {
                                            let res = cx
                                                .background_executor()
                                                .spawn(async move {
                                                    let removed =
                                                        backup::clear_backups(&backup_dir)
                                                            .map_err(|e| e.to_string())?;
                                                    let list = backup::list_backups(&backup_dir)
                                                        .unwrap_or_default();
                                                    Ok::<_, String>((removed, list))
                                                })
                                                .await;
                                            let _ = this.update(cx, |app, cx| {
                                                match res {
                                                    Ok((removed, list)) => {
                                                        app.backups = list;
                                                        app.backups_loaded = true;
                                                        let msg = if is_zh {
                                                            format!("已清空 {removed} 份备份")
                                                        } else {
                                                            format!("Cleared {removed} backups")
                                                        };
                                                        app.show_toast(msg, cx);
                                                    }
                                                    Err(err) => app.show_error_toast(err, cx),
                                                }
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                        cx.notify();
                                    }))
                                    .child(confirm_clear_label),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .id("clear-all-backups")
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(rgb(palette.border))
                            .text_size(px(12.0))
                            .text_color(rgb(palette.danger))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(palette.bg_surface_hover)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.is_applying {
                                    return;
                                }
                                this.pending_backup_delete = Some(PendingBackupDelete::All);
                                cx.notify();
                            }))
                            .child(clear_label)
                            .into_any_element()
                    };
                    container = container.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(4.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.text_muted))
                                    .child(count_label),
                            )
                            .child(header_action),
                    );
                }

                let mut bak_group = self.cell_group(palette);
                if self.backups_loading {
                    bak_group = bak_group.child(
                        self.cell_row(palette, false).child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(palette.text_muted))
                                .child(t.loading),
                        ),
                    );
                } else if self.backups.is_empty() {
                    bak_group = bak_group.child(
                        self.cell_row(palette, false).child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(palette.text_muted))
                                .child(t.empty_backups),
                        ),
                    );
                } else {
                    let count = self.backups.len();
                    for (idx, entry) in self.backups.iter().enumerate() {
                        let snap_dir = entry.snapshot_dir.clone();
                        let entry_id = entry.id.clone();
                        let time_label = entry.local_time_label();
                        let summary_text = if is_zh {
                            if !entry.summary_zh.trim().is_empty() {
                                entry.summary_zh.clone()
                            } else if entry.has_native_state {
                                "菜单配置快照".to_string()
                            } else {
                                "旧版快照（不含主菜单变更摘要）".to_string()
                            }
                        } else if !entry.summary_en.trim().is_empty() {
                            entry.summary_en.clone()
                        } else if entry.has_native_state {
                            "Context menu snapshot".to_string()
                        } else {
                            "Legacy snapshot (OpenWith only)".to_string()
                        };
                        let tag_label = if entry.has_native_state {
                            if is_zh {
                                "完整"
                            } else {
                                "Full"
                            }
                        } else if is_zh {
                            "旧版"
                        } else {
                            "Legacy"
                        };
                        let del_label = if is_zh { "删除" } else { "Delete" };
                        let cancel_label = if is_zh { "取消" } else { "Cancel" };
                        let confirm_del_label = if is_zh { "确认删除" } else { "Confirm" };
                        let confirming_this = self.pending_backup_delete.as_ref()
                            == Some(&PendingBackupDelete::One(entry_id.clone()));
                        let entry_id_for_arm = entry_id.clone();

                        bak_group = bak_group.child(
                            self.cell_row(palette, idx + 1 < count)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .min_w_0()
                                        .flex_1()
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .text_size(px(13.0))
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(rgb(palette.text_primary))
                                                        .child(time_label),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded(px(4.0))
                                                        .bg(rgb(palette.bg_surface_hover))
                                                        .text_size(px(10.5))
                                                        .text_color(rgb(palette.text_muted))
                                                        .child(tag_label),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(rgb(palette.text_muted))
                                                .overflow_hidden()
                                                .child(summary_text),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .flex_none()
                                        .when(!confirming_this, |el| {
                                            el.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "restore-bak-{idx}"
                                                    )))
                                                    .px(px(11.0))
                                                    .py(px(5.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgb(palette.accent))
                                                    .text_color(rgb(palette.on_accent))
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if this.is_applying {
                                                            return;
                                                        }
                                                        this.pending_backup_delete = None;
                                                        let snap_dir = snap_dir.clone();
                                                        let backup_dir = backup::default_backup_dir();
                                                        let base_config = this.config.clone();
                                                        let config_path = this.config_path.clone();
                                                        let lang = this.config.language;
                                                        this.is_applying = true;

                                                        let rollback_exts = collect_open_with_exts(
                                                            &this.config.custom_extensions,
                                                        );
                                                        cx.spawn(async move |this, cx| {
                                                            let outcome = cx
                                                                .background_executor()
                                                                .spawn(async move {
                                                                    let t = i18n::strings(lang);
                                                                    let hkcu_snap = openwith_reg::capture_hkcu_snapshot(
                                                                        &base_config.open_with_items,
                                                                    );
                                                                let restored =
                                                                    backup::restore_backup(&snap_dir)
                                                                        .map_err(|err| {
                                                                            format!(
                                                                                "{}{err}",
                                                                                t.err_restore_failed
                                                                            )
                                                                        })?;
                                                                let pre_rollback_mru =
                                                                    capture_mru_for_exts(
                                                                        &rollback_exts,
                                                                    );
                                                                let pre_blocked =
                                                                    blocked_reg::read_hkcu_blocked();
                                                                let pre_classic = blocked_reg::read_classic_verb_snapshot();
                                                                let pre_shell_new = shell_new_reg::read_shell_new_snapshot();
                                                                let pre_native = capture_native_backup_state(
                                                                    &pre_blocked,
                                                                    &pre_classic,
                                                                    &pre_shell_new,
                                                                );
                                                                backup::create_backup_full(
                                                                    &backup_dir,
                                                                    "",
                                                                    &hkcu_snap,
                                                                    &pre_rollback_mru,
                                                                    Some(&pre_native),
                                                                    "auto-before-rollback",
                                                                    "回滚前自动保护快照",
                                                                    "Auto snapshot before rollback",
                                                                )
                                                                .map_err(|err| {
                                                                    format!(
                                                                        "{}{err}",
                                                                        t.err_backup_failed
                                                                    )
                                                                })?;

                                                                if let Some(ref ns) =
                                                                    restored.native_state
                                                                {
                                                                    blocked_reg::restore_hkcu_blocked_snapshot(
                                                                        &ns.blocked_clsids,
                                                                    )
                                                                    .map_err(|err| {
                                                                        format!(
                                                                            "{}{err}",
                                                                            t.err_apply_failed
                                                                        )
                                                                    })?;
                                                                    blocked_reg::restore_classic_hkcu_disabled(
                                                                        &ns.classic_disabled_keys,
                                                                    )
                                                                    .map_err(|err| {
                                                                        format!(
                                                                            "{}{err}",
                                                                            t.err_apply_failed
                                                                        )
                                                                    })?;
                                                                    // Restore ShellNew children state if snapshot differs.
                                                                    let mut tmp_items =
                                                                        base_config.items.clone();
                                                                    for it in &mut tmp_items {
                                                                        if it.raw_key.eq_ignore_ascii_case("new") {
                                                                            for ch in &mut it.children {
                                                                                if let Some(ext) = shell_new_reg::ext_from_child_raw_key(&ch.raw_key) {
                                                                                    ch.visibility = if ns.disabled_shell_new_exts.iter().any(|e| e.eq_ignore_ascii_case(&ext)) {
                                                                                        MenuVisibility::Hide
                                                                                    } else {
                                                                                        MenuVisibility::Show
                                                                                    };
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                    let sn_restore = shell_new_reg::plan_shell_new_changes(&tmp_items, &pre_shell_new);
                                                                    if !sn_restore.is_empty() {
                                                                        shell_new_reg::apply_shell_new_changes(&sn_restore).map_err(|err| {
                                                                            format!("{}{err}", t.err_apply_failed)
                                                                        })?;
                                                                    }
                                                                }

                                                                for snap in
                                                                    &restored.open_with_snapshots
                                                                {
                                                                    openwith_reg::restore_open_with_list_snapshot(snap)
                                                                        .map_err(|err| {
                                                                            format!(
                                                                                "{}{err}",
                                                                                t.err_hkcu_update
                                                                            )
                                                                        })?;
                                                                }

                                                                let post_blocked =
                                                                    blocked_reg::read_hkcu_blocked();
                                                                let _ = blocked_reg::sync_hkcu_com_handler_overlays(
                                                                    &post_blocked,
                                                                );
                                                                let post_classic = blocked_reg::read_classic_verb_snapshot();
                                                                let post_shell_new = shell_new_reg::read_shell_new_snapshot();

                                                                let mut restored_config =
                                                                    base_config;
                                                                for it in &mut restored_config.items
                                                                {
                                                                    if let Some(clsid) = it
                                                                        .probe_clsid
                                                                        .as_deref()
                                                                        .and_then(
                                                                            blocked_reg::normalize_clsid,
                                                                        )
                                                                    {
                                                                        it.visibility = if post_blocked
                                                                            .contains_key(&clsid)
                                                                        {
                                                                            MenuVisibility::Hide
                                                                        } else {
                                                                            MenuVisibility::Show
                                                                        };
                                                                    } else if blocked_reg::is_classic_shell_verb(it)
                                                                    {
                                                                        it.visibility = if blocked_reg::is_classic_verb_hkcu_disabled(it, &post_classic)
                                                                            || blocked_reg::is_classic_verb_hklm_locked(it, &post_classic)
                                                                            || blocked_reg::is_system_hidden_verb(it, &post_classic)
                                                                        {
                                                                            MenuVisibility::Hide
                                                                        } else {
                                                                            MenuVisibility::Show
                                                                        };
                                                                    } else if it
                                                                        .raw_key
                                                                        .eq_ignore_ascii_case("new")
                                                                    {
                                                                        for ch in &mut it.children {
                                                                            if let Some(ext) = shell_new_reg::ext_from_child_raw_key(&ch.raw_key) {
                                                                                ch.visibility = if shell_new_reg::is_ext_disabled(&post_shell_new, &ext) {
                                                                                    MenuVisibility::Hide
                                                                                } else {
                                                                                    MenuVisibility::Show
                                                                                };
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                                for entry in &restored.hkcu_entries
                                                                {
                                                                    if let Some(target) =
                                                                        restored_config
                                                                            .open_with_items
                                                                            .iter_mut()
                                                                            .find(|e| {
                                                                                e.id == entry.id
                                                                            })
                                                                    {
                                                                        target.visibility =
                                                                            entry.visibility;
                                                                    }
                                                                }
                                                                let assoc_restore = openwith_reg::plan_open_with_assoc_overrides(
                                                                    &restored_config.open_with_items,
                                                                );
                                                                if !assoc_restore.is_empty() {
                                                                    let _ = openwith_reg::apply_hkcu_plan(
                                                                        &assoc_restore,
                                                                    );
                                                                }
                                                                scanner::notify_shell_assoc_changed();
                                                                config_io::save_config_file(
                                                                    &config_path,
                                                                    &restored_config,
                                                                )
                                                                .map_err(|err| {
                                                                    format!(
                                                                        "{}{err}",
                                                                        t.err_config_save
                                                                    )
                                                                })?;
                                                                let backups =
                                                                    backup::list_backups(&backup_dir)
                                                                        .unwrap_or_default();
                                                                Ok::<_, String>((
                                                                    restored.open_with_snapshots,
                                                                    restored_config,
                                                                    backups,
                                                                    post_blocked,
                                                                    post_classic,
                                                                    post_shell_new,
                                                                ))
                                                            })
                                                            .await;

                                                        let _ = this.update(cx, |app, cx| {
                                                            app.is_applying = false;
                                                            let t = i18n::strings(lang);
                                                            match outcome {
                                                                Ok((
                                                                    restored_mru,
                                                                    restored_config,
                                                                    backups,
                                                                    post_blocked,
                                                                    post_classic,
                                                                    post_shell_new,
                                                                )) => {
                                                                    app.backups = backups;
                                                                    app.backups_loaded = true;
                                                                    openwith_reg::merge_mru_snapshots(
                                                                        &mut app.original_mru_snapshots,
                                                                        &restored_mru,
                                                                    );
                                                                    app.current_mru_snapshots =
                                                                        restored_mru;
                                                                    app.hkcu_blocked_snapshot =
                                                                        post_blocked;
                                                                    app.classic_verb_snapshot =
                                                                        post_classic;
                                                                    app.shell_new_snapshot =
                                                                        post_shell_new;
                                                                    app.config = restored_config;
                                                                    app.mark_config_dirty();
                                                                    app.show_toast(
                                                                        t.toast_restored,
                                                                        cx,
                                                                    );
                                                                }
                                                                Err(msg) => {
                                                                    app.show_error_toast(msg, cx);
                                                                }
                                                            }
                                                            cx.notify();
                                                        });
                                                    })
                                                    .detach();
                                                    cx.notify();
                                                }))
                                                .child(t.btn_restore),
                                            )
                                        })
                                        .when(confirming_this, |el| {
                                            el.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "cancel-del-bak-{idx}"
                                                    )))
                                                    .px(px(9.0))
                                                    .py(px(5.0))
                                                    .rounded(px(6.0))
                                                    .border_1()
                                                    .border_color(rgb(palette.border))
                                                    .text_color(rgb(palette.text_primary))
                                                    .text_size(px(12.5))
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(rgb(palette.bg_surface_hover))
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.pending_backup_delete = None;
                                                        cx.notify();
                                                    }))
                                                    .child(cancel_label),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "confirm-del-bak-{idx}"
                                                    )))
                                                    .px(px(10.0))
                                                    .py(px(5.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgb(palette.danger))
                                                    .text_color(rgb(palette.on_accent))
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            if this.is_applying {
                                                                return;
                                                            }
                                                            this.pending_backup_delete = None;
                                                            let backup_dir =
                                                                backup::default_backup_dir();
                                                            let id = entry_id.clone();
                                                            let is_zh = this.config.language
                                                                == Language::ZhCn;
                                                            cx.spawn(async move |this, cx| {
                                                                let res = cx
                                                                    .background_executor()
                                                                    .spawn(async move {
                                                                        backup::delete_backup(
                                                                            &backup_dir,
                                                                            &id,
                                                                        )
                                                                        .map_err(|e| {
                                                                            e.to_string()
                                                                        })?;
                                                                        Ok::<_, String>(
                                                                            backup::list_backups(
                                                                                &backup_dir,
                                                                            )
                                                                            .unwrap_or_default(),
                                                                        )
                                                                    })
                                                                    .await;
                                                                let _ = this.update(cx, |app, cx| {
                                                                    match res {
                                                                        Ok(list) => {
                                                                            app.backups = list;
                                                                            app.backups_loaded =
                                                                                true;
                                                                            app.show_toast(
                                                                                if is_zh {
                                                                                    "已删除该备份"
                                                                                } else {
                                                                                    "Backup deleted"
                                                                                },
                                                                                cx,
                                                                            );
                                                                        }
                                                                        Err(err) => {
                                                                            app.show_error_toast(
                                                                                err, cx,
                                                                            );
                                                                        }
                                                                    }
                                                                    cx.notify();
                                                                });
                                                            })
                                                            .detach();
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(confirm_del_label),
                                            )
                                        })
                                        .when(!confirming_this, |el| {
                                            el.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "delete-bak-{idx}"
                                                    )))
                                                    .px(px(10.0))
                                                    .py(px(5.0))
                                                    .rounded(px(6.0))
                                                    .border_1()
                                                    .border_color(rgb(palette.border))
                                                    .text_color(rgb(palette.danger))
                                                    .text_size(px(12.5))
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(rgb(palette.bg_surface_hover))
                                                    })
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            if this.is_applying {
                                                                return;
                                                            }
                                                            this.pending_backup_delete = Some(
                                                                PendingBackupDelete::One(
                                                                    entry_id_for_arm.clone(),
                                                                ),
                                                            );
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(del_label),
                                            )
                                        }),
                                ),
                        );
                    }
                }
                container.child(bak_group)
            }
            ActiveDrawer::Settings => {
                let appearance_group = self
                    .cell_group(palette)
                    .child(
                        self.cell_row(palette, true)
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(13.0))
                                    .text_color(rgb(palette.text_primary))
                                    .child(t.setting_theme),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .child(self.header_button(
                                        "set-theme-dark",
                                        t.theme_dark,
                                        self.config.theme == ThemeMode::DarkMatte,
                                        palette,
                                        cx.listener(|this, _, _, cx| {
                                            this.config.theme = ThemeMode::DarkMatte;
                                            this.persist_config_async(cx);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(self.header_button(
                                        "set-theme-light",
                                        t.theme_light,
                                        self.config.theme == ThemeMode::LightMinimal,
                                        palette,
                                        cx.listener(|this, _, _, cx| {
                                            this.config.theme = ThemeMode::LightMinimal;
                                            this.persist_config_async(cx);
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    )
                    .child(
                        self.cell_row(palette, false)
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(13.0))
                                    .text_color(rgb(palette.text_primary))
                                    .child(t.setting_language),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(self.header_button(
                                        "set-lang-zh",
                                        "中文",
                                        self.config.language == Language::ZhCn,
                                        palette,
                                        cx.listener(|this, _, _, cx| {
                                            this.config.language = Language::ZhCn;
                                            this.persist_config_async(cx);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(self.header_button(
                                        "set-lang-en",
                                        "English",
                                        self.config.language == Language::EnUs,
                                        palette,
                                        cx.listener(|this, _, _, cx| {
                                            this.config.language = Language::EnUs;
                                            this.persist_config_async(cx);
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    );

                let system_group = self.cell_group(palette).child(
                    self.cell_row(palette, false).child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .child(self.header_button(
                                "btn-native-restart",
                                t.btn_restart_explorer,
                                false,
                                palette,
                                cx.listener(|this, _, _, cx| {
                                    this.restart_explorer_now(cx);
                                }),
                            ))
                            .child(self.header_button(
                                "btn-export-json",
                                t.btn_export_json,
                                false,
                                palette,
                                cx.listener(|this, _, _, cx| {
                                    this.export_json_with_dialog(cx);
                                }),
                            ))
                            .child(self.header_button(
                                "btn-import-json",
                                t.btn_import_json,
                                false,
                                palette,
                                cx.listener(|this, _, _, cx| {
                                    this.import_json_with_dialog(cx);
                                }),
                            )),
                    ),
                );

                let is_checking = matches!(self.update_state, UpdateCheckState::Checking);
                let has_update_detail = !matches!(self.update_state, UpdateCheckState::Idle);
                let mut about_group = self.cell_group(palette).child(
                    self.cell_row(palette, has_update_detail)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgb(palette.text_primary))
                                        .child(t.setting_version),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgb(palette.text_muted))
                                        .child(format!(
                                            "OpenShellMenu v{}",
                                            updater::CURRENT_VERSION
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(self.header_button(
                                    "btn-check-updates",
                                    if is_checking {
                                        t.btn_checking_updates
                                    } else {
                                        t.btn_check_updates
                                    },
                                    false,
                                    palette,
                                    cx.listener(|this, _, _, cx| {
                                        this.check_for_updates_async(false, cx);
                                    }),
                                ))
                                .child(self.header_button(
                                    "btn-open-releases",
                                    t.btn_release_page,
                                    false,
                                    palette,
                                    cx.listener(|this, _, _, cx| {
                                        this.open_release_url(updater::RELEASES_PAGE_URL, cx);
                                    }),
                                )),
                        ),
                );

                match &self.update_state {
                    UpdateCheckState::Idle => {}
                    UpdateCheckState::Checking => {
                        about_group = about_group.child(
                            self.cell_row(palette, false).child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.text_muted))
                                    .child(t.btn_checking_updates),
                            ),
                        );
                    }
                    UpdateCheckState::UpToDate(info) => {
                        about_group = about_group.child(
                            self.cell_row(palette, false).child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.success))
                                    .child(format!(
                                        "✓ {} (v{})",
                                        t.update_up_to_date, info.current_version
                                    )),
                            ),
                        );
                    }
                    UpdateCheckState::Available(info) => {
                        let release_url = info.html_url.clone();
                        let update_info = info.clone();
                        let can_direct_update =
                            info.installer_url.is_some() || info.portable_url.is_some();
                        let notes_lines: Vec<String> = info
                            .release_notes
                            .lines()
                            .map(ToString::to_string)
                            .collect();
                        let mut detail_col = div().w_full().flex().flex_col().gap(px(8.0)).child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(palette.accent))
                                        .child(format!(
                                            "{}v{}",
                                            t.update_available_prefix, info.latest_version
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .when(can_direct_update, |el| {
                                            let info_for_click = update_info.clone();
                                            el.child(
                                                div()
                                                    .id("btn-download-latest-setup")
                                                    .px(px(10.0))
                                                    .py(px(5.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgb(palette.accent))
                                                    .text_size(px(12.0))
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(rgb(palette.on_accent))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.start_in_app_update(
                                                            info_for_click.clone(),
                                                            cx,
                                                        );
                                                    }))
                                                    .child(t.btn_download_update),
                                            )
                                        })
                                        .child(self.header_button(
                                            "btn-view-latest-release",
                                            t.btn_release_page,
                                            false,
                                            palette,
                                            cx.listener(move |this, _, _, cx| {
                                                this.open_release_url(&release_url, cx);
                                            }),
                                        )),
                                ),
                        );
                        if !notes_lines.is_empty() {
                            let mut notes_box = div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(8.0))
                                .bg(rgb(palette.bg_surface_hover));
                            for line in notes_lines.into_iter().take(8) {
                                if let Some(heading) = line.strip_prefix("### ") {
                                    notes_box = notes_box.child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(palette.text_primary))
                                            .child(heading.to_string()),
                                    );
                                } else {
                                    notes_box = notes_box.child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(rgb(palette.text_muted))
                                            .child(line),
                                    );
                                }
                            }
                            detail_col = detail_col.child(notes_box);
                        }
                        about_group =
                            about_group.child(self.cell_row(palette, false).child(detail_col));
                    }
                    UpdateCheckState::Updating {
                        info,
                        percent,
                        stage,
                    } => {
                        let status_text = match stage {
                            updater::UpdateStage::Downloading => match percent {
                                Some(p) => format!("{} ({p}%)", t.update_downloading),
                                None => t.update_downloading.to_string(),
                            },
                            updater::UpdateStage::Verifying => t.update_verifying.to_string(),
                            updater::UpdateStage::Installing => t.update_installing.to_string(),
                        };
                        let fill_pct = match stage {
                            updater::UpdateStage::Downloading => f32::from(percent.unwrap_or(35)),
                            updater::UpdateStage::Verifying | updater::UpdateStage::Installing => {
                                100.0
                            }
                        };
                        let progress_col = div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(rgb(palette.text_primary))
                                            .child(format!(
                                                "v{} → v{}",
                                                info.current_version, info.latest_version
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgb(palette.accent))
                                            .child(status_text),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(6.0))
                                    .rounded(px(99.0))
                                    .bg(rgb(palette.bg_surface_hover))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(gpui::relative(fill_pct / 100.0))
                                            .rounded(px(99.0))
                                            .bg(rgb(palette.accent)),
                                    ),
                            );
                        about_group =
                            about_group.child(self.cell_row(palette, false).child(progress_col));
                    }
                    UpdateCheckState::UpdateFailed { info, error } => {
                        let short_err: String = error.chars().take(120).collect();
                        let release_url = info.html_url.clone();
                        let retry_info = info.clone();
                        let fail_col = div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.danger))
                                    .child(format!("{}{short_err}", t.update_apply_failed_prefix)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id("btn-retry-in-app-update")
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .rounded(px(6.0))
                                            .bg(rgb(palette.accent))
                                            .text_size(px(12.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(rgb(palette.on_accent))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.start_in_app_update(retry_info.clone(), cx);
                                            }))
                                            .child(t.btn_retry_update),
                                    )
                                    .child(self.header_button(
                                        "btn-fallback-release-page",
                                        t.btn_release_page,
                                        false,
                                        palette,
                                        cx.listener(move |this, _, _, cx| {
                                            this.open_release_url(&release_url, cx);
                                        }),
                                    )),
                            );
                        about_group =
                            about_group.child(self.cell_row(palette, false).child(fail_col));
                    }
                    UpdateCheckState::Error(err) => {
                        let short_err: String = err.chars().take(120).collect();
                        about_group = about_group.child(
                            self.cell_row(palette, false).child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.danger))
                                    .child(format!("{}{short_err}", t.update_check_failed_prefix)),
                            ),
                        );
                    }
                }

                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(appearance_group)
                    .child(system_group)
                    .child(about_group)
            }
            ActiveDrawer::Update => {
                let modal_info = match &self.update_state {
                    UpdateCheckState::Available(info)
                    | UpdateCheckState::Updating { info, .. }
                    | UpdateCheckState::UpdateFailed { info, .. } => Some(info.clone()),
                    _ => None,
                };
                if let Some(info) = modal_info {
                    let release_url = info.html_url.clone();
                    let update_info = info.clone();
                    let can_direct_update =
                        info.installer_url.is_some() || info.portable_url.is_some();
                    let notes_lines: Vec<String> = info
                        .release_notes
                        .lines()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                        .collect();

                    let hero = div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .px(px(14.0))
                        .py(px(12.0))
                        .rounded(px(10.0))
                        .bg(rgb(palette.bg_surface_hover))
                        .border_1()
                        .border_color(rgb(palette.border))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    img("assets/icon.png")
                                        .w(px(32.0))
                                        .h(px(32.0))
                                        .flex_none()
                                        .object_fit(ObjectFit::Contain),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(rgb(palette.text_primary))
                                                .child(format!(
                                                    "OpenShellMenu v{}",
                                                    info.latest_version
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(rgb(palette.text_muted))
                                                .child(format!(
                                                    "v{} → v{}",
                                                    info.current_version, info.latest_version
                                                )),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(99.0))
                                .bg(rgba((palette.accent << 8) | 0x22))
                                .border_1()
                                .border_color(rgba((palette.accent << 8) | 0x55))
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(palette.accent))
                                .child(info.tag_name.clone()),
                        );

                    let mut notes_body = div()
                        .id("update-notes-scroll")
                        .w_full()
                        .max_h(px(260.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .px(px(14.0))
                        .py(px(12.0))
                        .rounded(px(10.0))
                        .bg(rgb(palette.bg_surface_hover))
                        .border_1()
                        .border_color(rgb(palette.border));

                    if notes_lines.is_empty() {
                        notes_body = notes_body.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgb(palette.text_muted))
                                .child(t.update_notes_empty),
                        );
                    } else {
                        for (idx, line) in notes_lines.into_iter().enumerate() {
                            if let Some(heading) = line.strip_prefix("### ") {
                                notes_body = notes_body.child(
                                    div()
                                        .when(idx > 0, |d| d.pt(px(6.0)))
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(palette.text_primary))
                                        .child(heading.to_string()),
                                );
                            } else if let Some(bullet) =
                                line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
                            {
                                notes_body = notes_body.child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_start()
                                        .gap(px(7.0))
                                        .child(
                                            div()
                                                .flex_none()
                                                .text_size(px(12.5))
                                                .text_color(rgb(palette.accent))
                                                .child("•"),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(12.5))
                                                .text_color(rgb(palette.text_primary))
                                                .child(bullet.trim().to_string()),
                                        ),
                                );
                            } else {
                                notes_body = notes_body.child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(rgb(palette.text_muted))
                                        .child(line),
                                );
                            }
                        }
                    }

                    let mut body = div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(hero)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .px(px(2.0))
                                        .text_size(px(12.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(palette.text_muted))
                                        .child(t.update_notes_heading),
                                )
                                .child(notes_body),
                        );

                    match &self.update_state {
                        UpdateCheckState::Updating { percent, stage, .. } => {
                            let status_text = match stage {
                                updater::UpdateStage::Downloading => match percent {
                                    Some(p) => format!("{} ({p}%)", t.update_downloading),
                                    None => t.update_downloading.to_string(),
                                },
                                updater::UpdateStage::Verifying => t.update_verifying.to_string(),
                                updater::UpdateStage::Installing => t.update_installing.to_string(),
                            };
                            let fill_pct = match stage {
                                updater::UpdateStage::Downloading => {
                                    f32::from(percent.unwrap_or(35))
                                }
                                updater::UpdateStage::Verifying
                                | updater::UpdateStage::Installing => 100.0,
                            };
                            body = body.child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .pt(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(rgb(palette.accent))
                                            .child(status_text),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(6.0))
                                            .rounded(px(99.0))
                                            .bg(rgb(palette.bg_surface_hover))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(gpui::relative(fill_pct / 100.0))
                                                    .rounded(px(99.0))
                                                    .bg(rgb(palette.accent)),
                                            ),
                                    ),
                            );
                        }
                        UpdateCheckState::UpdateFailed { error, .. } => {
                            let short_err: String = error.chars().take(140).collect();
                            body = body.child(
                                div()
                                    .px(px(10.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(rgba(0xe811_2318))
                                    .text_size(px(12.0))
                                    .text_color(rgb(palette.danger))
                                    .child(format!("{}{short_err}", t.update_apply_failed_prefix)),
                            );
                        }
                        _ => {}
                    }

                    let is_updating =
                        matches!(self.update_state, UpdateCheckState::Updating { .. });
                    let is_failed =
                        matches!(self.update_state, UpdateCheckState::UpdateFailed { .. });
                    let primary_label = if is_failed {
                        t.btn_retry_update
                    } else {
                        t.btn_download_update
                    };
                    body = body.child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(4.0))
                            .child(self.header_button(
                                "btn-modal-release-page",
                                t.btn_release_page,
                                false,
                                palette,
                                cx.listener(move |this, _, _, cx| {
                                    this.open_release_url(&release_url, cx);
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(self.header_button(
                                        "btn-modal-update-later",
                                        t.btn_update_later,
                                        false,
                                        palette,
                                        cx.listener(|this, _, _, cx| {
                                            this.active_drawer = ActiveDrawer::None;
                                            cx.notify();
                                        }),
                                    ))
                                    .when(can_direct_update && !is_updating, |el| {
                                        let info_for_click = update_info.clone();
                                        el.child(
                                            div()
                                                .id("btn-modal-download-update")
                                                .px(px(14.0))
                                                .py(px(6.0))
                                                .rounded(px(6.0))
                                                .bg(rgb(palette.accent))
                                                .text_size(px(12.5))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(rgb(palette.on_accent))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.start_in_app_update(
                                                        info_for_click.clone(),
                                                        cx,
                                                    );
                                                }))
                                                .child(primary_label),
                                        )
                                    }),
                            ),
                    );
                    body
                } else {
                    div()
                        .py(px(16.0))
                        .text_size(px(13.0))
                        .text_color(rgb(palette.text_muted))
                        .child(t.update_up_to_date)
                }
            }
        };

        let modal_title = match self.active_drawer {
            ActiveDrawer::None => "",
            ActiveDrawer::Diff => t.btn_preview_diff,
            ActiveDrawer::Backups => t.btn_backups,
            ActiveDrawer::Settings => t.btn_settings,
            ActiveDrawer::Update => t.update_modal_title,
        };
        let modal_width = 520.0;

        div()
            .id("modal-backdrop")
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .left_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x0000_0088))
            .occlude()
            .on_scroll(|_, _, cx| {
                cx.stop_propagation();
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.pending_backup_delete = None;
                    this.active_drawer = ActiveDrawer::None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("modal-card")
                    .w(px(modal_width))
                    .max_h(px(620.0))
                    .flex()
                    .flex_col()
                    .rounded(px(12.0))
                    .bg(surface)
                    .border_1()
                    .border_color(rgb(palette.border))
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(20.0))
                            .py(px(14.0))
                            .border_b_1()
                            .border_color(rgb(palette.border))
                            .child(
                                div().flex().items_center().gap(px(12.0)).child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(palette.text_primary))
                                        .child(modal_title),
                                ),
                            )
                            .child(
                                div()
                                    .id("btn-close-drawer")
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(palette.border))
                                    .text_size(px(15.0))
                                    .text_color(rgb(palette.text_primary))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pending_backup_delete = None;
                                        this.active_drawer = ActiveDrawer::None;
                                        cx.notify();
                                    }))
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .id("drawer-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p(px(20.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(body),
                    ),
            )
    }
}

impl Render for OpenShellMenuApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.prune_expired_toast();
        let palette = ThemePalette::for_mode(self.config.theme, self.config.surface_effect);
        let toast = self.toast.clone();

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.active_input.is_some() {
                        this.commit_active_input(cx);
                        cx.notify();
                    }
                }),
            )
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette.bg_canvas))
            .text_color(rgb(palette.text_primary))
            .child(self.render_header(palette, cx))
            .child(self.render_controls_bar(palette, cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_menu_studio(palette, cx)),
            )
            .when(self.active_drawer != ActiveDrawer::None, |el| {
                el.child(self.render_drawer(palette, cx))
            })
            .when_some(toast, |el, notice| {
                el.child(
                    div()
                        .absolute()
                        .top(px(56.0))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .items_start()
                        .child(
                            div()
                                .id("toast-dismiss")
                                .max_w(px(460.0))
                                .px(px(16.0))
                                .py(px(10.0))
                                .rounded(px(10.0))
                                .bg(rgb(palette.bg_surface_hover))
                                .border_1()
                                .border_color(rgb(palette.accent))
                                .shadow_md()
                                .text_size(px(13.0))
                                .text_color(rgb(palette.text_primary))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toast = None;
                                    cx.notify();
                                }))
                                .child(notice.message),
                        ),
                )
            })
    }
}

fn scene_short_name(scene: &SceneFilter, lang: Language) -> String {
    match (scene, lang) {
        (SceneFilter::Desktop, Language::ZhCn) => "桌面".to_string(),
        (SceneFilter::Dir, Language::ZhCn) => "文件夹".to_string(),
        (SceneFilter::File, Language::ZhCn) => "文件".to_string(),
        (SceneFilter::Image, Language::ZhCn) => "图片".to_string(),
        (SceneFilter::Desktop, Language::EnUs) => "Desktop".to_string(),
        (SceneFilter::Dir, Language::EnUs) => "Folder".to_string(),
        (SceneFilter::File, Language::EnUs) => "File".to_string(),
        (SceneFilter::Image, Language::EnUs) => "Image".to_string(),
        (SceneFilter::CustomExt(ext), _) => {
            format!(".{}", ext.trim().trim_start_matches('.'))
        }
        (SceneFilter::All, Language::ZhCn) => "全部".to_string(),
        (SceneFilter::All, Language::EnUs) => "All".to_string(),
    }
}

fn format_visibility_scope_toast(
    item: &openshellmenu::model::MenuItem,
    name: &str,
    hide: bool,
    active_scene: &SceneFilter,
    lang: Language,
) -> String {
    let shared = studio_view::shared_clsid_scenes(item);
    if !shared.is_empty() {
        let sep = if lang == Language::ZhCn { "、" } else { ", " };
        let list: Vec<String> = shared.iter().map(|s| scene_short_name(s, lang)).collect();
        let joined = list.join(sep);
        return match (hide, lang) {
            (true, Language::ZhCn) => {
                format!("已隐藏「{name}」（Windows 机制将同步影响：{joined}）")
            }
            (false, Language::ZhCn) => {
                format!("已恢复「{name}」（将同步恢复：{joined}）")
            }
            (true, Language::EnUs) => {
                format!("Hidden '{name}' (Windows CLSID syncs across: {joined})")
            }
            (false, Language::EnUs) => {
                format!("Restored '{name}' (syncs across: {joined})")
            }
        };
    }
    let scene_label = item.scenes.first().map_or_else(
        || scene_short_name(active_scene, lang),
        |s| scene_short_name(s, lang),
    );
    match (hide, lang) {
        (true, Language::ZhCn) => format!("仅在「{scene_label}」隐藏「{name}」"),
        (false, Language::ZhCn) => format!("仅在「{scene_label}」恢复「{name}」"),
        (true, Language::EnUs) => format!("Hidden '{name}' in {scene_label} only"),
        (false, Language::EnUs) => format!("Restored '{name}' in {scene_label} only"),
    }
}

fn capture_native_backup_state(
    currently_blocked: &std::collections::HashMap<String, String>,
    classic_before: &blocked_reg::ClassicVerbSnapshot,
    shell_new_before: &shell_new_reg::ShellNewSnapshot,
) -> NativeBackupState {
    let blocked_clsids: std::collections::BTreeMap<String, String> = currently_blocked
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut classic_disabled_keys: Vec<String> =
        classic_before.hkcu_disabled.iter().cloned().collect();
    classic_disabled_keys.sort();
    let mut disabled_shell_new_exts: Vec<String> = shell_new_before
        .by_ext
        .iter()
        .filter(|(_, locs)| !locs.is_empty() && locs.iter().all(|l| l.is_disabled))
        .map(|(ext, _)| ext.clone())
        .collect();
    disabled_shell_new_exts.sort();
    NativeBackupState {
        blocked_clsids,
        classic_disabled_keys,
        disabled_shell_new_exts,
    }
}

fn summarize_backup_changes(
    blocked: &[blocked_reg::BlockedChange],
    classic: &[blocked_reg::ClassicVerbChange],
    shell_new: &[shell_new_reg::ShellNewChange],
    open_with_count: usize,
) -> (String, String) {
    let mut hidden_names: Vec<String> = Vec::new();
    let mut shown_names: Vec<String> = Vec::new();
    for ch in blocked {
        if ch.block {
            hidden_names.push(ch.label.clone());
        } else {
            shown_names.push(ch.label.clone());
        }
    }
    for ch in classic {
        if ch.hide {
            hidden_names.push(ch.label.clone());
        } else {
            shown_names.push(ch.label.clone());
        }
    }
    for ch in shell_new {
        if ch.hide {
            hidden_names.push(format!("新建·{}", ch.label));
        } else {
            shown_names.push(format!("新建·{}", ch.label));
        }
    }

    let join_preview = |names: &[String], sep: &str, ellipsis: &str| -> String {
        if names.len() <= 3 {
            names.join(sep)
        } else {
            format!("{}{ellipsis}", names[..3].join(sep))
        }
    };

    let mut zh_parts: Vec<String> = Vec::new();
    let mut en_parts: Vec<String> = Vec::new();
    if !hidden_names.is_empty() {
        zh_parts.push(format!(
            "隐藏：{}",
            join_preview(&hidden_names, "、", " 等")
        ));
        en_parts.push(format!("Hide: {}", join_preview(&hidden_names, ", ", "…")));
    }
    if !shown_names.is_empty() {
        zh_parts.push(format!("恢复：{}", join_preview(&shown_names, "、", " 等")));
        en_parts.push(format!(
            "Restore: {}",
            join_preview(&shown_names, ", ", "…")
        ));
    }
    if open_with_count > 0 {
        zh_parts.push(format!("打开方式变更 {open_with_count} 项"));
        en_parts.push(format!("{open_with_count} OpenWith changes"));
    }

    let zh = if zh_parts.is_empty() {
        "菜单配置快照".to_string()
    } else {
        zh_parts.join(" · ")
    };
    let en = if en_parts.is_empty() {
        "Context menu snapshot".to_string()
    } else {
        en_parts.join(" · ")
    };
    (zh, en)
}
