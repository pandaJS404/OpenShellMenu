//! Core data models for OpenShellMenu configuration and menu state.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Current JSON configuration schema version supported by this build.
pub const SCHEMA_VERSION: u32 = 1;

/// Display mode for an individual context menu or OpenWith item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MenuVisibility {
    /// Keep the entry visible directly at the top level.
    #[default]
    Show,
    /// Move/fold the entry into a custom submenu group.
    Group,
    /// Hide the entry from the menu (reversible).
    Hide,
}

/// Runtime visibility probe outcome reported by the isolated `osm-probe.exe` helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeState {
    /// Probe confirmed the extension displays itself in this context.
    Visible,
    /// Probe confirmed the extension hides itself (`ECS_HIDDEN` or 0 menu items).
    Hidden,
    /// Probe confirmed the extension is disabled (`ECS_DISABLED`).
    Disabled,
    /// Probe timed out, crashed, or could not instantiate the COM class.
    Unknown,
}

/// Origin source tag for a menu item or OpenWith entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemSource {
    /// Managed or discovered from Nilesoft `shell.nss`.
    ShellNss,
    /// User-scoped registry entry (`HKCU`).
    Hkcu,
    /// System/machine-scoped registry entry (`HKLM`) that cannot be modified directly.
    HklmProtected,
}

impl ItemSource {
    /// Returns whether this source is protected from direct destructive modification.
    #[must_use]
    pub const fn is_protected(self) -> bool {
        matches!(self, Self::HklmProtected)
    }
}

/// Protection metadata explaining why an item cannot be safely deleted or overridden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtectionInfo {
    /// Short origin identifier (e.g., `"HKLM\\SOFTWARE\\Classes"`, `"Lenovo App Store"`).
    pub origin: String,
    /// Human-readable reason shown in red in the UI.
    pub reason_zh: String,
    /// English explanation shown in red in the UI.
    pub reason_en: String,
}

/// Scene filter matching Nilesoft Shell `type` contexts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SceneFilter {
    /// All scenes combined.
    #[default]
    All,
    /// Image files (`.png`, `.jpg`, `.jpeg`, `.webp`, `.bmp`, `.gif`, etc.).
    Image,
    /// Regular files.
    File,
    /// Directories / folders.
    Dir,
    /// Desktop background context menu.
    Desktop,
    /// User-defined file extension filter (without leading dot, lowercase).
    CustomExt(String),
}

impl SceneFilter {
    /// Returns the Nilesoft Shell `type` clause used when generating rules.
    #[must_use]
    pub fn to_nss_type(&self) -> String {
        match self {
            Self::All => "*".to_string(),
            Self::Image => "file.image".to_string(),
            Self::File => "file".to_string(),
            Self::Dir => "dir".to_string(),
            Self::Desktop => "desktop".to_string(),
            Self::CustomExt(ext) => {
                let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
                if normalized.is_empty() {
                    "file".to_string()
                } else {
                    format!("file.{}", normalized)
                }
            }
        }
    }

    /// Returns the normalized per-scene key used for live `osm-probe.exe` state and ordering maps.
    #[must_use]
    pub fn probe_key(&self) -> String {
        match self {
            Self::All => "all".to_string(),
            Self::Desktop => "desktop".to_string(),
            Self::Dir => "dir".to_string(),
            Self::File => "file".to_string(),
            Self::Image => "image".to_string(),
            Self::CustomExt(ext) => {
                let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
                if normalized.is_empty() {
                    "file".to_string()
                } else {
                    format!(".{normalized}")
                }
            }
        }
    }
}

/// Status filter chip selection in the main workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StatusFilter {
    /// Show all entries regardless of visibility.
    #[default]
    All,
    /// Show only visible (`Show`) entries.
    Shown,
    /// Show only grouped (`Group`) entries.
    Grouped,
    /// Show only hidden (`Hide`) entries.
    Hidden,
    /// Show only `Protected` / `HklmProtected` entries.
    Protected,
}

/// Windows 11 top quick-action toolbar buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolbarAction {
    /// Cut command button.
    Cut,
    /// Copy command button.
    Copy,
    /// Rename command button.
    Rename,
    /// Share command button.
    Share,
    /// Delete command button.
    Delete,
}

impl ToolbarAction {
    /// Returns all five Windows 11 top toolbar actions in canonical display order.
    #[must_use]
    pub const fn all() -> [Self; 5] {
        [
            Self::Cut,
            Self::Copy,
            Self::Rename,
            Self::Share,
            Self::Delete,
        ]
    }

    /// Returns the Nilesoft Shell `find` identifier matching this toolbar button.
    #[must_use]
    pub const fn nss_find_id(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Copy => "copy",
            Self::Rename => "rename",
            Self::Share => "share",
            Self::Delete => "delete",
        }
    }
}

/// Independent toggle flags for the Windows 11 top 5 toolbar buttons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolbarConfig {
    /// Show Cut button.
    pub cut: bool,
    /// Show Copy button.
    pub copy: bool,
    /// Show Rename button.
    pub rename: bool,
    /// Show Share button.
    pub share: bool,
    /// Show Delete button.
    pub delete: bool,
}

impl Default for ToolbarConfig {
    fn default() -> Self {
        Self {
            cut: true,
            copy: true,
            rename: true,
            share: true,
            delete: true,
        }
    }
}

impl ToolbarConfig {
    /// Returns whether the given toolbar action is currently enabled (shown).
    #[must_use]
    pub const fn is_enabled(&self, action: ToolbarAction) -> bool {
        match action {
            ToolbarAction::Cut => self.cut,
            ToolbarAction::Copy => self.copy,
            ToolbarAction::Rename => self.rename,
            ToolbarAction::Share => self.share,
            ToolbarAction::Delete => self.delete,
        }
    }

    /// Sets the visibility of a given toolbar action.
    pub fn set_enabled(&mut self, action: ToolbarAction, enabled: bool) {
        match action {
            ToolbarAction::Cut => self.cut = enabled,
            ToolbarAction::Copy => self.copy = enabled,
            ToolbarAction::Rename => self.rename = enabled,
            ToolbarAction::Share => self.share = enabled,
            ToolbarAction::Delete => self.delete = enabled,
        }
    }
}

/// Direction used when reordering a [`CustomGroup`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupDirection {
    /// Move the group one position earlier.
    Up,
    /// Move the group one position later.
    Down,
}

/// User-defined submenu group used when items are set to [`MenuVisibility::Group`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomGroup {
    /// Stable group identifier.
    pub id: String,
    /// Display name shown in the context menu and UI.
    pub name: String,
    /// Relative ordering (lower values appear earlier).
    pub order: usize,
}

/// A child command nested under a cascading context-menu parent item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuChildItem {
    /// Stable identifier scoped under the parent item.
    pub id: String,
    /// Raw registry subkey name.
    pub raw_key: String,
    /// Friendly display name (Chinese).
    pub display_zh: String,
    /// Friendly display name (English).
    pub display_en: String,
    /// Current visibility setting (`Show` or `Hide`).
    pub visibility: MenuVisibility,
}

/// A scanned or managed primary context-menu entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuItem {
    /// Stable unique identifier (registry key name or canonical rule id).
    pub id: String,
    /// Raw command/key name discovered from registry or `shell.nss`.
    pub raw_key: String,
    /// Friendly localized display name (Chinese).
    pub display_zh: String,
    /// Friendly localized display name (English).
    pub display_en: String,
    /// Category label (Chinese).
    pub category_zh: String,
    /// Category label (English).
    pub category_en: String,
    /// Origin source of the item.
    pub source: ItemSource,
    /// Scenes in which this item appears.
    pub scenes: Vec<SceneFilter>,
    /// Current three-state visibility setting.
    pub visibility: MenuVisibility,
    /// Optional target [`CustomGroup::id`] when `visibility == MenuVisibility::Group`.
    pub group_id: Option<String>,
    /// Optional protection info if the entry comes from locked `HKLM` / Store injection.
    pub protection: Option<ProtectionInfo>,
    /// True when Windows 11 places this classic entry inside "Show more options".
    #[serde(default)]
    pub in_more_options: bool,
    /// True when visibility is decided dynamically at runtime by COM / ExplorerCommand callbacks
    /// (e.g., `shellex\ContextMenuHandlers`, `CommandStateSync`, or conditional AppX extensions).
    #[serde(default)]
    pub is_dynamic: bool,
    /// Optional COM CLSID used by the isolated `osm-probe.exe` helper.
    #[serde(default)]
    pub probe_clsid: Option<String>,
    /// Optional probe kind (`"explorer"` for `IExplorerCommand`, `"context"` for `IContextMenu`).
    #[serde(default)]
    pub probe_kind: Option<String>,
    /// Optional runtime visibility result from `osm-probe.exe`.
    #[serde(default)]
    pub runtime_state: Option<RuntimeState>,
    /// Optional nested submenu commands discovered under cascading `shell` keys.
    #[serde(default)]
    pub children: Vec<MenuChildItem>,
    /// Optional local cached PNG icon path extracted from Windows registry / AppX metadata.
    #[serde(default)]
    pub icon_path: Option<String>,
    /// Per-scene runtime visibility states reported directly by `osm-probe.exe`
    /// (keyed by [`SceneFilter::probe_key`], e.g. `"desktop"`, `"dir"`, `"file"`, `"image"`, `".psd"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scene_states: BTreeMap<String, RuntimeState>,
    /// Per-scene `(tier, rank)` ordering measured live from Windows `IContextMenu::QueryContextMenu`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scene_order: BTreeMap<String, (u8, u16)>,
}

/// An entry under the right-hand "Open with →" submenu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenWithEntry {
    /// Stable identifier (typically executable name or ProgID).
    pub id: String,
    /// Raw registry value or ProgID name.
    pub raw_name: String,
    /// Friendly display name (Chinese).
    pub display_zh: String,
    /// Friendly display name (English).
    pub display_en: String,
    /// Registry subkey scope (e.g., `OpenWithList`, `OpenWithProgids`, `AppX`).
    pub registry_scope: String,
    /// Associated file extension (e.g., `.png`, `.jpg`, `*`).
    pub extension: String,
    /// Source tag (`Hkcu` or `HklmProtected`).
    pub source: ItemSource,
    /// Current visibility setting (Show / Group / Hide).
    pub visibility: MenuVisibility,
    /// Optional target group ID when folded.
    pub group_id: Option<String>,
    /// Protection reason when direct modification is unsafe or unsupported.
    pub protection: Option<ProtectionInfo>,
    /// Optional local PNG path of the extracted Windows app/executable icon.
    #[serde(default)]
    pub icon_path: Option<String>,
}

/// User-defined quick action shortcut generated inside the managed `shell.nss` block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomShortcut {
    /// Stable unique identifier.
    pub id: String,
    /// Menu label shown to the user.
    pub title: String,
    /// Command executable path or shell name (e.g., `ViewRS.exe`, `wt.exe`, `code`).
    pub command: String,
    /// Argument template (e.g., `@sel.path`).
    pub args: String,
    /// Scene scope where this shortcut appears.
    pub scene: SceneFilter,
    /// Whether this shortcut is currently active.
    pub enabled: bool,
}

impl CustomShortcut {
    /// Returns the built-in preset shortcuts shipped with OpenShellMenu v0.1.0.
    /// Disabled by default so fresh installs never inject unrequested menu items.
    #[must_use]
    pub fn presets() -> Vec<Self> {
        vec![
            Self {
                id: "preset_viewrs".to_string(),
                title: "用 ViewRS 打开图片".to_string(),
                command: "ViewRS.exe".to_string(),
                args: "\"@sel.path\"".to_string(),
                scene: SceneFilter::Image,
                enabled: false,
            },
            Self {
                id: "preset_terminal".to_string(),
                title: "在终端打开".to_string(),
                command: "wt.exe".to_string(),
                args: "-d \"@sel.dir\"".to_string(),
                scene: SceneFilter::Dir,
                enabled: false,
            },
            Self {
                id: "preset_vscode".to_string(),
                title: "用 VS Code 打开".to_string(),
                command: "code".to_string(),
                args: "\"@sel.path\"".to_string(),
                scene: SceneFilter::File,
                enabled: false,
            },
        ]
    }
}

/// Visual theme selection matching the Gemini design tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// Gemini Dark Matte (`#131314` / `#1E1F20` / `#2F3133` / `#8AB4F8`).
    #[default]
    DarkMatte,
    /// Light Minimal (`#F8F9FA` / `#FFFFFF` / `#DADCE0` / `#1A73E8`).
    LightMinimal,
}

/// Surface effect mode bridging high-contrast matte defaults and Liquid Glass UI v2 acrylic options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceEffect {
    /// Default high-contrast opaque matte surface.
    #[default]
    Matte,
    /// Subtle frosted acrylic blur (`effect = acrylic`).
    Acrylic,
    /// Liquid Glass inspired translucent layered lens parameters (`effect = mica/acrylic`).
    LiquidGlass,
}

/// Supported interface languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Simplified Chinese.
    #[default]
    ZhCn,
    /// English (US).
    EnUs,
}

/// Which backend applies context-menu visibility changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MenuBackend {
    /// Preserve native Windows 11 menu ("Show more options" intact) using
    /// per-user `HKCU\...\Shell Extensions\Blocked`. Zero third-party engine, zero UAC.
    #[default]
    NativeWin11,
    /// Optional Nilesoft Shell engine (`shell.nss`) that replaces the full menu
    /// to support custom folding groups, Shift reveal-all, and top icon bar toggles.
    NilesoftShell,
}

/// Complete persisted configuration document for OpenShellMenu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    /// Schema version checked on JSON import.
    pub schema_version: u32,
    /// Active UI language.
    pub language: Language,
    /// Active color theme.
    pub theme: ThemeMode,
    /// Surface effect mode (defaults to high-contrast matte).
    pub surface_effect: SurfaceEffect,
    /// Whether Shift + Right-Click temporarily reveals all hidden items.
    pub shift_show_all: bool,
    /// Whether the app should request elevation on launch by default.
    pub always_run_as_admin: bool,
    /// Windows 11 top 5 toolbar button visibility flags.
    pub toolbar: ToolbarConfig,
    /// Custom submenu groups for folded items.
    pub groups: Vec<CustomGroup>,
    /// Primary context menu items.
    pub items: Vec<MenuItem>,
    /// Right-hand OpenWith submenu items.
    pub open_with_items: Vec<OpenWithEntry>,
    /// User-defined custom quick shortcuts.
    pub shortcuts: Vec<CustomShortcut>,
    /// Custom file extensions added by the user for scene filtering.
    pub custom_extensions: Vec<String>,
    /// Optional user-specified Nilesoft Shell engine directory override.
    #[serde(default)]
    pub engine_dir: Option<String>,
    /// Active backend mode (defaults to native Windows 11 `HKCU` CLSID blocking).
    #[serde(default)]
    pub backend: MenuBackend,
    /// Unix timestamp (seconds) of the last successful update check for 7-day auto-check throttling.
    #[serde(default)]
    pub last_update_check_ts: Option<i64>,
    /// Persisted pre-hide `HKCU\...\OpenWithList` MRU snapshots so hidden entries remain
    /// restorable across app restarts.
    #[serde(default)]
    pub open_with_mru_baselines: Vec<crate::openwith_reg::OpenWithListSnapshot>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            language: Language::ZhCn,
            theme: ThemeMode::DarkMatte,
            surface_effect: SurfaceEffect::Matte,
            shift_show_all: true,
            always_run_as_admin: false,
            toolbar: ToolbarConfig::default(),
            groups: vec![
                CustomGroup {
                    id: "group_more".to_string(),
                    name: "更多工具".to_string(),
                    order: 0,
                },
                CustomGroup {
                    id: "group_media".to_string(),
                    name: "图像与媒体".to_string(),
                    order: 1,
                },
            ],
            items: Vec::new(),
            open_with_items: Vec::new(),
            shortcuts: CustomShortcut::presets(),
            custom_extensions: vec!["webp".to_string(), "psd".to_string()],
            engine_dir: None,
            backend: MenuBackend::NativeWin11,
            last_update_check_ts: None,
            open_with_mru_baselines: Vec::new(),
        }
    }
}

impl AppConfig {
    /// Returns the display name of a group by ID, if it exists.
    #[must_use]
    pub fn group_name(&self, group_id: &str) -> Option<&str> {
        self.groups
            .iter()
            .find(|group| group.id == group_id)
            .map(|group| group.name.as_str())
    }

    /// Adds a new custom group and returns its generated ID, or `None` if `name` is blank.
    #[must_use]
    pub fn add_group(&mut self, name: &str) -> Option<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let next_order = self.groups.len();
        let mut idx = next_order + 1;
        let unique_id = loop {
            let candidate = format!("group_{idx}");
            if !self.groups.iter().any(|g| g.id == candidate) {
                break candidate;
            }
            idx += 1;
        };
        self.groups.push(CustomGroup {
            id: unique_id.clone(),
            name: trimmed.to_string(),
            order: next_order,
        });
        Some(unique_id)
    }

    /// Renames an existing custom group. Returns `true` if updated.
    pub fn rename_group(&mut self, group_id: &str, new_name: &str) -> bool {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return false;
        }
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == group_id) {
            group.name = trimmed.to_string();
            return true;
        }
        false
    }

    /// Deletes a custom group and resets items referencing it back to `Show`.
    pub fn delete_group(&mut self, group_id: &str) -> bool {
        let before = self.groups.len();
        self.groups.retain(|g| g.id != group_id);
        if self.groups.len() == before {
            return false;
        }
        for (idx, group) in self.groups.iter_mut().enumerate() {
            group.order = idx;
        }
        for item in &mut self.items {
            if item.group_id.as_deref() == Some(group_id) {
                item.group_id = None;
                if item.visibility == MenuVisibility::Group {
                    item.visibility = MenuVisibility::Show;
                }
            }
        }
        for entry in &mut self.open_with_items {
            if entry.group_id.as_deref() == Some(group_id) {
                entry.group_id = None;
                if entry.visibility == MenuVisibility::Group {
                    entry.visibility = MenuVisibility::Show;
                }
            }
        }
        true
    }

    /// Moves a custom group one position [`GroupDirection::Up`] or [`GroupDirection::Down`].
    pub fn move_group(&mut self, group_id: &str, direction: GroupDirection) -> bool {
        let Some(pos) = self.groups.iter().position(|g| g.id == group_id) else {
            return false;
        };
        let target = match direction {
            GroupDirection::Up => {
                if pos == 0 {
                    return false;
                }
                pos - 1
            }
            GroupDirection::Down => {
                if pos + 1 >= self.groups.len() {
                    return false;
                }
                pos + 1
            }
        };
        self.groups.swap(pos, target);
        for (idx, group) in self.groups.iter_mut().enumerate() {
            group.order = idx;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AppConfig, CustomShortcut, GroupDirection, ItemSource, MenuItem, MenuVisibility,
        OpenWithEntry, SceneFilter, ToolbarAction, ToolbarConfig,
    };

    #[test]
    fn toolbar_toggle_updates_individual_buttons() {
        let mut toolbar = ToolbarConfig::default();
        assert!(
            toolbar.is_enabled(ToolbarAction::Cut),
            "Cut should default to enabled"
        );
        toolbar.set_enabled(ToolbarAction::Share, false);
        assert!(
            !toolbar.is_enabled(ToolbarAction::Share),
            "Share should be disabled after toggle"
        );
        assert!(
            toolbar.is_enabled(ToolbarAction::Delete),
            "Delete should remain enabled"
        );
    }

    #[test]
    fn group_crud_and_reorder_preserve_consistency() {
        let mut config = AppConfig::default();
        let new_id = config
            .add_group("开发工具")
            .expect("non-empty group name succeeds");
        assert!(config.rename_group(&new_id, "开发者工具"));
        assert_eq!(config.group_name(&new_id), Some("开发者工具"));
        assert!(
            config.move_group(&new_id, GroupDirection::Up),
            "expected move_group Up to succeed for {new_id}"
        );
        assert_eq!(config.groups[1].id, new_id);

        config.items.push(MenuItem {
            id: "test_item".to_string(),
            raw_key: "Code".to_string(),
            display_zh: "用 Code 打开".to_string(),
            display_en: "Open with Code".to_string(),
            category_zh: "开发".to_string(),
            category_en: "Development".to_string(),
            source: ItemSource::ShellNss,
            scenes: vec![SceneFilter::File],
            visibility: MenuVisibility::Group,
            group_id: Some(new_id.clone()),
            protection: None,
            in_more_options: false,
            is_dynamic: false,
            probe_clsid: None,
            probe_kind: None,
            runtime_state: None,
            children: Vec::new(),
            icon_path: None,
            scene_states: std::collections::BTreeMap::new(),
            scene_order: std::collections::BTreeMap::new(),
        });

        config.open_with_items.push(OpenWithEntry {
            id: "test_ow".to_string(),
            raw_name: "code.exe".to_string(),
            display_zh: "VS Code".to_string(),
            display_en: "VS Code".to_string(),
            registry_scope: "OpenWithList".to_string(),
            extension: ".rs".to_string(),
            source: ItemSource::Hkcu,
            visibility: MenuVisibility::Group,
            group_id: Some(new_id.clone()),
            protection: None,
            icon_path: None,
        });

        assert!(
            config.delete_group(&new_id),
            "expected delete_group to remove {new_id}"
        );
        assert_eq!(config.items[0].visibility, MenuVisibility::Show);
        assert_eq!(config.items[0].group_id, None);
        assert_eq!(config.open_with_items[0].visibility, MenuVisibility::Show);
        assert_eq!(config.open_with_items[0].group_id, None);
    }

    #[test]
    fn preset_shortcuts_include_viewrs_terminal_vscode() {
        let presets = CustomShortcut::presets();
        assert_eq!(presets.len(), 3);
        let titles: Vec<&str> = presets.iter().map(|s| s.title.as_str()).collect();
        assert!(titles.contains(&"用 ViewRS 打开图片"));
        assert!(titles.contains(&"在终端打开"));
        assert!(titles.contains(&"用 VS Code 打开"));
    }

    #[test]
    fn scene_filter_normalizes_custom_extension() {
        let scene = SceneFilter::CustomExt("  .PSD ".to_string());
        assert_eq!(scene.to_nss_type(), "file.psd");
    }

    #[test]
    fn add_group_rejects_blank_and_avoids_id_collisions() {
        let mut config = AppConfig::default();
        assert_eq!(config.add_group(""), None);
        assert_eq!(config.add_group("   \t\n "), None);

        let id_a = config.add_group("工具A").expect("valid name");
        let id_b = config.add_group("工具B").expect("valid name");
        assert_ne!(id_a, id_b);
        assert!(config.delete_group(&id_a));
        let id_c = config.add_group("工具C").expect("valid name");
        assert_ne!(
            id_c, id_b,
            "regenerated group ID must not collide with surviving groups"
        );
    }
}
