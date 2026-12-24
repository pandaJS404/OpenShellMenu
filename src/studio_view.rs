//! Pure, testable view-model builder for the dual-card Windows 11 Studio UI.
//!
//! Centralizes primary vs. "Show more options" filtering, deduplication, Windows-accurate
//! PackagedCom handling, and layer-scoped hidden lists so every scene can be verified by
//! automated unit tests rather than manual eyeballing.

use std::collections::HashSet;

use crate::blocked_reg::{self, ClassicVerbSnapshot};
use crate::model::{MenuItem, MenuVisibility, RuntimeState, SceneFilter, StatusFilter};
use crate::scanner;

/// Computed item lists for the active scene and menu layer (`primary` vs `Show more options`).
#[derive(Debug, Clone)]
pub struct StudioView {
    /// Items shown on the primary Windows 11 context menu.
    pub shown_primary: Vec<MenuItem>,
    /// Items shown inside the classic "Show more options" menu.
    pub shown_classic: Vec<MenuItem>,
    /// Conditional / dynamic extensions for the active layer.
    pub dynamic_items: Vec<MenuItem>,
    /// User-hidden items belonging to the active layer.
    pub hidden_items: Vec<MenuItem>,
    /// System/vendor-hidden or Shift-only items belonging to the active layer.
    pub system_hidden_items: Vec<MenuItem>,
}

/// Returns `true` when `item` is a Windows 11 modern AppX `PackagedCom` (`IExplorerCommand`) verb.
#[must_use]
fn is_appx_modern_verb(item: &MenuItem) -> bool {
    item.id.starts_with("appx_")
        && item.probe_kind.as_deref() == Some("explorer")
        && !item.in_more_options
}

/// Returns `true` for AppX `PackagedCom` verbs that Windows 11 still renders in
/// "Show more options" even when blocked in `HKCU\...\Shell Extensions\Blocked`
/// (which only hides them in the primary modern menu).
///
/// Uses the universal Windows 11 `PackagedCom` rule driven by live `osm-probe.exe`
/// per-scene state rather than hardcoded per-PC app allowlists.
#[must_use]
pub fn is_appx_always_in_dir_classic(item: &MenuItem, scene: &SceneFilter) -> bool {
    if !is_appx_modern_verb(item) {
        return false;
    }
    if matches!(scene, SceneFilter::Desktop | SceneFilter::All) {
        return false;
    }
    let scene_key = scene.probe_key();
    // On `Image`, Windows 11's classic `.jpg` menu includes image-specific AppX verbs plus
    // whatever `QueryContextMenu` returned for that image; blocked `*`-only verbs omitted by
    // `QueryContextMenu` do not appear there.
    if matches!(scene, SceneFilter::Image)
        && item.visibility == MenuVisibility::Hide
        && !item.scenes.contains(&SceneFilter::Image)
        && !item.scene_order.contains_key(&scene_key)
    {
        return false;
    }
    match item.scene_states.get(&scene_key) {
        Some(RuntimeState::Hidden) => false,
        Some(RuntimeState::Visible) => true,
        Some(RuntimeState::Disabled | RuntimeState::Unknown) | None => !item.is_dynamic,
    }
}

/// Computes the `(tier, rank, label)` sort key for an item in the classic "Show more options"
/// menu, preferring the live `IContextMenu::QueryContextMenu` order reported by `osm-probe.exe`.
#[must_use]
pub fn classic_sort_key(item: &MenuItem, scene: &SceneFilter) -> (u8, u16, String) {
    let scene_key = scene.probe_key();
    let k = item.raw_key.trim().to_ascii_lowercase();
    let label = item.display_zh.trim().to_ascii_lowercase();

    // `Properties` is always the final tier in Windows Explorer classic menus.
    if matches!(
        k.as_str(),
        "dir_properties" | "file_properties" | "properties"
    ) {
        return (250, 0, label);
    }

    // DefView-injected built-ins sit above/alongside `QueryContextMenu` items in Windows Explorer.
    if matches!(scene, SceneFilter::Desktop) {
        if let Some(rank) = match k.as_str() {
            "view" => Some(0),
            "sort_by" => Some(1),
            "refresh" => Some(2),
            _ => None,
        } {
            return (0, rank, label);
        }
        if let Some(&(tier, rank)) = item.scene_order.get(&scene_key) {
            return (tier.saturating_add(1), rank, label);
        }
        return scanner::win_classic_desktop_sort_key(item);
    }
    if matches!(scene, SceneFilter::Dir) {
        if let Some(rank) = match k.as_str() {
            "dir_open" => Some(0),
            "open_new_tab" => Some(1),
            "open_new_window" => Some(2),
            _ => None,
        } {
            return (0, rank, label);
        }
        // PackagedCom AppX verbs sit directly below Open/New Tab/New Window in Windows 11 Dir classic.
        if is_appx_modern_verb(item) && !item.scene_order.contains_key(&scene_key) {
            let (_, fb_rank, _) = scanner::win_classic_dir_sort_key(item);
            return (0, 3u16.saturating_add(fb_rank), label);
        }
        if let Some(&(tier, rank)) = item.scene_order.get(&scene_key) {
            let shifted_rank = if tier == 0 {
                rank.saturating_add(20)
            } else {
                rank
            };
            return (tier, shifted_rank, label);
        }
    }
    if matches!(scene, SceneFilter::Image) {
        if k == "file_open" {
            return (0, 0, label);
        }
        if is_appx_modern_verb(item) && !item.scene_order.contains_key(&scene_key) {
            let (_, fb_rank, _) = scanner::win_classic_image_sort_key(item);
            return (0, 1u16.saturating_add(fb_rank), label);
        }
        if let Some(&(tier, rank)) = item.scene_order.get(&scene_key) {
            let shifted_rank = if tier == 0 {
                rank.saturating_add(20)
            } else {
                rank
            };
            return (tier, shifted_rank, label);
        }
    }
    if let Some(&(tier, rank)) = item.scene_order.get(&scene_key) {
        return (tier, rank.saturating_mul(2), label);
    }
    let (fb_tier, fb_rank, fb_label) = match scene {
        SceneFilter::Desktop => scanner::win_classic_desktop_sort_key(item),
        SceneFilter::Dir => scanner::win_classic_dir_sort_key(item),
        SceneFilter::Image => scanner::win_classic_image_sort_key(item),
        SceneFilter::File | SceneFilter::CustomExt(_) => scanner::win_classic_file_sort_key(item),
        SceneFilter::All => scanner::win_menu_sort_key(item, scene),
    };
    let adjusted_rank = if k == "classic_rename" {
        u16::MAX - 1
    } else {
        fb_rank.saturating_mul(2).saturating_add(1)
    };
    (fb_tier, adjusted_rank, fb_label)
}

/// Returns `true` when `item` belongs to a Windows OS COM handler that Explorer never
/// displays on `scene` (e.g. legacy `Sharing` = "Give access to" is folder-only, while
/// `ModernSharing` = "Share" is file/image-only).
fn is_os_wrong_scene_for(item: &MenuItem, scene: &SceneFilter) -> bool {
    let k = item.raw_key.trim().to_ascii_lowercase();
    match scene {
        SceneFilter::Desktop => matches!(k.as_str(), "sharing" | "modernsharing"),
        SceneFilter::Dir => matches!(k.as_str(), "modernsharing"),
        SceneFilter::File | SceneFilter::Image | SceneFilter::CustomExt(_) => {
            matches!(k.as_str(), "sharing")
        }
        _ => false,
    }
}

/// Returns the ordered list of user-facing scenes where toggling a shared CLSID item will
/// take effect simultaneously under Windows's global `HKCU\...\Shell Extensions\Blocked` list.
///
/// Returns an empty `Vec` for per-scene classic `shell` verbs (controlled independently per
/// scene) and for CLSID extensions that only apply to a single scene.
#[must_use]
pub fn shared_clsid_scenes(item: &MenuItem) -> Vec<SceneFilter> {
    if item
        .probe_clsid
        .as_deref()
        .and_then(blocked_reg::normalize_clsid)
        .is_none()
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    for scene in [
        SceneFilter::Desktop,
        SceneFilter::Dir,
        SceneFilter::File,
        SceneFilter::Image,
    ] {
        let applies = match scene {
            SceneFilter::Image => item
                .scenes
                .iter()
                .any(|s| matches!(s, SceneFilter::Image | SceneFilter::File)),
            ref other => item.scenes.contains(other),
        };
        if !applies || is_os_wrong_scene_for(item, &scene) {
            continue;
        }
        if item.scene_states.get(&scene.probe_key()) == Some(&RuntimeState::Hidden) {
            continue;
        }
        out.push(scene);
    }
    if out.len() >= 2 {
        out
    } else {
        Vec::new()
    }
}

/// Returns `true` when `item` can be hidden from the active left menu card without lying
/// about Windows 11 behavior.
#[must_use]
pub fn can_hide_in_active_view(
    item: &MenuItem,
    scene: &SceneFilter,
    preview_more_options: bool,
    classic_snap: &ClassicVerbSnapshot,
) -> bool {
    if preview_more_options && is_appx_always_in_dir_classic(item, scene) {
        return false;
    }
    blocked_reg::can_manage_item_native(item, classic_snap)
}

/// Builds the complete studio view for `(active_scene, preview_more_options, search_query)`.
#[must_use]
pub fn build_studio_view(
    items: &[MenuItem],
    active_scene: &SceneFilter,
    preview_more_options: bool,
    search_query: &str,
    classic_snap: &ClassicVerbSnapshot,
) -> StudioView {
    // In Windows 11, an image file is a subtype of file (`*`), so the Image scene displays
    // both `File` (`*`) entries and `Image`-specific entries together.
    let filtered: Vec<&MenuItem> = if matches!(active_scene, SceneFilter::Image) {
        let mut combined =
            scanner::filter_main_items(items, &SceneFilter::Image, StatusFilter::All, search_query);
        let file_items =
            scanner::filter_main_items(items, &SceneFilter::File, StatusFilter::All, search_query);
        let mut seen: HashSet<String> = combined
            .iter()
            .map(|i| i.raw_key.trim().to_ascii_lowercase())
            .collect();
        for fi in file_items {
            if seen.insert(fi.raw_key.trim().to_ascii_lowercase()) {
                combined.push(fi);
            }
        }
        combined
    } else {
        scanner::filter_main_items(items, active_scene, StatusFilter::All, search_query)
    };

    let scene_key = active_scene.probe_key();

    // Dynamic COM / AppX visibility is driven directly by per-scene `osm-probe.exe` outcomes
    // (real `IShellExtInit(IDataObject)` + `IContextMenu` + `IExplorerCommand::GetState`).
    // Offline fallback only promotes universal Windows OS shell handlers.
    let is_promoted_dynamic = |i: &MenuItem| {
        if let Some(&state) = i.scene_states.get(&scene_key) {
            return state == RuntimeState::Visible;
        }
        let k = i.raw_key.trim().to_ascii_lowercase();
        if k == "new" && i.runtime_state != Some(RuntimeState::Hidden) {
            return true;
        }
        if i.runtime_state == Some(RuntimeState::Visible) {
            return true;
        }
        if matches!(active_scene, SceneFilter::Desktop) {
            return false;
        }
        let os_handler = match active_scene {
            SceneFilter::Dir => matches!(
                k.as_str(),
                "sharing" | "pintostartscreen" | "copyaspathmenu" | "sendto"
            ),
            SceneFilter::File | SceneFilter::Image | SceneFilter::CustomExt(_) => matches!(
                k.as_str(),
                "modernsharing" | "copyaspathmenu" | "sendto" | "open with"
            ),
            _ => false,
        };
        os_handler && i.runtime_state != Some(RuntimeState::Hidden)
    };

    // Universal Windows OS wrong-scene exclusions (e.g. legacy `Sharing` = "Give access to"
    // applies only to folders, while `ModernSharing` = "Share" applies only to files/images).
    let is_os_wrong_scene = |i: &MenuItem| is_os_wrong_scene_for(i, active_scene);

    // Items registered in manifest/registry that Windows hides on this scene's normal targets.
    let is_scene_dynamic_only = |i: &MenuItem| {
        if is_os_wrong_scene(i) {
            return true;
        }
        match i.scene_states.get(&scene_key) {
            Some(RuntimeState::Visible) => return false,
            Some(RuntimeState::Hidden) => return true,
            _ => {}
        }
        let k = i.raw_key.trim().to_ascii_lowercase();
        match active_scene {
            SceneFilter::Dir => matches!(k.as_str(), "updateencryptionsettings"),
            SceneFilter::File | SceneFilter::Image | SceneFilter::CustomExt(_) => matches!(
                k.as_str(),
                "updateencryptionsettingswork" | "open with encryptionmenu" | "pintohomefile"
            ),
            _ => false,
        }
    };

    let mut shown_primary: Vec<MenuItem> = filtered
        .iter()
        .filter(|i| {
            i.visibility == MenuVisibility::Show
                && !i.in_more_options
                && !is_scene_dynamic_only(i)
                && (!i.is_dynamic || is_promoted_dynamic(i))
        })
        .copied()
        .cloned()
        .collect();
    shown_primary.sort_by_key(|it| scanner::win_menu_sort_key(it, active_scene));
    dedup_by_raw_key(&mut shown_primary);

    let mut shown_classic: Vec<MenuItem> = filtered
        .iter()
        .filter(|i| {
            if is_scene_dynamic_only(i) {
                return false;
            }
            if is_appx_always_in_dir_classic(i, active_scene) {
                return true;
            }
            if i.visibility != MenuVisibility::Show || (i.is_dynamic && !is_promoted_dynamic(i)) {
                return false;
            }
            if i.scene_order.contains_key(&scene_key) {
                return true;
            }
            let k = i.raw_key.trim().to_ascii_lowercase();
            match active_scene {
                SceneFilter::Desktop => {
                    i.in_more_options
                        || matches!(
                            k.as_str(),
                            "new_folder"
                                | "view"
                                | "sort_by"
                                | "refresh"
                                | "undo"
                                | "new"
                                | "display"
                                | "personalize"
                        )
                        || k.contains("amd")
                }
                SceneFilter::Dir => {
                    i.in_more_options
                        || matches!(
                            k.as_str(),
                            "dir_open"
                                | "open_new_tab"
                                | "open_new_window"
                                | "pin_to_start"
                                | "copy_as_path"
                                | "dir_properties"
                        )
                }
                SceneFilter::Image => {
                    i.in_more_options
                        || matches!(
                            k.as_str(),
                            "file_open"
                                | "file_open_with"
                                | "file_copy_as_path"
                                | "file_properties"
                                | "img_set_wallpaper"
                                | "img_add_favorites"
                                | "img_rotate_right"
                                | "img_rotate_left"
                        )
                }
                SceneFilter::File | SceneFilter::CustomExt(_) => {
                    i.in_more_options
                        || matches!(
                            k.as_str(),
                            "file_open"
                                | "file_open_with"
                                | "file_copy_as_path"
                                | "file_properties"
                        )
                }
                _ => i.in_more_options,
            }
        })
        .copied()
        .cloned()
        .collect();

    match active_scene {
        SceneFilter::Desktop => {
            drop_duplicate_appx_when_classic_present(&mut shown_classic);
            shown_classic.sort_by_key(|it| classic_sort_key(it, active_scene));
        }
        SceneFilter::Dir => {
            drop_replaced_builtins(
                &mut shown_classic,
                &[
                    ("pintostartscreen", "pin_to_start"),
                    ("copyaspathmenu", "copy_as_path"),
                ],
            );
            drop_duplicate_appx_when_classic_present(&mut shown_classic);
            shown_classic.sort_by_key(|it| classic_sort_key(it, active_scene));
        }
        SceneFilter::Image => {
            drop_replaced_builtins(
                &mut shown_classic,
                &[
                    ("open with", "file_open_with"),
                    ("copyaspathmenu", "file_copy_as_path"),
                    ("pintohomefile", "img_add_favorites"),
                ],
            );
            drop_duplicate_appx_when_classic_present(&mut shown_classic);
            shown_classic.sort_by_key(|it| classic_sort_key(it, active_scene));
        }
        SceneFilter::File | SceneFilter::CustomExt(_) => {
            drop_replaced_builtins(
                &mut shown_classic,
                &[
                    ("open with", "file_open_with"),
                    ("copyaspathmenu", "file_copy_as_path"),
                ],
            );
            drop_duplicate_appx_when_classic_present(&mut shown_classic);
            shown_classic.sort_by_key(|it| classic_sort_key(it, active_scene));
        }
        _ => {
            shown_classic.sort_by_key(|it| scanner::win_menu_sort_key(it, active_scene));
        }
    }
    dedup_by_raw_key(&mut shown_classic);

    let mut dynamic_items: Vec<MenuItem> = filtered
        .iter()
        .filter(|i| {
            i.visibility == MenuVisibility::Show
                && ((i.is_dynamic && !is_promoted_dynamic(i)) || is_scene_dynamic_only(i))
                && (i.in_more_options == preview_more_options)
        })
        .copied()
        .cloned()
        .collect();
    dynamic_items.sort_by_key(|it| scanner::win_menu_sort_key(it, active_scene));
    dedup_by_raw_key(&mut dynamic_items);

    let matches_hidden_layer = |i: &MenuItem| {
        if matches!(active_scene, SceneFilter::All) {
            return true;
        }
        if i.in_more_options == preview_more_options {
            return true;
        }
        if preview_more_options && matches!(active_scene, SceneFilter::Desktop) {
            let k = i.raw_key.trim().to_ascii_lowercase();
            return matches!(k.as_str(), "display" | "personalize") || k.contains("amd");
        }
        false
    };

    // User-hidden items MUST remain visible in "Hidden items" (so the user can always restore
    // them), even if `osm-probe` reports `Hidden` because Windows blocked the CLSID!
    let mut hidden_items: Vec<MenuItem> = filtered
        .iter()
        .filter(|i| {
            i.visibility == MenuVisibility::Hide
                && !is_os_wrong_scene(i)
                && matches_hidden_layer(i)
                && !blocked_reg::is_system_hidden_verb(i, classic_snap)
        })
        .copied()
        .cloned()
        .collect();
    hidden_items.sort_by_key(|it| scanner::win_menu_sort_key(it, active_scene));
    dedup_by_raw_key(&mut hidden_items);

    let mut system_hidden_items: Vec<MenuItem> = filtered
        .iter()
        .filter(|i| {
            i.visibility == MenuVisibility::Hide
                && matches_hidden_layer(i)
                && blocked_reg::is_system_hidden_verb(i, classic_snap)
        })
        .copied()
        .cloned()
        .collect();
    system_hidden_items.sort_by_key(|it| scanner::win_menu_sort_key(it, active_scene));
    dedup_by_raw_key(&mut system_hidden_items);

    StudioView {
        shown_primary,
        shown_classic,
        dynamic_items,
        hidden_items,
        system_hidden_items,
    }
}

fn drop_replaced_builtins(list: &mut Vec<MenuItem>, pairs: &[(&str, &str)]) {
    let present: HashSet<String> = list
        .iter()
        .map(|it| it.raw_key.trim().to_ascii_lowercase())
        .collect();
    list.retain(|it| {
        let k = it.raw_key.trim().to_ascii_lowercase();
        !pairs
            .iter()
            .any(|(com_key, builtin_key)| k == *builtin_key && present.contains(*com_key))
    });
}

fn drop_duplicate_appx_when_classic_present(list: &mut Vec<MenuItem>) {
    let classic_labels: HashSet<String> = list
        .iter()
        .filter(|it| !is_appx_modern_verb(it))
        .map(|it| it.display_zh.trim().to_ascii_lowercase())
        .collect();
    list.retain(|it| {
        if is_appx_modern_verb(it) {
            !classic_labels.contains(&it.display_zh.trim().to_ascii_lowercase())
        } else {
            true
        }
    });
}

fn dedup_by_raw_key(list: &mut Vec<MenuItem>) {
    let mut seen = HashSet::new();
    list.retain(|it| seen.insert(it.raw_key.trim().to_ascii_lowercase()));
}

#[cfg(test)]
mod tests {
    use super::{build_studio_view, can_hide_in_active_view};
    use crate::blocked_reg::ClassicVerbSnapshot;
    use crate::model::{ItemSource, MenuItem, MenuVisibility, RuntimeState, SceneFilter};

    fn item(
        id: &str,
        raw: &str,
        zh: &str,
        scene: SceneFilter,
        vis: MenuVisibility,
        more: bool,
        clsid: Option<&str>,
    ) -> MenuItem {
        MenuItem {
            id: id.to_string(),
            raw_key: raw.to_string(),
            display_zh: zh.to_string(),
            display_en: raw.to_string(),
            category_zh: String::new(),
            category_en: String::new(),
            source: if id.starts_with("builtin_") {
                ItemSource::ShellNss
            } else {
                ItemSource::HklmProtected
            },
            scenes: vec![scene],
            visibility: vis,
            group_id: None,
            protection: None,
            in_more_options: more,
            is_dynamic: clsid.is_some() && more,
            probe_clsid: clsid.map(str::to_string),
            probe_kind: clsid.map(|_| "context".to_string()),
            runtime_state: if clsid.is_some() && more {
                Some(RuntimeState::Unknown)
            } else {
                None
            },
            children: Vec::new(),
            icon_path: None,
            scene_states: std::collections::BTreeMap::new(),
            scene_order: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn dir_primary_and_classic_match_windows_11_layer_rules() {
        let mut appx_notepad = item(
            "appx_notepad",
            "OpenInNotepad",
            "在记事本中编辑",
            SceneFilter::Dir,
            MenuVisibility::Show,
            false,
            Some("{CA6CC9F1-867A-481E-951E-A28C5E4F01EA}"),
        );
        appx_notepad
            .scene_states
            .insert("dir".to_string(), RuntimeState::Hidden);
        let mut com_bz = item(
            "com_bz",
            "AABdzCtx",
            "Bandizip",
            SceneFilter::Dir,
            MenuVisibility::Show,
            true,
            Some("{5B69A6B4-393B-459C-8EBB-214237A9E7AC}"),
        );
        com_bz
            .scene_states
            .insert("dir".to_string(), RuntimeState::Visible);
        let mut com_pr = item(
            "com_pr",
            "PowerRenameExt",
            "使用 PowerRename 重命名 (经典)",
            SceneFilter::Dir,
            MenuVisibility::Show,
            true,
            Some("{0440049F-D1DC-4E46-B27B-98393D79486B}"),
        );
        com_pr
            .scene_states
            .insert("dir".to_string(), RuntimeState::Visible);
        let mut com_lenovo = item(
            "com_lenovo",
            "LenovoSafeMenu",
            "使用联想电脑管家进行扫描",
            SceneFilter::Dir,
            MenuVisibility::Show,
            true,
            Some("{758C684B-4D10-4BC1-90DA-6BEBF0B4E0B4}"),
        );
        com_lenovo
            .scene_states
            .insert("dir".to_string(), RuntimeState::Visible);
        let mut appx_pr = item(
            "appx_pr",
            "PowerRenameCommand",
            "使用 PowerRename 重命名",
            SceneFilter::Dir,
            MenuVisibility::Hide,
            false,
            Some("{1861E28B-A1F0-4EF4-A1FE-4C8CA88E2174}"),
        );
        appx_pr.probe_kind = Some("explorer".to_string());
        let mut appx_bz = item(
            "appx_bz",
            "BandizipShellMenu",
            "Bandizip",
            SceneFilter::Dir,
            MenuVisibility::Show,
            false,
            Some("{0001DEAD-9BF7-4CFA-8A5C-DE8679340001}"),
        );
        appx_bz.probe_kind = Some("explorer".to_string());
        let items = vec![
            item(
                "builtin_dir_open",
                "dir_open",
                "打开",
                SceneFilter::Dir,
                MenuVisibility::Show,
                false,
                None,
            ),
            appx_pr,
            appx_bz,
            com_bz,
            com_pr,
            com_lenovo,
            appx_notepad,
        ];
        let snap = ClassicVerbSnapshot::default();

        // Primary folder view: PowerRenameCommand is hidden, Notepad is dynamic-only.
        let primary = build_studio_view(&items, &SceneFilter::Dir, false, "", &snap);
        assert!(primary
            .shown_primary
            .iter()
            .any(|i| i.raw_key == "BandizipShellMenu"));
        assert!(!primary
            .shown_primary
            .iter()
            .any(|i| i.raw_key == "PowerRenameCommand"));
        assert!(!primary
            .shown_primary
            .iter()
            .any(|i| i.raw_key == "OpenInNotepad"));
        assert!(primary
            .hidden_items
            .iter()
            .any(|i| i.raw_key == "PowerRenameCommand"));

        // Classic folder view: PowerRenameCommand still appears (locked) as in Win11,
        // does NOT appear in classic hidden_items, Bandizip appears ONCE, and Lenovo/PowerRenameExt show up.
        let classic = build_studio_view(&items, &SceneFilter::Dir, true, "", &snap);
        let pr_classic = classic
            .shown_classic
            .iter()
            .find(|i| i.raw_key == "PowerRenameCommand")
            .expect("PackagedCom PowerRenameCommand still renders in Win11 classic");
        assert!(!can_hide_in_active_view(
            pr_classic,
            &SceneFilter::Dir,
            true,
            &snap
        ));
        assert!(!classic
            .hidden_items
            .iter()
            .any(|i| i.raw_key == "PowerRenameCommand"));
        let bz_count = classic
            .shown_classic
            .iter()
            .filter(|i| i.display_zh == "Bandizip")
            .count();
        assert_eq!(
            bz_count, 1,
            "Bandizip must not be duplicated in Dir classic"
        );
        assert!(classic
            .shown_classic
            .iter()
            .any(|i| i.raw_key == "LenovoSafeMenu"));
        let pr_ext = classic
            .shown_classic
            .iter()
            .find(|i| i.raw_key == "PowerRenameExt")
            .expect("classic PowerRenameExt must appear in Dir classic");
        assert!(can_hide_in_active_view(
            pr_ext,
            &SceneFilter::Dir,
            true,
            &snap
        ));
    }

    #[test]
    fn elevated_unknown_probe_keeps_appx_visible_and_user_hidden_restorable() {
        let mut appx_visible = item(
            "appx_term",
            "OpenTerminalHere",
            "在终端中打开",
            SceneFilter::Dir,
            MenuVisibility::Show,
            false,
            Some("{9F156763-7844-4DC4-B2B1-901F640F5155}"),
        );
        appx_visible.probe_kind = Some("explorer".to_string());
        appx_visible
            .scene_states
            .insert("dir".to_string(), RuntimeState::Unknown);

        let mut appx_blocked = item(
            "appx_pr",
            "PowerRenameCommand",
            "使用 PowerRename 重命名",
            SceneFilter::Dir,
            MenuVisibility::Hide,
            false,
            Some("{1861E28B-A1F0-4EF4-A1FE-4C8CA88E2174}"),
        );
        appx_blocked.probe_kind = Some("explorer".to_string());
        // Even if probe reports Hidden because the CLSID is blocked, user must still see it
        // in "Hidden items" to restore it.
        appx_blocked
            .scene_states
            .insert("dir".to_string(), RuntimeState::Hidden);

        let snap = ClassicVerbSnapshot::default();
        let primary = build_studio_view(
            &[appx_visible, appx_blocked],
            &SceneFilter::Dir,
            false,
            "",
            &snap,
        );
        assert!(
            primary
                .shown_primary
                .iter()
                .any(|i| i.raw_key == "OpenTerminalHere"),
            "Elevated Unknown probe must keep AppX item visible on Primary"
        );
        assert!(
            primary
                .hidden_items
                .iter()
                .any(|i| i.raw_key == "PowerRenameCommand"),
            "User-blocked AppX item must always appear in hidden_items even when probe is Hidden"
        );
    }

    #[test]
    fn shared_clsid_scenes_identifies_multi_scene_clsids_and_excludes_classic_verbs() {
        use super::shared_clsid_scenes;

        let classic = item(
            "hklm_desktop_git_shell",
            "git_shell",
            "Git Bash",
            SceneFilter::Desktop,
            MenuVisibility::Show,
            true,
            None,
        );
        assert!(shared_clsid_scenes(&classic).is_empty());

        let mut single_clsid = item(
            "appx_bz_desktop",
            "BandizipShellExtension",
            "Bandizip",
            SceneFilter::Desktop,
            MenuVisibility::Show,
            false,
            Some("{0001DEAD-9BF7-4CFA-8A5C-DE8679340002}"),
        );
        single_clsid.probe_kind = Some("explorer".to_string());
        assert!(shared_clsid_scenes(&single_clsid).is_empty());

        let mut multi_clsid = item(
            "appx_bz_file",
            "BandizipShellMenu",
            "Bandizip",
            SceneFilter::Dir,
            MenuVisibility::Show,
            false,
            Some("{0001DEAD-9BF7-4CFA-8A5C-DE8679340001}"),
        );
        multi_clsid.scenes = vec![SceneFilter::Dir, SceneFilter::File];
        multi_clsid.probe_kind = Some("explorer".to_string());
        assert_eq!(
            shared_clsid_scenes(&multi_clsid),
            vec![SceneFilter::Dir, SceneFilter::File, SceneFilter::Image]
        );
    }

    #[cfg(windows)]
    #[test]
    fn live_windows_scan_has_no_duplicate_display_names_across_scenes() {
        let mut scan = crate::scanner::scan_all();
        crate::scanner::probe_dynamic_items(&mut scan.main_items);
        let hkcu_blocked = crate::blocked_reg::read_hkcu_blocked();
        let classic_snap = crate::blocked_reg::read_classic_verb_snapshot();
        for it in &mut scan.main_items {
            if let Some(clsid) = it
                .probe_clsid
                .as_deref()
                .and_then(crate::blocked_reg::normalize_clsid)
            {
                if hkcu_blocked.contains_key(&clsid) {
                    it.visibility = MenuVisibility::Hide;
                }
            } else if crate::blocked_reg::is_classic_shell_verb(it)
                && (crate::blocked_reg::is_classic_verb_hkcu_disabled(it, &classic_snap)
                    || crate::blocked_reg::is_classic_verb_hklm_locked(it, &classic_snap)
                    || crate::blocked_reg::is_system_hidden_verb(it, &classic_snap))
            {
                it.visibility = MenuVisibility::Hide;
            }
        }
        for scene in [
            SceneFilter::Desktop,
            SceneFilter::Dir,
            SceneFilter::File,
            SceneFilter::Image,
        ] {
            for more in [false, true] {
                let view = build_studio_view(&scan.main_items, &scene, more, "", &classic_snap);
                let active = if more {
                    &view.shown_classic
                } else {
                    &view.shown_primary
                };
                if std::env::var_os("OSM_DUMP_SCENES").is_some() {
                    eprintln!("=== {scene:?} | more={more} ===");
                    for row in active {
                        let hide = can_hide_in_active_view(row, &scene, more, &classic_snap);
                        let has_icon = row.icon_path.is_some();
                        eprintln!(
                            "  [SHOW] raw={} | zh={} | hide={hide} | icon={has_icon} | clsid={:?}",
                            row.raw_key, row.display_zh, row.probe_clsid
                        );
                    }
                    for row in &view.hidden_items {
                        eprintln!("  [HIDE] raw={} | zh={}", row.raw_key, row.display_zh);
                    }
                    for row in &view.dynamic_items {
                        eprintln!("  [DYN ] raw={} | zh={}", row.raw_key, row.display_zh);
                    }
                }
                if matches!(
                    scene,
                    SceneFilter::Dir | SceneFilter::File | SceneFilter::Image
                ) {
                    let has_cut = active.iter().any(|r| r.raw_key == "classic_cut");
                    assert_eq!(
                        has_cut, more,
                        "classic_cut must appear only in Show more options for {scene:?}"
                    );
                }
                if matches!(scene, SceneFilter::Desktop) && !more {
                    assert!(
                        !active
                            .iter()
                            .any(|r| r.raw_key.eq_ignore_ascii_case("LeAppStoreExtWPR")),
                        "Unavailable LeAppStoreExtWPR must not appear in Desktop PRIMARY"
                    );
                    if std::env::var_os("OSM_STRICT_LOCAL_APPS").is_some() {
                        assert!(
                            active
                                .iter()
                                .any(|r| r.raw_key.eq_ignore_ascii_case("OpenTerminalHere")),
                            "Desktop PRIMARY must include OpenTerminalHere"
                        );
                    }
                }
                if matches!(scene, SceneFilter::Desktop) && more {
                    assert!(
                        !view
                            .hidden_items
                            .iter()
                            .any(|r| r.raw_key.eq_ignore_ascii_case("Sharing")),
                        "Folder-only Sharing must not appear in Desktop hidden_items"
                    );
                }
                if matches!(
                    scene,
                    SceneFilter::Dir | SceneFilter::File | SceneFilter::Image
                ) && more
                {
                    let rename_pos = active
                        .iter()
                        .position(|r| r.raw_key == "classic_rename")
                        .expect("classic_rename must appear in classic menu");
                    let prop_pos = active
                        .iter()
                        .position(|r| {
                            matches!(r.raw_key.as_str(), "dir_properties" | "file_properties")
                        })
                        .expect("properties must appear in classic menu");
                    assert!(
                        rename_pos < prop_pos,
                        "classic_rename must appear before properties in {scene:?}"
                    );
                    assert_eq!(
                        prop_pos,
                        active.len() - 1,
                        "properties must be the final item in {scene:?}"
                    );
                }
                if matches!(scene, SceneFilter::Image) && more {
                    assert!(
                        !active
                            .iter()
                            .any(|r| r.raw_key.eq_ignore_ascii_case("PowerRenameCommand")),
                        "Blocked PowerRenameCommand must not leak into Image classic menu"
                    );
                    for must_have in [
                        "file_open",
                        "img_set_wallpaper",
                        "img_rotate_right",
                        "img_rotate_left",
                        "classic_cut",
                        "file_properties",
                    ] {
                        assert!(
                            active
                                .iter()
                                .any(|r| r.raw_key.eq_ignore_ascii_case(must_have)),
                            "Image MORE_OPTIONS missing expected OS item '{must_have}'"
                        );
                    }
                    if std::env::var_os("OSM_STRICT_LOCAL_APPS").is_some() {
                        for must_have in [
                            "AShellEdit",
                            "EditInPaint",
                            "Clipchamp.Clipchamp",
                            "ImageResizer",
                            "AABdzCtx",
                            "Open With",
                            "ModernSharing",
                        ] {
                            assert!(
                                active
                                    .iter()
                                    .chain(view.hidden_items.iter())
                                    .any(|r| r.raw_key.eq_ignore_ascii_case(must_have)),
                                "Image MORE_OPTIONS missing expected local item '{must_have}'"
                            );
                        }
                    }
                    assert!(
                        !view
                            .hidden_items
                            .iter()
                            .any(|r| r.raw_key.eq_ignore_ascii_case("Sharing")),
                        "Folder-only Sharing must not appear in Image hidden_items"
                    );
                }
                if matches!(scene, SceneFilter::Image) && !more {
                    for must_have in [
                        "file_open",
                        "file_open_with",
                        "img_set_wallpaper",
                        "img_rotate_right",
                        "file_properties",
                    ] {
                        assert!(
                            active
                                .iter()
                                .any(|r| r.raw_key.eq_ignore_ascii_case(must_have)),
                            "Image PRIMARY missing expected built-in '{must_have}'"
                        );
                    }
                    if std::env::var_os("OSM_STRICT_LOCAL_APPS").is_some() {
                        for must_exist in ["BandizipShellMenu", "AShellEdit", "EditInPaint"] {
                            assert!(
                                active
                                    .iter()
                                    .chain(view.hidden_items.iter())
                                    .any(|r| r.raw_key.eq_ignore_ascii_case(must_exist)),
                                "Image PRIMARY missing expected AppX item '{must_exist}' in shown or hidden"
                            );
                        }
                    }
                }
                let mut seen_keys = std::collections::HashSet::new();
                let mut seen_labels = std::collections::HashSet::new();
                for row in active {
                    assert!(
                        seen_keys.insert(row.raw_key.to_ascii_lowercase()),
                        "duplicate raw_key {} in scene={scene:?} more={more}",
                        row.raw_key
                    );
                    assert!(
                        seen_labels.insert(row.display_zh.to_ascii_lowercase()),
                        "duplicate display_zh '{}' (raw={}) in scene={scene:?} more={more}",
                        row.display_zh,
                        row.raw_key
                    );
                }
            }
        }
    }
}
