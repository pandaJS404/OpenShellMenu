//! Complete Simplified Chinese (`zh-CN`) and English (`en-US`) UI strings.

use crate::model::{
    ItemSource, Language, MenuVisibility, StatusFilter, SurfaceEffect, ToolbarAction,
};

/// Localized string bundle returned for the active [`Language`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiStrings {
    /// Application title.
    pub app_title: &'static str,
    /// Compact badge shown only when running with non-Windows demo data.
    pub demo_badge: &'static str,
    /// Main context menu column header.
    pub col_main_menu: &'static str,
    /// Right-hand OpenWith submenu column header.
    pub col_open_with: &'static str,
    /// Search input placeholder.
    pub search_placeholder: &'static str,
    /// Label for Win11 top toolbar section.
    pub toolbar_section: &'static str,
    /// Label for Shift + Right-Click show-all toggle.
    pub shift_show_all: &'static str,
    /// Label for custom submenu groups panel.
    pub groups_section: &'static str,
    /// Label for custom shortcuts panel.
    pub shortcuts_section: &'static str,
    /// Action button to preview NSS diff.
    pub btn_preview_diff: &'static str,
    /// Action button to save and apply changes.
    pub btn_save_apply: &'static str,
    /// Disabled button label while background save/elevation is running.
    pub btn_applying: &'static str,
    /// Action button to open backups panel.
    pub btn_backups: &'static str,
    /// Action button to open settings panel.
    pub btn_settings: &'static str,
    /// Action button to close a drawer or toast.
    pub btn_close: &'static str,
    /// Action button to restore a backup snapshot.
    pub btn_restore: &'static str,
    /// Action button to export config JSON.
    pub btn_export_json: &'static str,
    /// Action button to import config JSON.
    pub btn_import_json: &'static str,
    /// Action button to add a custom group.
    pub btn_add_group: &'static str,
    /// Action button to add a custom shortcut.
    pub btn_add_shortcut: &'static str,
    /// Settings label for theme switching.
    pub setting_theme: &'static str,
    /// Settings label for language switching.
    pub setting_language: &'static str,
    /// Settings label for surface effect mode (Matte / Acrylic / Liquid Glass).
    pub setting_effect: &'static str,
    /// Settings label for always launching as administrator.
    pub setting_always_admin: &'static str,
    /// Toggle state text for enabled.
    pub toggle_on: &'static str,
    /// Toggle state text for disabled.
    pub toggle_off: &'static str,
    /// Red warning prefix for protected HKLM / Store entries.
    pub protected_warning_prefix: &'static str,
    /// Toast message when save completes.
    pub toast_saved: &'static str,
    /// Toast message when backup is restored.
    pub toast_restored: &'static str,
    /// Toast message when config is imported.
    pub toast_imported: &'static str,
    /// Toast message when config is exported.
    pub toast_exported: &'static str,
    /// Toast message when user clicks Rename before IME text input is wired.
    pub toast_rename_pending: &'static str,
    /// Empty state message when search/filter returns no items.
    pub empty_results: &'static str,
    /// Button text for dark theme.
    pub theme_dark: &'static str,
    /// Button text for light theme.
    pub theme_light: &'static str,
    /// Label for `All` scene tab.
    pub scene_all: &'static str,
    /// Label for `Image` scene tab.
    pub scene_image: &'static str,
    /// Label for `File` scene tab.
    pub scene_file: &'static str,
    /// Label for `Dir` scene tab.
    pub scene_dir: &'static str,
    /// Label for `Desktop` scene tab.
    pub scene_desktop: &'static str,
    /// Action button to re-scan registry and AppX entries.
    pub btn_rescan: &'static str,
    /// Section heading for HKCU OpenWith planned changes inside the Diff drawer.
    pub diff_hkcu_section: &'static str,
    /// Action label for renaming a group.
    pub btn_rename: &'static str,
    /// Toast text when rescan completes.
    pub toast_rescanned: &'static str,
    /// Prefix for newly created custom groups.
    pub default_group_prefix: &'static str,
    /// Prefix for newly created custom shortcuts.
    pub default_shortcut_prefix: &'static str,
    /// Fallback label shown when no backup snapshots exist yet.
    pub empty_backups: &'static str,
    /// Hint shown when a group is unassigned.
    pub unassigned_group: &'static str,
    /// Error prefix when backup creation fails.
    pub err_backup_failed: &'static str,
    /// Error prefix when staged `shell.nss` write fails.
    pub err_staged_write: &'static str,
    /// Error prefix when staged `theme.nss` write fails.
    pub err_theme_write: &'static str,
    /// Error prefix when saving `config.json` fails.
    pub err_config_save: &'static str,
    /// Error prefix when `HKCU` update fails.
    pub err_hkcu_update: &'static str,
    /// Error prefix when apply / elevation fails.
    pub err_apply_failed: &'static str,
    /// Error prefix when exporting JSON fails.
    pub err_export_failed: &'static str,
    /// Error prefix when importing JSON fails.
    pub err_import_failed: &'static str,
    /// Error message when target `shell.nss` is missing on Windows.
    pub err_nss_missing: &'static str,
    /// Error prefix when target `shell.nss` cannot be read.
    pub err_nss_read: &'static str,
    /// Error prefix when rollback fails.
    pub err_restore_failed: &'static str,
    /// Prefix for planned HKCU change entries in diff drawer.
    pub plan_hkcu_prefix: &'static str,
    /// Prefix for unchanged entries in diff drawer.
    pub plan_keep_prefix: &'static str,
    /// Prefix for protected entries in diff drawer.
    pub plan_protected_prefix: &'static str,
    /// Compact loading indicator for lazy async panels.
    pub loading: &'static str,
    /// Short badge label for truly irreversible/protected OpenWith entries.
    pub badge_protected: &'static str,
    /// Short label for ungrouped / top-level primary items node if needed.
    pub ungrouped_label: &'static str,
    /// Compact label when no HKCU OpenWith registry changes are planned.
    pub no_hkcu_changes: &'static str,
    /// Empty-state label when no custom groups exist.
    pub empty_groups: &'static str,
    /// Empty-state label when no custom shortcuts exist.
    pub empty_shortcuts: &'static str,
    /// Diff modal segmented tab for human-readable summary.
    pub diff_tab_summary: &'static str,
    /// Diff modal segmented tab for raw unified code diff.
    pub diff_tab_code: &'static str,
    /// Short action label for an added submenu group in diff summary.
    pub diff_action_add_group: &'static str,
    /// Short action label for an added shortcut item in diff summary.
    pub diff_action_add_item: &'static str,
    /// Short action label for hiding an item in diff summary.
    pub diff_action_hide: &'static str,
    /// Short action label for collapsing/grouping an item in diff summary.
    pub diff_action_collapse: &'static str,
    /// Short action label for restoring visibility in diff summary.
    pub diff_action_show: &'static str,
    /// Short action label for removing a group or item in diff summary.
    pub diff_action_remove: &'static str,
    /// Compact label when there are no pending changes.
    pub diff_no_changes: &'static str,
    /// Summary column header: target item name.
    pub diff_col_item: &'static str,
    /// Summary column header: change action/state.
    pub diff_col_change: &'static str,
    /// Summary column header: affected scope.
    pub diff_col_scope: &'static str,
    /// Scope label for `file.image`.
    pub scope_images: &'static str,
    /// Scope label for `dir`.
    pub scope_folders: &'static str,
    /// Scope label for `desktop` / `dir.background`.
    pub scope_desktop: &'static str,
    /// Scope label for `file`.
    pub scope_files: &'static str,
    /// Scope label for `*`.
    pub scope_all: &'static str,
    /// Diff modal segmented tab for side-by-side live context menu comparison.
    pub diff_tab_compare: &'static str,
    /// Header label for the before-changes preview menu.
    pub diff_before: &'static str,
    /// Header label for the after-changes preview menu.
    pub diff_after: &'static str,
    /// Settings row label for the menu engine.
    pub setting_engine: &'static str,
    /// Engine status badge when ready.
    pub engine_ready: &'static str,
    /// Engine status badge when missing.
    pub engine_missing: &'static str,
    /// Engine status badge when bundled files are pending deployment.
    pub engine_pending: &'static str,
    /// Action button to deploy bundled engine and register.
    pub btn_engine_install: &'static str,
    /// Action button to register or repair engine integration.
    pub btn_engine_enable: &'static str,
    /// Action button to unregister engine integration.
    pub btn_engine_disable: &'static str,
    /// Action button to re-detect engine location.
    pub btn_engine_redetect: &'static str,
    /// Settings label for menu backend mode.
    pub setting_backend: &'static str,
    /// Native Win11 backend button label.
    pub backend_native: &'static str,
    /// Nilesoft Shell replacement backend button label.
    pub backend_nilesoft: &'static str,
    /// Explanation for Native Win11 backend.
    pub backend_native_desc: &'static str,
    /// Explanation for Nilesoft Shell backend.
    pub backend_nilesoft_desc: &'static str,
    /// Toast when native Win11 HKCU rules are applied.
    pub toast_saved_native: &'static str,
    /// Compact hint badge on items without a blockable CLSID in Native Win11 mode.
    pub badge_native_builtin: &'static str,
    /// Action button to explicitly restart Windows Explorer so shell.nss reloads immediately.
    pub btn_restart_explorer: &'static str,
    /// Toast when Explorer restart command is triggered.
    pub toast_explorer_restarted: &'static str,
    /// Action button to open official Nilesoft Shell releases page.
    pub btn_engine_download: &'static str,
    /// Toast when engine is installed or registered.
    pub toast_engine_enabled: &'static str,
    /// Toast when engine is unregistered.
    pub toast_engine_disabled: &'static str,
    /// Toast when engine re-detection finishes.
    pub toast_engine_redetected: &'static str,
    /// Toast when opening official releases page.
    pub toast_engine_download_opened: &'static str,
    /// Toast when saving without an installed engine.
    pub toast_engine_missing_action: &'static str,
    /// Label marking classic entries located inside Windows 11 "Show more options".
    pub badge_more_options: &'static str,
    /// Badge marking extensions whose visibility is decided dynamically at runtime.
    pub badge_dynamic: &'static str,
    /// Badge when runtime probe confirms a dynamic item is currently visible.
    pub badge_dynamic_visible: &'static str,
    /// Badge when runtime probe confirms a dynamic item is currently hidden.
    pub badge_dynamic_hidden: &'static str,
    /// Badge when runtime probe confirms a dynamic item is currently disabled.
    pub badge_dynamic_disabled: &'static str,
    /// Collapsible section title for runtime-dynamic extensions in live preview.
    pub preview_dynamic_section: &'static str,
    /// Title for the right-hand interactive context menu live preview.
    pub preview_title: &'static str,
    /// Label for the primary Win11 context menu tier.
    pub preview_primary_menu: &'static str,
    /// Prefix label for hidden-item restore tray in live preview.
    pub preview_hidden_prefix: &'static str,
    /// Back label when inspecting classic "Show more options" in live preview.
    pub preview_back: &'static str,
    /// Header title for the always-visible hidden-items card.
    pub hidden_panel_title: &'static str,
    /// Empty hint inside the hidden-items card.
    pub hidden_empty_hint: &'static str,
    /// Collapsible section title for HKLM system-hidden / Shift-only verbs.
    pub system_hidden_title: &'static str,
    /// Compact hint shown next to Bandizip desktop entry.
    pub bandizip_new_folder_hint: &'static str,
    /// Edit button label.
    pub btn_edit: &'static str,
    /// Save inline edit button label.
    pub btn_save: &'static str,
    /// Cancel inline edit button label.
    pub btn_cancel: &'static str,
    /// Placeholder for custom extension input (e.g. `pdf`).
    pub placeholder_ext: &'static str,
    /// Label for shortcut title field.
    pub label_title: &'static str,
    /// Label for shortcut command field.
    pub label_command: &'static str,
    /// Label for shortcut arguments field.
    pub label_args: &'static str,
    /// Label for shortcut scene cycle button.
    pub label_scene: &'static str,
    /// Browse executable button label.
    pub btn_browse: &'static str,
    /// Preset chip label for `"@sel.path"`.
    pub arg_preset_sel_path: &'static str,
    /// Preset chip label for `-d "@sel.dir"`.
    pub arg_preset_sel_dir: &'static str,
    /// Preset chip label for empty args.
    pub arg_preset_empty: &'static str,
    /// Placeholder for shortcut title input.
    pub placeholder_title: &'static str,
    /// Placeholder for shortcut command input.
    pub placeholder_command: &'static str,
    /// Placeholder for shortcut args input.
    pub placeholder_args: &'static str,
    /// Description explaining Shift + Right-Click reveal behavior.
    pub shift_show_all_desc: &'static str,
    /// Description explaining always-admin launch option.
    pub always_admin_desc: &'static str,
    /// Description explaining top quick-action icon strip settings.
    pub toolbar_section_desc: &'static str,
    /// Prefix label before quick-insert arg preset chips.
    pub arg_hint_prefix: &'static str,
    /// Toast when export/import file dialog is cancelled.
    pub toast_cancelled: &'static str,
    /// Tree section header for universal/all-object menu items.
    pub section_common: &'static str,
    /// Tree section header for file menu items.
    pub section_files: &'static str,
    /// Tree section header for folder menu items.
    pub section_folders: &'static str,
    /// Tree section header for desktop/folder background items.
    pub section_desktop: &'static str,
    /// Tree section header for custom submenu groups.
    pub section_custom_groups: &'static str,
    /// Settings row label for current app version.
    pub setting_version: &'static str,
    /// Button label to check for newer GitHub Releases.
    pub btn_check_updates: &'static str,
    /// Button label while update check is in flight.
    pub btn_checking_updates: &'static str,
    /// Button label to open the GitHub Releases web page.
    pub btn_release_page: &'static str,
    /// Button label to download and install the newer version directly in-app.
    pub btn_download_update: &'static str,
    /// Button label to retry a failed in-app update download.
    pub btn_retry_update: &'static str,
    /// Status text while downloading the update package.
    pub update_downloading: &'static str,
    /// Status text while verifying SHA-256 checksum.
    pub update_verifying: &'static str,
    /// Status text right before launching the updater and restarting the app.
    pub update_installing: &'static str,
    /// Prefix shown when in-app update download/install fails.
    pub update_apply_failed_prefix: &'static str,
    /// Modal title for the dedicated update-available dialog.
    pub update_modal_title: &'static str,
    /// Section heading above the changelog notes inside the update modal.
    pub update_notes_heading: &'static str,
    /// Fallback text when a release has no notes attached.
    pub update_notes_empty: &'static str,
    /// Secondary dismiss button in the update modal.
    pub btn_update_later: &'static str,
    /// Status text when running the latest release.
    pub update_up_to_date: &'static str,
    /// Prefix shown before the latest version tag when an update is available.
    pub update_available_prefix: &'static str,
    /// Prefix shown when checking for updates fails.
    pub update_check_failed_prefix: &'static str,
}

/// Returns the complete localized string table for the given language.
#[must_use]
pub const fn strings(lang: Language) -> UiStrings {
    match lang {
        Language::ZhCn => UiStrings {
            app_title: "OpenShellMenu",
            demo_badge: "演示模式",
            col_main_menu: "主右键菜单",
            col_open_with: "打开方式",
            search_placeholder: "搜索…",
            toolbar_section: "文件/文件夹顶部快捷栏",
            shift_show_all: "Shift 临时显示全部",
            groups_section: "自定义分组",
            shortcuts_section: "快捷项",
            btn_preview_diff: "差异预览",
            btn_save_apply: "保存并应用",
            btn_applying: "正在应用…",
            btn_backups: "备份",
            btn_settings: "设置",
            btn_close: "关闭",
            btn_restore: "回滚",
            btn_export_json: "导出配置",
            btn_import_json: "导入配置",
            btn_add_group: "新建分组",
            btn_add_shortcut: "新建快捷项",
            setting_theme: "主题",
            setting_language: "语言",
            setting_effect: "材质",
            setting_always_admin: "总是以管理员运行",
            toggle_on: "开",
            toggle_off: "关",
            protected_warning_prefix: "受保护（不改 HKLM）：",
            toast_saved: "已保存配置（按住 Ctrl + 右键即可热重载）",
            toast_restored: "已回滚并写回快照",
            toast_imported: "已导入配置",
            toast_exported: "已导出配置",
            toast_rename_pending: "当前版本暂不支持改名",
            empty_results: "无匹配项",
            theme_dark: "深色哑光",
            theme_light: "浅色极简",
            scene_all: "全部",
            scene_image: "图片",
            scene_file: "文件",
            scene_dir: "文件夹",
            scene_desktop: "桌面",
            btn_rescan: "重新扫描",
            diff_hkcu_section: "HKCU 变更计划",
            btn_rename: "改名",
            toast_rescanned: "已重新扫描",
            default_group_prefix: "分组",
            default_shortcut_prefix: "操作",
            empty_backups: "暂无备份",
            unassigned_group: "未分组",
            err_backup_failed: "备份失败：",
            err_staged_write: "暂存 shell.nss 失败：",
            err_theme_write: "写入 theme.nss 失败：",
            err_config_save: "保存 config.json 失败：",
            err_hkcu_update: "更新 HKCU 失败：",
            err_apply_failed: "应用失败：",
            err_export_failed: "导出失败：",
            err_import_failed: "导入失败：",
            err_nss_missing: "未找到目标 shell.nss，已拒绝保存以防覆盖",
            err_nss_read: "读取 shell.nss 失败，已拒绝保存：",
            err_restore_failed: "回滚失败：",
            plan_hkcu_prefix: "HKCU：",
            plan_keep_prefix: "保留：",
            plan_protected_prefix: "受保护：",
            loading: "加载中…",
            badge_protected: "受保护",
            ungrouped_label: "顶层",
            no_hkcu_changes: "无 HKCU 变更",
            empty_groups: "暂无自定义分组",
            empty_shortcuts: "暂无快捷项",
            diff_tab_summary: "摘要",
            diff_tab_code: "代码",
            diff_action_add_group: "新增分组",
            diff_action_add_item: "新增项",
            diff_action_hide: "隐藏",
            diff_action_collapse: "折叠",
            diff_action_show: "恢复显示",
            diff_action_remove: "移除",
            diff_no_changes: "无变更",
            diff_col_item: "项目",
            diff_col_change: "变更",
            diff_col_scope: "影响范围",
            scope_images: "图片",
            scope_folders: "文件夹",
            scope_desktop: "桌面空白",
            scope_files: "文件",
            scope_all: "全部",
            diff_tab_compare: "对比",
            diff_before: "修改前",
            diff_after: "修改后",
            setting_engine: "菜单引擎",
            engine_ready: "已就绪",
            engine_missing: "未安装",
            engine_pending: "待安装",
            btn_engine_install: "一键安装引擎",
            btn_engine_enable: "启用 / 修复",
            btn_engine_disable: "停用",
            btn_engine_redetect: "重新检测",
            setting_backend: "工作模式",
            backend_native: "Win11 原生（推荐）",
            backend_nilesoft: "Nilesoft 替换引擎",
            backend_native_desc: "保留 Win11 原生外观与「显示更多选项」，通过 HKCU 单独屏蔽扩展 CLSID（免管理员、可逆）",
            backend_nilesoft_desc: "替换整个菜单为自定义风格，支持折叠分组、Shift 还原与顶部快捷栏",
            toast_saved_native: "已应用到 Win11 原生菜单（重启资源管理器后生效）",
            badge_native_builtin: "系统内建",
            btn_restart_explorer: "重启资源管理器",
            toast_explorer_restarted: "已触发资源管理器重启",
            btn_engine_download: "下载官方引擎",
            toast_engine_enabled: "菜单引擎已启用",
            toast_engine_disabled: "菜单引擎已停用",
            toast_engine_redetected: "已完成引擎检测",
            toast_engine_download_opened: "已打开官方下载页",
            toast_engine_missing_action: "未检测到菜单引擎，请在设置中安装或下载",
            badge_more_options: "显示更多选项",
            badge_dynamic: "动态",
            badge_dynamic_visible: "动态·显示",
            badge_dynamic_hidden: "动态·隐藏",
            badge_dynamic_disabled: "动态·禁用",
            preview_dynamic_section: "条件 / 动态扩展",
            preview_title: "实时菜单预览",
            preview_primary_menu: "一级右键菜单",
            preview_hidden_prefix: "已隐藏",
            preview_back: "返回一级菜单",
            hidden_panel_title: "不显示的项目",
            hidden_empty_hint: "暂无",
            system_hidden_title: "系统 / 软件默认隐藏",
            bandizip_new_folder_hint: "桌面显示为「新建文件夹」",
            btn_edit: "编辑",
            btn_save: "保存",
            btn_cancel: "取消",
            placeholder_ext: "如 pdf",
            label_title: "标题",
            label_command: "命令",
            label_args: "参数",
            label_scene: "场景",
            btn_browse: "浏览…",
            arg_preset_sel_path: "打开选中项",
            arg_preset_sel_dir: "所在目录",
            arg_preset_empty: "无参数",
            placeholder_title: "如：用记事本打开",
            placeholder_command: "程序路径或命令，如 notepad.exe",
            placeholder_args: "可选，可点下方快捷填入",
            arg_hint_prefix: "快捷填入：",
            shift_show_all_desc: "按住 Shift 右键时临时显示被隐藏或折叠的项（仅影响 shell.nss，需保存并应用）",
            always_admin_desc: "启动时默认请求管理员权限，减少保存配置时的 UAC 确认弹窗",
            toolbar_section_desc: "控制文件/文件夹右键顶部的 5 个快捷按钮（桌面空白不显示，需保存并应用）",
            toast_cancelled: "已取消选择",
            section_common: "通用",
            section_files: "文件",
            section_folders: "文件夹",
            section_desktop: "桌面空白",
            section_custom_groups: "自定义分组",
            setting_version: "当前版本",
            btn_check_updates: "检查更新",
            btn_checking_updates: "检查中…",
            btn_release_page: "发行页",
            btn_download_update: "立即下载并更新",
            btn_retry_update: "重试更新",
            update_downloading: "正在下载更新…",
            update_verifying: "正在校验 SHA-256…",
            update_installing: "正在应用更新并自动重启…",
            update_apply_failed_prefix: "自动更新失败：",
            update_modal_title: "发现新版本",
            update_notes_heading: "本次更新内容",
            update_notes_empty: "本次版本包含体验优化与稳定性修复，详细内容可点击「发行页」查看。",
            btn_update_later: "稍后再说",
            update_up_to_date: "当前已是最新版本",
            update_available_prefix: "发现新版本 ",
            update_check_failed_prefix: "检查更新失败：",
        },
        Language::EnUs => UiStrings {
            app_title: "OpenShellMenu",
            demo_badge: "Demo",
            col_main_menu: "Primary Menu",
            col_open_with: "Open with",
            search_placeholder: "Search…",
            toolbar_section: "File/Folder Quick Actions",
            shift_show_all: "Shift reveals all",
            groups_section: "Groups",
            shortcuts_section: "Shortcuts",
            btn_preview_diff: "Diff",
            btn_save_apply: "Save & Apply",
            btn_applying: "Applying...",
            btn_backups: "Backups",
            btn_settings: "Settings",
            btn_close: "Close",
            btn_restore: "Restore",
            btn_export_json: "Export",
            btn_import_json: "Import",
            btn_add_group: "New Group",
            btn_add_shortcut: "New Shortcut",
            setting_theme: "Theme",
            setting_language: "Language",
            setting_effect: "Surface",
            setting_always_admin: "Always run as Admin",
            toggle_on: "ON",
            toggle_off: "OFF",
            protected_warning_prefix: "Protected (HKLM untouched): ",
            toast_saved: "Saved (Ctrl + right-click to hot-reload)",
            toast_restored: "Restored snapshot to disk",
            toast_imported: "Config imported",
            toast_exported: "Config exported",
            toast_rename_pending: "Rename unavailable in this version",
            empty_results: "No matching items",
            theme_dark: "Dark Matte",
            theme_light: "Light Minimal",
            scene_all: "All",
            scene_image: "Image",
            scene_file: "File",
            scene_dir: "Folder",
            scene_desktop: "Desktop",
            btn_rescan: "Rescan",
            diff_hkcu_section: "HKCU Plan",
            btn_rename: "Rename",
            toast_rescanned: "Rescanned",
            default_group_prefix: "Group",
            default_shortcut_prefix: "Action",
            empty_backups: "No backups",
            unassigned_group: "Unassigned",
            err_backup_failed: "Backup failed: ",
            err_staged_write: "Staged shell.nss write failed: ",
            err_theme_write: "theme.nss write failed: ",
            err_config_save: "config.json save failed: ",
            err_hkcu_update: "HKCU update failed: ",
            err_apply_failed: "Apply failed: ",
            err_export_failed: "Export failed: ",
            err_import_failed: "Import failed: ",
            err_nss_missing: "Target shell.nss not found; refusing to overwrite",
            err_nss_read: "Failed to read shell.nss; refusing to save: ",
            err_restore_failed: "Restore failed: ",
            plan_hkcu_prefix: "HKCU: ",
            plan_keep_prefix: "Keep: ",
            plan_protected_prefix: "Protected: ",
            loading: "Loading...",
            badge_protected: "Protected",
            ungrouped_label: "Top-level",
            no_hkcu_changes: "No HKCU changes",
            empty_groups: "No custom groups",
            empty_shortcuts: "No shortcuts",
            diff_tab_summary: "Summary",
            diff_tab_code: "Code",
            diff_action_add_group: "Add group",
            diff_action_add_item: "Add item",
            diff_action_hide: "Hide",
            diff_action_collapse: "Collapse",
            diff_action_show: "Show",
            diff_action_remove: "Remove",
            diff_no_changes: "No changes",
            diff_col_item: "Item",
            diff_col_change: "Change",
            diff_col_scope: "Scope",
            scope_images: "Images",
            scope_folders: "Folders",
            scope_desktop: "Desktop",
            scope_files: "Files",
            scope_all: "All",
            diff_tab_compare: "Compare",
            diff_before: "Before",
            diff_after: "After",
            setting_engine: "Menu Engine",
            engine_ready: "Ready",
            engine_missing: "Missing",
            engine_pending: "Pending",
            btn_engine_install: "Install Engine",
            btn_engine_enable: "Enable / Repair",
            btn_engine_disable: "Disable",
            btn_engine_redetect: "Redetect",
            setting_backend: "Backend Mode",
            backend_native: "Native Win11 (Recommended)",
            backend_nilesoft: "Nilesoft Engine",
            backend_native_desc: "Keep native Win11 menu & 'Show more options'; block individual CLSIDs via HKCU (no admin, reversible)",
            backend_nilesoft_desc: "Replace full menu with custom theme, folding groups, Shift reveal-all, and top icon bar",
            toast_saved_native: "Applied to native Win11 menu (restart Explorer to refresh)",
            badge_native_builtin: "Built-in",
            btn_restart_explorer: "Restart Explorer",
            toast_explorer_restarted: "Explorer restart triggered",
            btn_engine_download: "Download Official",
            toast_engine_enabled: "Menu engine enabled",
            toast_engine_disabled: "Menu engine disabled",
            toast_engine_redetected: "Engine detection updated",
            toast_engine_download_opened: "Opened official releases page",
            toast_engine_missing_action: "Menu engine not found; install or download in Settings",
            badge_more_options: "More options",
            badge_dynamic: "Dynamic",
            badge_dynamic_visible: "Dynamic·On",
            badge_dynamic_hidden: "Dynamic·Off",
            badge_dynamic_disabled: "Dynamic·Disabled",
            preview_dynamic_section: "Dynamic extensions",
            preview_title: "Live Preview",
            preview_primary_menu: "Primary Menu",
            preview_hidden_prefix: "Hidden",
            preview_back: "Back to primary",
            hidden_panel_title: "Hidden items",
            hidden_empty_hint: "None",
            system_hidden_title: "Hidden by system / app",
            bandizip_new_folder_hint: "Shows as 'New folder' on desktop",
            btn_edit: "Edit",
            btn_save: "Save",
            btn_cancel: "Cancel",
            placeholder_ext: "e.g. pdf",
            label_title: "Title",
            label_command: "Command",
            label_args: "Args",
            label_scene: "Scene",
            btn_browse: "Browse…",
            arg_preset_sel_path: "Selected item",
            arg_preset_sel_dir: "Parent folder",
            arg_preset_empty: "No args",
            placeholder_title: "e.g. Open in Notepad",
            placeholder_command: "App path or command",
            placeholder_args: "Optional; pick a preset below",
            arg_hint_prefix: "Presets:",
            shift_show_all_desc: "Hold Shift while right-clicking to reveal hidden/grouped items (shell.nss only; apply to update)",
            always_admin_desc: "Request admin elevation on startup to reduce UAC prompts when saving",
            toolbar_section_desc: "Toggle the 5 quick-action icon buttons on file/folder menus (hidden on desktop; apply to update)",
            toast_cancelled: "Cancelled",
            section_common: "General",
            section_files: "Files",
            section_folders: "Folders",
            section_desktop: "Desktop",
            section_custom_groups: "Custom Groups",
            setting_version: "Version",
            btn_check_updates: "Check Updates",
            btn_checking_updates: "Checking…",
            btn_release_page: "Releases",
            btn_download_update: "Download & Update",
            btn_retry_update: "Retry Update",
            update_downloading: "Downloading update…",
            update_verifying: "Verifying SHA-256…",
            update_installing: "Applying update and restarting…",
            update_apply_failed_prefix: "Update failed: ",
            update_modal_title: "Update Available",
            update_notes_heading: "What's New",
            update_notes_empty: "This release includes improvements and stability fixes. Open Releases for full details.",
            btn_update_later: "Later",
            update_up_to_date: "You are up to date",
            update_available_prefix: "New version ",
            update_check_failed_prefix: "Update check failed: ",
        },
    }
}

/// Formats the compact member count label for a custom group row.
#[must_use]
pub fn group_member_count_label(lang: Language, count: usize) -> String {
    match lang {
        Language::ZhCn => format!("{count} 项"),
        Language::EnUs if count == 1 => "1 item".to_string(),
        Language::EnUs => format!("{count} items"),
    }
}

/// Formats the compact `+added / -removed` summary label.
#[must_use]
pub fn diff_summary_label(lang: Language, added: usize, removed: usize) -> String {
    match lang {
        Language::ZhCn => format!("+{added} / -{removed} 行"),
        Language::EnUs => format!("+{added} / -{removed} lines"),
    }
}

/// Formats the truncation notice shown when Diff preview lines exceed the display cap.
#[must_use]
pub fn diff_truncated_label(lang: Language, omitted: usize) -> String {
    match lang {
        Language::ZhCn => format!("… 其余 {omitted} 行已省略"),
        Language::EnUs => format!("… {omitted} more lines omitted"),
    }
}

/// Localized label for a three-state visibility toggle.
#[must_use]
pub const fn visibility_label(lang: Language, visibility: MenuVisibility) -> &'static str {
    match (lang, visibility) {
        (Language::ZhCn, MenuVisibility::Show) => "显示",
        (Language::ZhCn, MenuVisibility::Group) => "折叠",
        (Language::ZhCn, MenuVisibility::Hide) => "隐藏",
        (Language::EnUs, MenuVisibility::Show) => "Show",
        (Language::EnUs, MenuVisibility::Group) => "Group",
        (Language::EnUs, MenuVisibility::Hide) => "Hide",
    }
}

/// Formats a localized toast when `shell.nss` saved with one or more generation warnings.
#[must_use]
pub fn saved_with_warnings_label(lang: Language, base: &str, warnings: &[String]) -> String {
    let first = warnings.first().map_or("", String::as_str);
    match lang {
        Language::ZhCn => format!("{base}（{} 条警告：{first}）", warnings.len()),
        Language::EnUs => format!("{base} ({} warnings: {first})", warnings.len()),
    }
}

/// Formats a localized partial-success toast when `shell.nss` was written but a follow-up step failed.
#[must_use]
pub fn partial_save_toast(lang: Language, step_prefix: &str, err: &str) -> String {
    match lang {
        Language::ZhCn => format!("shell.nss 已更新，但后续步骤失败 — {step_prefix}{err}"),
        Language::EnUs => format!("shell.nss updated, but follow-up failed — {step_prefix}{err}"),
    }
}

/// Short neutral source badge for primary `shell.nss`-managed items (`HKLM`, `HKCU`, `COM`, `shell.nss`).
#[must_use]
pub fn main_item_source_badge(source: ItemSource, origin: Option<&str>) -> &'static str {
    if let Some(org) = origin {
        if org.contains("AppX") {
            return "AppX";
        }
        if org.contains("COM") {
            return "COM";
        }
    }
    match source {
        ItemSource::ShellNss => "shell.nss",
        ItemSource::Hkcu => "HKCU",
        ItemSource::HklmProtected => "HKLM",
    }
}

/// Localized source badge text distinguishing `HKCU COM (read-only)` from `HKLM Protected`.
#[must_use]
pub fn item_source_label(lang: Language, source: ItemSource, origin: Option<&str>) -> &'static str {
    if let Some(org) = origin {
        if org.contains("HKCU") && org.contains("COM") {
            return match lang {
                Language::ZhCn => "HKCU COM",
                Language::EnUs => "HKCU COM",
            };
        }
    }
    source_label(lang, source)
}

/// Localized source badge text for an entry origin.
#[must_use]
pub const fn source_label(lang: Language, source: ItemSource) -> &'static str {
    match (lang, source) {
        (Language::ZhCn, ItemSource::ShellNss) => "shell.nss",
        (Language::ZhCn, ItemSource::Hkcu) => "HKCU",
        (Language::ZhCn, ItemSource::HklmProtected) => "HKLM 受保护",
        (Language::EnUs, ItemSource::ShellNss) => "shell.nss",
        (Language::EnUs, ItemSource::Hkcu) => "HKCU",
        (Language::EnUs, ItemSource::HklmProtected) => "HKLM Protected",
    }
}

/// Localized label for a status filter selection.
#[must_use]
pub const fn status_filter_label(lang: Language, filter: StatusFilter) -> &'static str {
    match (lang, filter) {
        (Language::ZhCn, StatusFilter::All) => "全部",
        (Language::ZhCn, StatusFilter::Shown) => "已显示",
        (Language::ZhCn, StatusFilter::Grouped) => "已折叠",
        (Language::ZhCn, StatusFilter::Hidden) => "已隐藏",
        (Language::ZhCn, StatusFilter::Protected) => "受保护",
        (Language::EnUs, StatusFilter::All) => "All",
        (Language::EnUs, StatusFilter::Shown) => "Shown",
        (Language::EnUs, StatusFilter::Grouped) => "Grouped",
        (Language::EnUs, StatusFilter::Hidden) => "Hidden",
        (Language::EnUs, StatusFilter::Protected) => "Protected",
    }
}

/// Localized label for each Windows 11 top toolbar button.
#[must_use]
pub const fn toolbar_action_label(lang: Language, action: ToolbarAction) -> &'static str {
    match (lang, action) {
        (Language::ZhCn, ToolbarAction::Cut) => "剪切",
        (Language::ZhCn, ToolbarAction::Copy) => "复制",
        (Language::ZhCn, ToolbarAction::Rename) => "重命名",
        (Language::ZhCn, ToolbarAction::Share) => "共享",
        (Language::ZhCn, ToolbarAction::Delete) => "删除",
        (Language::EnUs, ToolbarAction::Cut) => "Cut",
        (Language::EnUs, ToolbarAction::Copy) => "Copy",
        (Language::EnUs, ToolbarAction::Rename) => "Rename",
        (Language::EnUs, ToolbarAction::Share) => "Share",
        (Language::EnUs, ToolbarAction::Delete) => "Delete",
    }
}

/// Localized label for surface effect presets.
#[must_use]
pub const fn surface_effect_label(lang: Language, effect: SurfaceEffect) -> &'static str {
    match (lang, effect) {
        (Language::ZhCn, SurfaceEffect::Matte) => "哑光",
        (Language::ZhCn, SurfaceEffect::Acrylic) => "亚克力",
        (Language::ZhCn, SurfaceEffect::LiquidGlass) => "液态玻璃",
        (Language::EnUs, SurfaceEffect::Matte) => "Matte",
        (Language::EnUs, SurfaceEffect::Acrylic) => "Acrylic",
        (Language::EnUs, SurfaceEffect::LiquidGlass) => "Liquid Glass",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        diff_summary_label, source_label, status_filter_label, strings, surface_effect_label,
        toolbar_action_label, visibility_label,
    };
    use crate::model::{
        ItemSource, Language, MenuVisibility, StatusFilter, SurfaceEffect, ToolbarAction,
    };

    #[test]
    fn bilingual_strings_are_non_empty_and_distinct() {
        let zh = strings(Language::ZhCn);
        let en = strings(Language::EnUs);
        assert_eq!(zh.app_title, "OpenShellMenu");
        assert_eq!(en.app_title, "OpenShellMenu");
        assert_ne!(zh.col_main_menu, en.col_main_menu);
        assert_ne!(zh.col_open_with, en.col_open_with);
        assert_ne!(zh.toggle_on, en.toggle_on);
        assert_ne!(zh.demo_badge, en.demo_badge);
        assert_ne!(
            diff_summary_label(Language::ZhCn, 2, 1),
            diff_summary_label(Language::EnUs, 2, 1)
        );
    }

    #[test]
    fn enum_labels_cover_all_variants() {
        for lang in [Language::ZhCn, Language::EnUs] {
            for vis in [
                MenuVisibility::Show,
                MenuVisibility::Group,
                MenuVisibility::Hide,
            ] {
                assert!(!visibility_label(lang, vis).is_empty());
            }
            for src in [
                ItemSource::ShellNss,
                ItemSource::Hkcu,
                ItemSource::HklmProtected,
            ] {
                assert!(!source_label(lang, src).is_empty());
            }
            for filter in [
                StatusFilter::All,
                StatusFilter::Shown,
                StatusFilter::Grouped,
                StatusFilter::Hidden,
                StatusFilter::Protected,
            ] {
                assert!(!status_filter_label(lang, filter).is_empty());
            }
            for action in ToolbarAction::all() {
                assert!(!toolbar_action_label(lang, action).is_empty());
            }
            for eff in [
                SurfaceEffect::Matte,
                SurfaceEffect::Acrylic,
                SurfaceEffect::LiquidGlass,
            ] {
                assert!(!surface_effect_label(lang, eff).is_empty());
            }
        }
    }
}
