//! Hybrid context-menu & OpenWith scanner with built-in bilingual friendly-name dictionary.
//!
//! On Windows (`#[cfg(windows)]`), reads `HKCR` / `HKCU` shell keys and AppX metadata
//! (strictly read-only). On non-Windows hosts, returns a deterministic demo dataset
//! covering every item from the v1.1 specification so tests and previews run everywhere.

use crate::model::{
    ItemSource, MenuChildItem, MenuItem, MenuVisibility, OpenWithEntry, ProtectionInfo,
    RuntimeState, SceneFilter, StatusFilter,
};

/// Common file extensions scanned by default for `HKCU\...\FileExts\<ext>\OpenWithList`.
pub const DEFAULT_OPENWITH_EXTS: &[&str] = &[
    ".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif", ".psd", ".docx", ".doc", ".xlsx", ".xls",
    ".pptx", ".ppt", ".pdf", ".txt", ".md", ".json", ".html", ".zip", ".7z", ".mp4", ".mp3",
];

/// Bilingual friendly-name & category lookup result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FriendlyMeta {
    /// Friendly Chinese display name.
    pub display_zh: &'static str,
    /// Friendly English display name.
    pub display_en: &'static str,
    /// Category label in Chinese.
    pub category_zh: &'static str,
    /// Category label in English.
    pub category_en: &'static str,
}

/// Complete scan snapshot returned by [`scan_all`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanResult {
    /// Primary right-click menu entries.
    pub main_items: Vec<MenuItem>,
    /// Right-hand "Open with →" entries.
    pub open_with_items: Vec<OpenWithEntry>,
    /// True when deterministic demo data was used instead of live Windows registry reads.
    pub is_demo_data: bool,
}

/// Looks up a friendly bilingual name and category for known shell / AppX / OpenWith keys.
#[must_use]
pub fn lookup_friendly_name(raw_key: &str) -> Option<FriendlyMeta> {
    let key = raw_key.trim().to_ascii_lowercase();
    let meta = match key.as_str() {
        "microsoft.windowsnotepad" => FriendlyMeta {
            display_zh: "记事本",
            display_en: "Notepad",
            category_zh: "系统",
            category_en: "System",
        },
        "potplayermini64.exe" => FriendlyMeta {
            display_zh: "PotPlayer",
            display_en: "PotPlayer",
            category_zh: "媒体",
            category_en: "Media",
        },
        "figma.exe" => FriendlyMeta {
            display_zh: "Figma",
            display_en: "Figma",
            category_zh: "设计",
            category_en: "Design",
        },
        "clipchamp.clipchamp" => FriendlyMeta {
            display_zh: "使用 Clipchamp 进行编辑",
            display_en: "Edit with Clipchamp",
            category_zh: "媒体",
            category_en: "Media",
        },
        "lenovosafemenu" => FriendlyMeta {
            display_zh: "使用联想电脑管家进行扫描",
            display_en: "Scan with Lenovo PC Manager",
            category_zh: "安全",
            category_en: "Security",
        },
        "copyaspathmenu" => FriendlyMeta {
            display_zh: "复制文件地址",
            display_en: "Copy as path",
            category_zh: "系统",
            category_en: "System",
        },
        "sendto" => FriendlyMeta {
            display_zh: "发送到",
            display_en: "Send to",
            category_zh: "系统",
            category_en: "System",
        },
        "pintostartscreen" => FriendlyMeta {
            display_zh: "固定到“开始”",
            display_en: "Pin to Start",
            category_zh: "系统",
            category_en: "System",
        },
        "modernsharing" => FriendlyMeta {
            display_zh: "共享",
            display_en: "Share",
            category_zh: "系统",
            category_en: "System",
        },
        "imageresizercommand" => FriendlyMeta {
            display_zh: "调整图像大小",
            display_en: "Resize with Image Resizer",
            category_zh: "PowerToys",
            category_en: "PowerToys",
        },
        "leappstorermenufilerecommend" => FriendlyMeta {
            display_zh: "联想商店文件推荐",
            display_en: "Lenovo Store Recommendations",
            category_zh: "商店扩展",
            category_en: "Store Ext",
        },
        "leappstoresetdesktop" => FriendlyMeta {
            display_zh: "设为桌面壁纸（联想）",
            display_en: "Set as desktop wallpaper (Lenovo)",
            category_zh: "商店扩展",
            category_en: "Store Ext",
        },
        "leappstoresetscreensaver" => FriendlyMeta {
            display_zh: "设为屏保（联想）",
            display_en: "Set as screensaver (Lenovo)",
            category_zh: "商店扩展",
            category_en: "Store Ext",
        },
        "appstoreextex" => FriendlyMeta {
            display_zh: "联想应用商店扩展",
            display_en: "Lenovo App Store Extension",
            category_zh: "商店扩展",
            category_en: "Store Ext",
        },
        "excel.exe" => FriendlyMeta {
            display_zh: "Microsoft Excel",
            display_en: "Microsoft Excel",
            category_zh: "Office",
            category_en: "Office",
        },
        "winword.exe" => FriendlyMeta {
            display_zh: "Microsoft Word",
            display_en: "Microsoft Word",
            category_zh: "Office",
            category_en: "Office",
        },
        "pickerhost.exe" => FriendlyMeta {
            display_zh: "Windows 选择器",
            display_en: "Windows File Picker",
            category_zh: "系统",
            category_en: "System",
        },
        "open" | "打开" => FriendlyMeta {
            display_zh: "打开",
            display_en: "Open",
            category_zh: "基础",
            category_en: "Core",
        },
        "openwith" | "open with" | "打开方式" => FriendlyMeta {
            display_zh: "打开方式",
            display_en: "Open with",
            category_zh: "基础",
            category_en: "Core",
        },
        "aiactions" | "ai actions" | "ai 操作" => FriendlyMeta {
            display_zh: "AI 操作",
            display_en: "AI Actions",
            category_zh: "系统智能",
            category_en: "AI",
        },
        "share" | "sharewith" | "共享对象" => FriendlyMeta {
            display_zh: "共享对象",
            display_en: "Share",
            category_zh: "系统",
            category_en: "System",
        },
        "setdesktopwallpaper" | "设为桌面背景" => FriendlyMeta {
            display_zh: "设为桌面背景",
            display_en: "Set as desktop background",
            category_zh: "图片",
            category_en: "Image",
        },
        "rotate" | "rotate90" | "旋转" => FriendlyMeta {
            display_zh: "旋转",
            display_en: "Rotate",
            category_zh: "图片",
            category_en: "Image",
        },
        "addtofavorites" | "添加到收藏夹" => FriendlyMeta {
            display_zh: "添加到收藏夹",
            display_en: "Add to Favorites",
            category_zh: "系统",
            category_en: "System",
        },
        "compress" | "compressedfolder" | "压缩到" => FriendlyMeta {
            display_zh: "压缩到",
            display_en: "Compress to",
            category_zh: "压缩",
            category_en: "Archive",
        },
        "copyaspath" | "复制文件地址" => FriendlyMeta {
            display_zh: "复制文件地址",
            display_en: "Copy as path",
            category_zh: "基础",
            category_en: "Core",
        },
        "properties" | "属性" => FriendlyMeta {
            display_zh: "属性",
            display_en: "Properties",
            category_zh: "基础",
            category_en: "Core",
        },
        "bandizip" => FriendlyMeta {
            display_zh: "Bandizip",
            display_en: "Bandizip",
            category_zh: "压缩",
            category_en: "Archive",
        },
        "clipchamp" => FriendlyMeta {
            display_zh: "使用 Clipchamp 进行编辑",
            display_en: "Edit with Clipchamp",
            category_zh: "媒体",
            category_en: "Media",
        },
        "imageresizer" | "图像大小调整器" => FriendlyMeta {
            display_zh: "图像大小调整器 (经典)",
            display_en: "Image Resizer (Classic)",
            category_zh: "PowerToys",
            category_en: "PowerToys",
        },
        "powerrename" => FriendlyMeta {
            display_zh: "PowerRename",
            display_en: "PowerRename",
            category_zh: "PowerToys",
            category_en: "PowerToys",
        },
        "qqsend" | "通过qq发送到" => FriendlyMeta {
            display_zh: "通过QQ发送到",
            display_en: "Send via QQ",
            category_zh: "社交",
            category_en: "Social",
        },
        "vscode" | "code" => FriendlyMeta {
            display_zh: "Code",
            display_en: "Open with Code",
            category_zh: "开发",
            category_en: "Development",
        },
        "photosedit" | "照片编辑" => FriendlyMeta {
            display_zh: "照片编辑",
            display_en: "Edit with Photos",
            category_zh: "图片",
            category_en: "Image",
        },
        "paintedit" | "画图编辑" => FriendlyMeta {
            display_zh: "画图编辑",
            display_en: "Edit with Paint",
            category_zh: "图片",
            category_en: "Image",
        },
        "notepadedit" | "记事本编辑" => FriendlyMeta {
            display_zh: "记事本编辑",
            display_en: "Edit in Notepad",
            category_zh: "编辑",
            category_en: "Editor",
        },
        "viewrs" | "viewrs.exe" => FriendlyMeta {
            display_zh: "ViewRS",
            display_en: "ViewRS",
            category_zh: "图片",
            category_en: "Image",
        },
        "workbuddy" | "workbuddy.exe" => FriendlyMeta {
            display_zh: "WorkBuddy",
            display_en: "WorkBuddy",
            category_zh: "效率",
            category_en: "Productivity",
        },
        "mspaint" | "mspaint.exe" | "画图" => FriendlyMeta {
            display_zh: "画图",
            display_en: "Paint",
            category_zh: "图片",
            category_en: "Image",
        },
        "snippingtool" | "snippingtool.exe" | "截图工具" => FriendlyMeta {
            display_zh: "截图工具",
            display_en: "Snipping Tool",
            category_zh: "图片",
            category_en: "Image",
        },
        "photos" | "microsoft.windows.photos" | "照片" => FriendlyMeta {
            display_zh: "照片",
            display_en: "Photos",
            category_zh: "图片",
            category_en: "Image",
        },
        "searchstore_app" | "在应用商店中搜索" => FriendlyMeta {
            display_zh: "在应用商店中搜索",
            display_en: "Search in App Store",
            category_zh: "商店注入",
            category_en: "Store Injection",
        },
        "searchstore_ms" | "搜索 microsoft store" => FriendlyMeta {
            display_zh: "搜索 Microsoft Store",
            display_en: "Search Microsoft Store",
            category_zh: "商店注入",
            category_en: "Store Injection",
        },
        "lenovoappstore" | "lenovoappstore.exe" => FriendlyMeta {
            display_zh: "联想应用商店",
            display_en: "Lenovo App Store",
            category_zh: "应用商店",
            category_en: "Store",
        },
        "o+connect" | "o+connect.exe" | "oppoconnect" => FriendlyMeta {
            display_zh: "O+ 互联",
            display_en: "O+ Connect",
            category_zh: "互联",
            category_en: "Connect",
        },
        "chrome" | "chrome.exe" => FriendlyMeta {
            display_zh: "Google Chrome",
            display_en: "Google Chrome",
            category_zh: "浏览器",
            category_en: "Browser",
        },
        "msedge" | "msedge.exe" => FriendlyMeta {
            display_zh: "Microsoft Edge",
            display_en: "Microsoft Edge",
            category_zh: "浏览器",
            category_en: "Browser",
        },
        "notepad" | "notepad.exe" => FriendlyMeta {
            display_zh: "记事本",
            display_en: "Notepad",
            category_zh: "编辑",
            category_en: "Editor",
        },
        "photoshop" | "photoshop.exe" => FriendlyMeta {
            display_zh: "Adobe Photoshop",
            display_en: "Adobe Photoshop",
            category_zh: "图片",
            category_en: "Image",
        },
        "code.exe" => FriendlyMeta {
            display_zh: "VS Code",
            display_en: "VS Code",
            category_zh: "开发",
            category_en: "Development",
        },
        "pintohomefile" => FriendlyMeta {
            display_zh: "添加到收藏夹",
            display_en: "Add to Favorites",
            category_zh: "系统",
            category_en: "System",
        },
        "removeproperties" => FriendlyMeta {
            display_zh: "移除属性",
            display_en: "Remove properties",
            category_zh: "系统",
            category_en: "System",
        },
        "git_gui" => FriendlyMeta {
            display_zh: "Git GUI",
            display_en: "Git GUI",
            category_zh: "开发",
            category_en: "Development",
        },
        "git_shell" => FriendlyMeta {
            display_zh: "Git Bash",
            display_en: "Git Bash",
            category_zh: "开发",
            category_en: "Development",
        },
        "cmd" => FriendlyMeta {
            display_zh: "命令提示符",
            display_en: "Command Prompt",
            category_zh: "终端",
            category_en: "Terminal",
        },
        "powershell" => FriendlyMeta {
            display_zh: "PowerShell",
            display_en: "PowerShell",
            category_zh: "终端",
            category_en: "Terminal",
        },
        "find" => FriendlyMeta {
            display_zh: "搜索",
            display_en: "Search",
            category_zh: "系统",
            category_en: "System",
        },
        "updateencryptionsettings" => FriendlyMeta {
            display_zh: "更新加密设置",
            display_en: "Update encryption settings",
            category_zh: "安全",
            category_en: "Security",
        },
        "updateencryptionsettingswork" => FriendlyMeta {
            display_zh: "更新加密设置（工作）",
            display_en: "Update encryption settings (Work)",
            category_zh: "安全",
            category_en: "Security",
        },
        "oppoconnectshare" => FriendlyMeta {
            display_zh: "OPPO 互传",
            display_en: "OPPO Connect Share",
            category_zh: "互联",
            category_en: "Connect",
        },
        "zcode.openinzcode" => FriendlyMeta {
            display_zh: "用 ZCode 打开",
            display_en: "Open in ZCode",
            category_zh: "开发",
            category_en: "Development",
        },
        "anycode" => FriendlyMeta {
            display_zh: "在代码编辑器打开",
            display_en: "Open with Code",
            category_zh: "开发",
            category_en: "Development",
        },
        "wsl" => FriendlyMeta {
            display_zh: "WSL",
            display_en: "WSL",
            category_zh: "终端",
            category_en: "Terminal",
        },
        "decrypt" => FriendlyMeta {
            display_zh: "解密",
            display_en: "Decrypt",
            category_zh: "安全",
            category_en: "Security",
        },
        "leappstoreextwpr" => FriendlyMeta {
            display_zh: "联想应用商店（新版）",
            display_en: "Lenovo App Store (Modern)",
            category_zh: "商店扩展",
            category_en: "Store Ext",
        },
        "a0contextmenuext" | "contextmenuext" => FriendlyMeta {
            display_zh: "联想电脑管家（新版）",
            display_en: "Lenovo PC Manager (Modern)",
            category_zh: "系统扩展",
            category_en: "System Ext",
        },
        "new" => FriendlyMeta {
            display_zh: "新建",
            display_en: "New",
            category_zh: "系统",
            category_en: "System",
        },
        "powerrenameext" => FriendlyMeta {
            display_zh: "使用 PowerRename 重命名 (经典)",
            display_en: "PowerRename (Classic)",
            category_zh: "PowerToys",
            category_en: "PowerToys",
        },
        "powerrenamecommand" => FriendlyMeta {
            display_zh: "使用 PowerRename 重命名",
            display_en: "Rename with PowerRename",
            category_zh: "PowerToys",
            category_en: "PowerToys",
        },
        "aabdzctx" | "bandizipshellmenu" | "bandizipshellextension" => FriendlyMeta {
            display_zh: "Bandizip",
            display_en: "Bandizip",
            category_zh: "压缩",
            category_en: "Archive",
        },
        "sharing" => FriendlyMeta {
            display_zh: "授予访问权限",
            display_en: "Give access to",
            category_zh: "系统",
            category_en: "System",
        },
        "workfolders" => FriendlyMeta {
            display_zh: "工作文件夹",
            display_en: "Work Folders",
            category_zh: "系统",
            category_en: "System",
        },
        "odshlext" => FriendlyMeta {
            display_zh: "联想应用商店扩展",
            display_en: "Lenovo App Store Ext",
            category_zh: "商店扩展",
            category_en: "Store Ext",
        },
        "menumanagerextex" => FriendlyMeta {
            display_zh: "联想电脑管家右键扩展",
            display_en: "Lenovo PC Manager Ext",
            category_zh: "系统扩展",
            category_en: "System Ext",
        },
        "display" => FriendlyMeta {
            display_zh: "显示设置",
            display_en: "Display settings",
            category_zh: "桌面",
            category_en: "Desktop",
        },
        "personalize" => FriendlyMeta {
            display_zh: "个性化",
            display_en: "Personalize",
            category_zh: "桌面",
            category_en: "Desktop",
        },
        "openterminalhere" => FriendlyMeta {
            display_zh: "在终端中打开",
            display_en: "Open in Terminal",
            category_zh: "终端",
            category_en: "Terminal",
        },
        "openwithcode" => FriendlyMeta {
            display_zh: "通过 Code 打开",
            display_en: "Open with Code",
            category_zh: "开发",
            category_en: "Development",
        },
        "openinnotepad" => FriendlyMeta {
            display_zh: "在记事本中编辑",
            display_en: "Edit in Notepad",
            category_zh: "编辑",
            category_en: "Editor",
        },
        "editinpaint" => FriendlyMeta {
            display_zh: "使用画图编辑",
            display_en: "Edit with Paint",
            category_zh: "图片",
            category_en: "Image",
        },
        "ashelledit" | "shelledit" => FriendlyMeta {
            display_zh: "使用照片编辑",
            display_en: "Edit with Photos",
            category_zh: "图片",
            category_en: "Image",
        },
        "openprojectincodex" => FriendlyMeta {
            display_zh: "在 Codex 中打开",
            display_en: "Open in Codex",
            category_zh: "开发",
            category_en: "Development",
        },
        "qqextension" => FriendlyMeta {
            display_zh: "通过QQ发送到",
            display_en: "Send via QQ",
            category_zh: "社交",
            category_en: "Social",
        },
        "open with encryptionmenu" => FriendlyMeta {
            display_zh: "加密菜单",
            display_en: "Encryption Menu",
            category_zh: "安全",
            category_en: "Security",
        },
        "quarkclouddriveai.contextmenu" => FriendlyMeta {
            display_zh: "夸克网盘 AI",
            display_en: "Quark Cloud Drive AI",
            category_zh: "云盘",
            category_en: "Cloud Drive",
        },
        _ => return None,
    };
    Some(meta)
}

/// Returns a concise inline functional description for known obscure system/app verbs.
///
/// Returns `None` for unrecognized items so the UI never fabricates descriptions.
#[must_use]
pub fn lookup_item_description(
    raw_key: &str,
    lang: crate::model::Language,
) -> Option<&'static str> {
    let key = raw_key.trim().to_ascii_lowercase();
    let (zh, en) = match key.as_str() {
        "oppoconnectshare" => ("跨设备发送文件", "Send files across devices"),
        "zcode.openinzcode" => ("编辑器打开", "Open in editor"),
        "pintohomefile" => ("添加到左侧栏", "Pin to sidebar"),
        "removeproperties" => ("清除文件元数据", "Strip file metadata"),
        "updateencryptionsettingswork" => ("企业 EFS 加密选项", "Work EFS encryption"),
        "updateencryptionsettings" => ("Windows 文件加密选项", "Windows file encryption"),
        "anycode" => ("VS Code 扩展菜单", "VS Code shell action"),
        "cmd" => ("在此处打开 CMD", "Open CMD here"),
        "find" => ("在此文件夹搜索文件", "Search files here"),
        "git_gui" => ("图形化 Git 工具", "Git GUI client"),
        "git_shell" => ("打开 Git 命令行", "Open Git Bash"),
        "powershell" => ("在此处打开 PowerShell", "Open PowerShell here"),
        "wsl" => ("在 Linux 子系统打开", "Open in Linux subsystem"),
        "new" => ("新建子菜单（经典）", "New submenu (classic)"),
        "powerrenameext" => ("批量重命名（经典扩展）", "Bulk rename (classic handler)"),
        "powerrenamecommand" => ("Win11 新版批量重命名", "Win11 modern bulk rename"),
        "aabdzctx" => ("压缩菜单（经典扩展）", "Archive menu (classic handler)"),
        "bandizipshellmenu" | "bandizipshellextension" => (
            "Win11 新版扩展（桌面显示为「新建文件夹」）",
            "Win11 modern extension (shows as 'New folder' on desktop)",
        ),
        "sharing" => ("共享扩展（经典）", "Sharing handler (classic)"),
        "workfolders" => ("企业工作文件夹同步", "Work Folders sync"),
        "odshlext" => (
            "经典菜单 · CAppStoreShlExtEx",
            "Classic menu · CAppStoreShlExtEx",
        ),
        "menumanagerextex" => ("电脑管家菜单管理扩展", "PC Manager menu handler"),
        "display" => ("桌面显示与分辨率", "Display & resolution"),
        "personalize" => ("主题、壁纸与颜色", "Themes, wallpaper & colors"),
        "openterminalhere" => ("Win11 新版终端菜单", "Win11 modern Terminal menu"),
        "openwithcode" => ("Win11 新版 VS Code 菜单", "Win11 modern VS Code menu"),
        "openinnotepad" => ("Win11 新版记事本菜单", "Win11 modern Notepad menu"),
        "editinpaint" => ("Win11 新版画图菜单", "Win11 modern Paint menu"),
        "ashelledit" | "shelledit" => ("Win11 新版照片菜单", "Win11 modern Photos menu"),
        "openprojectincodex" => ("Win11 新版 Codex 菜单", "Win11 modern Codex menu"),
        "qqextension" => ("Win11 新版 QQ 菜单", "Win11 modern QQ menu"),
        _ => return None,
    };
    Some(match lang {
        crate::model::Language::ZhCn => zh,
        crate::model::Language::EnUs => en,
    })
}

/// Resolves an optional concise inline description for a primary [`MenuItem`].
#[must_use]
pub fn friendly_menu_description(item: &MenuItem, lang: crate::model::Language) -> Option<String> {
    lookup_item_description(&item.raw_key, lang)
        .or_else(|| lookup_item_description(&item.id, lang))
        .or_else(|| lookup_item_description(&item.display_zh, lang))
        .or_else(|| lookup_item_description(&item.display_en, lang))
        .map(str::to_string)
}

/// Resolves a user-friendly display name for a primary [`MenuItem`] without mutating its `id`.
#[must_use]
pub fn friendly_menu_display_name(item: &MenuItem, lang: crate::model::Language) -> String {
    let raw = match lang {
        crate::model::Language::ZhCn => item.display_zh.trim(),
        crate::model::Language::EnUs => item.display_en.trim(),
    };
    if let Some(meta) = lookup_friendly_name(raw)
        .or_else(|| lookup_friendly_name(&item.raw_key))
        .or_else(|| lookup_friendly_name(&item.id))
    {
        return match lang {
            crate::model::Language::ZhCn => meta.display_zh.to_string(),
            crate::model::Language::EnUs => meta.display_en.to_string(),
        };
    }
    raw.to_string()
}

/// Converts raw OpenWith registry names (UWP AUMIDs, `.exe` filenames) into clean display names.
#[must_use]
pub fn friendly_open_with_name(raw_name: &str, lang: crate::model::Language) -> String {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let no_bang = trimmed.split('!').next().unwrap_or(trimmed);
    let stripped_uwp = match no_bang.rfind('_') {
        Some(pos) if pos > 0 && no_bang.len() - pos >= 8 => &no_bang[..pos],
        _ => no_bang,
    };
    let lower = stripped_uwp.to_ascii_lowercase();
    if let Some(meta) = lookup_friendly_name(trimmed).or_else(|| lookup_friendly_name(&lower)) {
        return match lang {
            crate::model::Language::ZhCn => meta.display_zh.to_string(),
            crate::model::Language::EnUs => meta.display_en.to_string(),
        };
    }
    if lower.ends_with(".exe") {
        return stripped_uwp[..stripped_uwp.len() - 4].to_string();
    }
    stripped_uwp.to_string()
}

/// Returns the best user-facing display name for an [`OpenWithEntry`], preferring our
/// curated bilingual dictionary, then Windows's live `SHAssocEnumHandlers` UI label
/// stored in `display_zh`/`display_en`, and finally [`friendly_open_with_name`].
#[must_use]
pub fn friendly_open_with_display_name(
    entry: &OpenWithEntry,
    lang: crate::model::Language,
) -> String {
    let trimmed = entry.raw_name.trim();
    let no_bang = trimmed.split('!').next().unwrap_or(trimmed);
    let stripped_uwp = match no_bang.rfind('_') {
        Some(pos) if pos > 0 && no_bang.len() - pos >= 8 => &no_bang[..pos],
        _ => no_bang,
    };
    let lower = stripped_uwp.to_ascii_lowercase();
    if let Some(meta) = lookup_friendly_name(trimmed).or_else(|| lookup_friendly_name(&lower)) {
        return match lang {
            crate::model::Language::ZhCn => meta.display_zh.to_string(),
            crate::model::Language::EnUs => meta.display_en.to_string(),
        };
    }
    let stored = match lang {
        crate::model::Language::ZhCn => entry.display_zh.trim(),
        crate::model::Language::EnUs => entry.display_en.trim(),
    };
    if !stored.is_empty() && !stored.eq_ignore_ascii_case(trimmed) {
        return stored.to_string();
    }
    friendly_open_with_name(trimmed, lang)
}

/// Scans the host for context-menu and OpenWith entries.
#[must_use]
pub fn scan_all() -> ScanResult {
    #[cfg(windows)]
    {
        scan_windows()
    }
    #[cfg(not(windows))]
    {
        demo_scan_result()
    }
}

/// Deterministic demo dataset mirroring a typical Windows 11 + Nilesoft Shell + Lenovo machine.
#[must_use]
pub fn demo_scan_result() -> ScanResult {
    let main_items = vec![
        demo_item(
            "open",
            "Open",
            ItemSource::ShellNss,
            vec![SceneFilter::File, SceneFilter::Dir],
            MenuVisibility::Show,
            None,
            None,
        ),
        demo_item(
            "openwith",
            "OpenWith",
            ItemSource::ShellNss,
            vec![SceneFilter::File, SceneFilter::Image],
            MenuVisibility::Show,
            None,
            None,
        ),
        demo_item(
            "aiactions",
            "AIActions",
            ItemSource::HklmProtected,
            vec![SceneFilter::Image, SceneFilter::File],
            MenuVisibility::Hide,
            None,
            Some(ProtectionInfo {
                origin: "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Shell Extensions"
                    .to_string(),
                reason_zh: "系统级 AppX/Shell 扩展；已通过 shell.nss 规则屏蔽，不修改 HKLM"
                    .to_string(),
                reason_en:
                    "System AppX/Shell extension; masked via shell.nss without touching HKLM"
                        .to_string(),
            }),
        ),
        demo_item(
            "share",
            "ShareWith",
            ItemSource::ShellNss,
            vec![SceneFilter::File, SceneFilter::Image],
            MenuVisibility::Group,
            Some("group_more".to_string()),
            None,
        ),
        demo_item(
            "setdesktopwallpaper",
            "SetDesktopWallpaper",
            ItemSource::ShellNss,
            vec![SceneFilter::Image],
            MenuVisibility::Group,
            Some("group_media".to_string()),
            None,
        ),
        demo_item(
            "rotate",
            "Rotate90",
            ItemSource::ShellNss,
            vec![SceneFilter::Image],
            MenuVisibility::Group,
            Some("group_media".to_string()),
            None,
        ),
        demo_item(
            "addtofavorites",
            "AddToFavorites",
            ItemSource::ShellNss,
            vec![SceneFilter::File, SceneFilter::Dir],
            MenuVisibility::Hide,
            None,
            None,
        ),
        demo_item(
            "compress",
            "CompressedFolder",
            ItemSource::ShellNss,
            vec![SceneFilter::File, SceneFilter::Dir],
            MenuVisibility::Show,
            None,
            None,
        ),
        demo_item(
            "copyaspath",
            "CopyAsPath",
            ItemSource::ShellNss,
            vec![SceneFilter::File, SceneFilter::Dir],
            MenuVisibility::Show,
            None,
            None,
        ),
        demo_item(
            "properties",
            "Properties",
            ItemSource::ShellNss,
            vec![SceneFilter::All, SceneFilter::Desktop],
            MenuVisibility::Show,
            None,
            None,
        ),
        demo_item(
            "bandizip",
            "Bandizip",
            ItemSource::Hkcu,
            vec![SceneFilter::File, SceneFilter::Dir],
            MenuVisibility::Show,
            None,
            None,
        ),
        demo_item(
            "clipchamp",
            "Clipchamp",
            ItemSource::HklmProtected,
            vec![SceneFilter::Image, SceneFilter::File],
            MenuVisibility::Hide,
            None,
            Some(ProtectionInfo {
                origin: "AppX Package (Clipchamp)".to_string(),
                reason_zh: "微软商店预装包；仅在 Nilesoft Shell 视图中隐藏，不卸载应用".to_string(),
                reason_en: "Store AppX package; hidden in Nilesoft Shell view without uninstalling"
                    .to_string(),
            }),
        ),
        demo_item(
            "imageresizer",
            "ImageResizer",
            ItemSource::Hkcu,
            vec![SceneFilter::Image],
            MenuVisibility::Group,
            Some("group_media".to_string()),
            None,
        ),
        demo_item(
            "powerrename",
            "PowerRename",
            ItemSource::Hkcu,
            vec![SceneFilter::File, SceneFilter::Dir],
            MenuVisibility::Show,
            None,
            None,
        ),
        demo_item(
            "qqsend",
            "QQSend",
            ItemSource::Hkcu,
            vec![SceneFilter::File, SceneFilter::Image],
            MenuVisibility::Hide,
            None,
            None,
        ),
        demo_item(
            "vscode",
            "Code",
            ItemSource::Hkcu,
            vec![SceneFilter::File, SceneFilter::Dir, SceneFilter::Desktop],
            MenuVisibility::Show,
            None,
            None,
        ),
        demo_item(
            "photosedit",
            "PhotosEdit",
            ItemSource::ShellNss,
            vec![SceneFilter::Image],
            MenuVisibility::Group,
            Some("group_media".to_string()),
            None,
        ),
        demo_item(
            "paintedit",
            "PaintEdit",
            ItemSource::ShellNss,
            vec![SceneFilter::Image],
            MenuVisibility::Group,
            Some("group_media".to_string()),
            None,
        ),
        demo_item(
            "notepadedit",
            "NotepadEdit",
            ItemSource::ShellNss,
            vec![SceneFilter::File],
            MenuVisibility::Show,
            None,
            None,
        ),
    ];

    let open_with_items = vec![
        demo_openwith(
            "ow_viewrs",
            "ViewRS.exe",
            "OpenWithList",
            ".png",
            ItemSource::Hkcu,
            MenuVisibility::Show,
            None,
        ),
        demo_openwith(
            "ow_workbuddy",
            "WorkBuddy.exe",
            "OpenWithList",
            ".png",
            ItemSource::Hkcu,
            MenuVisibility::Show,
            None,
        ),
        demo_openwith(
            "ow_paint",
            "mspaint.exe",
            "OpenWithList",
            ".png",
            ItemSource::Hkcu,
            MenuVisibility::Group,
            None,
        ),
        demo_openwith(
            "ow_snippingtool",
            "SnippingTool.exe",
            "OpenWithProgids",
            ".png",
            ItemSource::Hkcu,
            MenuVisibility::Hide,
            None,
        ),
        demo_openwith(
            "ow_photos",
            "Microsoft.Windows.Photos",
            "AppX",
            ".png",
            ItemSource::Hkcu,
            MenuVisibility::Show,
            None,
        ),
        demo_openwith(
            "ow_store_lenovo",
            "在应用商店中搜索",
            "HKLM\\SOFTWARE\\Classes",
            "*",
            ItemSource::HklmProtected,
            MenuVisibility::Hide,
            Some(ProtectionInfo {
                origin: "联想应用商店 (HKLM)".to_string(),
                reason_zh: "来自 HKLM / 联想应用商店注入；安全策略拒绝直接修改 HKLM 或卸载联想软件"
                    .to_string(),
                reason_en: "Injected by Lenovo App Store (HKLM); policy forbids modifying HKLM or uninstalling Lenovo software".to_string(),
            }),
        ),
        demo_openwith(
            "ow_store_ms",
            "搜索 Microsoft Store",
            "HKLM\\SOFTWARE\\Classes",
            "*",
            ItemSource::HklmProtected,
            MenuVisibility::Hide,
            Some(ProtectionInfo {
                origin: "Microsoft Store (HKLM)".to_string(),
                reason_zh: "系统默认商店查询项；可尝试生成 HKCU 屏蔽策略，无法完全移除时标为受保护"
                    .to_string(),
                reason_en: "System Store lookup entry; HKCU override policy attempted, marked Protected when locked".to_string(),
            }),
        ),
    ];

    ScanResult {
        main_items,
        open_with_items,
        is_demo_data: true,
    }
}

fn demo_item(
    id: &str,
    raw_key: &str,
    source: ItemSource,
    scenes: Vec<SceneFilter>,
    visibility: MenuVisibility,
    group_id: Option<String>,
    protection: Option<ProtectionInfo>,
) -> MenuItem {
    let meta = lookup_friendly_name(id).unwrap_or(FriendlyMeta {
        display_zh: "未知项",
        display_en: "Unknown",
        category_zh: "其他",
        category_en: "Other",
    });
    MenuItem {
        id: id.to_string(),
        raw_key: raw_key.to_string(),
        display_zh: meta.display_zh.to_string(),
        display_en: meta.display_en.to_string(),
        category_zh: meta.category_zh.to_string(),
        category_en: meta.category_en.to_string(),
        source,
        scenes,
        visibility,
        group_id,
        protection,
        in_more_options: false,
        is_dynamic: false,
        probe_clsid: None,
        probe_kind: None,
        runtime_state: None,
        children: Vec::new(),
        icon_path: None,
        scene_states: std::collections::BTreeMap::new(),
        scene_order: std::collections::BTreeMap::new(),
    }
}

fn demo_openwith(
    id: &str,
    raw_name: &str,
    registry_scope: &str,
    extension: &str,
    source: ItemSource,
    visibility: MenuVisibility,
    protection: Option<ProtectionInfo>,
) -> OpenWithEntry {
    let lookup_key = if id == "ow_store_lenovo" {
        "searchstore_app"
    } else if id == "ow_store_ms" {
        "searchstore_ms"
    } else {
        raw_name
    };
    let meta = lookup_friendly_name(lookup_key).unwrap_or(FriendlyMeta {
        display_zh: "其他应用",
        display_en: "Other App",
        category_zh: "应用",
        category_en: "App",
    });
    OpenWithEntry {
        id: id.to_string(),
        raw_name: raw_name.to_string(),
        display_zh: meta.display_zh.to_string(),
        display_en: meta.display_en.to_string(),
        registry_scope: registry_scope.to_string(),
        extension: extension.to_string(),
        source,
        visibility,
        group_id: None,
        protection,
        icon_path: None,
    }
}

/// Returns a deterministic sort key approximating Windows 11's native context-menu ordering.
///
/// Tuple layout: `(tier, rank_within_tier, lowercase_display_name)`.
#[must_use]
pub fn win_menu_sort_key(item: &MenuItem, scene: &SceneFilter) -> (u8, u16, String) {
    let key = item.raw_key.trim().to_ascii_lowercase();
    let label = item.display_zh.trim().to_ascii_lowercase();
    let (tier, rank) = if matches!(scene, SceneFilter::Desktop) {
        match key.as_str() {
            "view" => (0, 0),
            "sort_by" => (0, 1),
            "refresh" => (0, 2),
            "undo" => (1, 0),
            "new" => (1, 1),
            "display" => (2, 0),
            "personalize" => (2, 1),
            _ if key.contains("amd") || label.contains("amd") => (3, 0),
            "new_folder" | "bandizipshellmenu" | "bandizipshellextension" => (3, 1),
            "powerrenamecommand" | "powerrename" => (3, 2),
            "openwithcode" | "code" | "vscode" => (3, 3),
            "openterminalhere" => (3, 4),
            "editstickers" => (4, 90),
            _ => (3, 50),
        }
    } else if matches!(scene, SceneFilter::Dir) {
        match key.as_str() {
            "dir_open" | "open" => (0, 0),
            "open_new_tab" => (0, 1),
            "open_new_window" => (0, 2),
            "pin_to_start" => (0, 3),
            "compress_to" | "compress" => (0, 4),
            "copy_as_path" | "copyaspath" => (0, 5),
            "dir_properties" | "properties" => (0, 6),
            "bandizipshellmenu" | "bandizipshellextension" => (1, 0),
            "openprojectincodex" => (1, 1),
            "openterminalhere" => (1, 2),
            _ if item.in_more_options => (4, 50),
            _ => (1, 50),
        }
    } else if matches!(scene, SceneFilter::Image) {
        match key.as_str() {
            "file_open" | "open" => (0, 0),
            "file_open_with" | "open with" | "openwith" => (0, 1),
            "img_ai_actions" => (0, 2),
            "img_share_with" => (0, 3),
            "img_set_wallpaper" | "setdesktopwallpaper" => (0, 4),
            "img_rotate_right" | "rotate" => (0, 5),
            "img_rotate_left" | "rotate90" => (0, 6),
            "img_add_favorites" | "addtofavorites" => (0, 7),
            "file_compress_to" | "compress" => (0, 8),
            "file_copy_as_path" | "copyaspathmenu" | "copyaspath" => (0, 9),
            "file_properties" | "properties" => (0, 10),
            "bandizipshellmenu" | "aabdzctx" => (1, 0),
            "clipchamp.clipchamp" | "clipchamp" => (1, 1),
            "imageresizercommand" => (1, 2),
            "qqextension" => (1, 3),
            "ashelledit" => (1, 4),
            "editinpaint" => (1, 5),
            "openinnotepad" => (1, 6),
            "powerrenamecommand" | "powerrenameext" => (1, 7),
            "openwithcode" => (1, 8),
            _ if item.in_more_options => (2, 50),
            _ => (1, 50),
        }
    } else if matches!(scene, SceneFilter::File | SceneFilter::CustomExt(_)) {
        match key.as_str() {
            "file_open" | "open" => (0, 0),
            "file_open_with" | "open with" | "openwith" => (0, 1),
            "file_compress_to" | "compress" => (0, 2),
            "file_copy_as_path" | "copyaspathmenu" | "copyaspath" => (0, 3),
            "file_properties" | "properties" => (0, 4),
            "bandizipshellmenu" | "aabdzctx" => (1, 0),
            "openinnotepad" => (1, 1),
            "imageresizercommand" => (1, 2),
            "powerrenamecommand" | "powerrenameext" => (1, 3),
            "openwithcode" => (1, 4),
            "qqextension" => (1, 5),
            "sharing" => (2, 0),
            "lenovosafemenu" => (2, 1),
            "sendto" => (3, 0),
            _ if item.in_more_options => (2, 50),
            _ => (1, 50),
        }
    } else {
        match key.as_str() {
            "open" => (0, 0),
            "openwith" => (0, 1),
            "pintohomefile" | "addtofavorites" => (1, 0),
            "copyaspath" => (1, 1),
            "share" | "sharewith" => (1, 2),
            "setdesktopwallpaper" => (1, 3),
            "rotate" | "rotate90" => (1, 4),
            "compress" | "compressedfolder" => (1, 5),
            "view" => (2, 0),
            "sort_by" => (2, 1),
            "refresh" => (2, 2),
            "undo" => (2, 3),
            "new" => (2, 4),
            "display" => (2, 5),
            "personalize" => (2, 6),
            "new_folder" => (2, 7),
            "properties" => (9, 99),
            _ if item.in_more_options => (4, 50),
            _ => (3, 50),
        }
    };
    (tier, rank, label)
}

/// Filters primary menu items by scene, status chip, and search query.
#[must_use]
pub fn filter_main_items<'a>(
    items: &'a [MenuItem],
    scene: &SceneFilter,
    status: StatusFilter,
    query: &str,
) -> Vec<&'a MenuItem> {
    let needle = query.trim().to_ascii_lowercase();
    items
        .iter()
        .filter(|item| matches_scene(&item.scenes, scene))
        .filter(|item| {
            // Primary context menu items are all controllable via shell.nss (Show / Group / Hide).
            matches_status(item.visibility, false, status)
        })
        .filter(|item| {
            if needle.is_empty() {
                return true;
            }
            item.display_zh.to_ascii_lowercase().contains(&needle)
                || item.display_en.to_ascii_lowercase().contains(&needle)
                || item.raw_key.to_ascii_lowercase().contains(&needle)
                || item.category_zh.to_ascii_lowercase().contains(&needle)
                || item.category_en.to_ascii_lowercase().contains(&needle)
        })
        .collect()
}

/// Filters OpenWith entries by scene tab, status chip, and search query.
#[must_use]
pub fn filter_open_with_by_scene<'a>(
    items: &'a [OpenWithEntry],
    scene: &SceneFilter,
    status: StatusFilter,
    query: &str,
) -> Vec<&'a OpenWithEntry> {
    if matches!(scene, SceneFilter::Dir | SceneFilter::Desktop) {
        return Vec::new();
    }
    filter_open_with(items, status, query)
        .into_iter()
        .filter(|entry| match scene {
            SceneFilter::All => true,
            SceneFilter::File => entry.extension == "*" || !is_image_extension(&entry.extension),
            SceneFilter::Image => entry.extension == "*" || is_image_extension(&entry.extension),
            SceneFilter::CustomExt(ext) => {
                let norm = ext.trim().trim_start_matches('.').to_ascii_lowercase();
                let entry_ext = entry
                    .extension
                    .trim()
                    .trim_start_matches('.')
                    .to_ascii_lowercase();
                entry_ext == "*" || entry_ext == norm
            }
            SceneFilter::Dir | SceneFilter::Desktop => false,
        })
        .collect()
}

/// Filters OpenWith entries by status chip and search query.
#[must_use]
pub fn filter_open_with<'a>(
    items: &'a [OpenWithEntry],
    status: StatusFilter,
    query: &str,
) -> Vec<&'a OpenWithEntry> {
    let needle = query.trim().to_ascii_lowercase();
    items
        .iter()
        .filter(|entry| {
            let mut probe = (*entry).clone();
            probe.visibility = MenuVisibility::Hide;
            let truly_protected = matches!(
                crate::openwith_reg::evaluate_entry(&probe),
                crate::openwith_reg::OpenWithOutcome::Protected(_)
            );
            matches_status(entry.visibility, truly_protected, status)
        })
        .filter(|entry| {
            if needle.is_empty() {
                return true;
            }
            entry.display_zh.to_ascii_lowercase().contains(&needle)
                || entry.display_en.to_ascii_lowercase().contains(&needle)
                || entry.raw_name.to_ascii_lowercase().contains(&needle)
                || entry.registry_scope.to_ascii_lowercase().contains(&needle)
        })
        .collect()
}

fn is_image_extension(ext: &str) -> bool {
    matches!(
        ext.trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "bmp"
            | "gif"
            | "svg"
            | "ico"
            | "tif"
            | "tiff"
            | "heic"
            | "avif"
            | "psd"
    )
}

fn matches_scene(item_scenes: &[SceneFilter], active: &SceneFilter) -> bool {
    if matches!(active, SceneFilter::All) {
        return true;
    }
    match active {
        SceneFilter::CustomExt(ext) => {
            let ext_is_image = is_image_extension(ext);
            item_scenes.iter().any(|s| {
                matches!(s, SceneFilter::All | SceneFilter::File)
                    || (ext_is_image && matches!(s, SceneFilter::Image))
                    || s == active
            })
        }
        _ => item_scenes
            .iter()
            .any(|s| matches!(s, SceneFilter::All) || s == active),
    }
}

const fn matches_status(
    visibility: MenuVisibility,
    is_protected: bool,
    status: StatusFilter,
) -> bool {
    match status {
        StatusFilter::All => true,
        StatusFilter::Shown => matches!(visibility, MenuVisibility::Show),
        StatusFilter::Grouped => matches!(visibility, MenuVisibility::Group),
        StatusFilter::Hidden => matches!(visibility, MenuVisibility::Hide),
        StatusFilter::Protected => is_protected,
    }
}

/// Returns `true` if `raw` is empty, whitespace-only, or a bare COM CLSID (`{...}`).
#[must_use]
pub fn is_clsid_or_blank_noise(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        let inner = trimmed[1..trimmed.len() - 1].trim();
        return inner.is_empty() || inner.chars().all(|ch| ch.is_ascii_hexdigit() || ch == '-');
    }
    false
}

/// Cleans a raw registry label (`MUIVerb`, `(default)`, or CLSID name).
///
/// Rejects empty values and indirect resource references (`@...`, `ms-resource:...`),
/// and strips Windows mnemonic ampersands (e.g. `"Open Git &GUI here"` -> `"Open Git GUI here"`).
#[must_use]
pub fn clean_registry_label(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('@')
        || trimmed.to_ascii_lowercase().starts_with("ms-resource:")
    {
        return None;
    }
    let cleaned = trimmed.replace('&', "");
    let normalized = cleaned.trim();
    if normalized.is_empty() || is_clsid_or_blank_noise(normalized) {
        return None;
    }
    Some(normalized.to_string())
}

/// Builds a normalized [`MenuItem`] from a scanned registry subkey name, or `None` if it is noise.
#[must_use]
pub fn build_shell_menu_item(
    raw_name: &str,
    scope_prefix: &str,
    origin_path: &str,
    scene: SceneFilter,
    source: ItemSource,
    is_com_handler: bool,
) -> Option<MenuItem> {
    build_shell_menu_item_with_label(
        raw_name,
        None,
        scope_prefix,
        origin_path,
        scene,
        source,
        is_com_handler,
    )
}

/// Builds a normalized [`MenuItem`] using an optional registry-sourced friendly label fallback
/// when the built-in bilingual dictionary does not match `raw_name`.
#[must_use]
pub fn build_shell_menu_item_with_label(
    raw_name: &str,
    registry_label: Option<&str>,
    scope_prefix: &str,
    origin_path: &str,
    scene: SceneFilter,
    source: ItemSource,
    is_com_handler: bool,
) -> Option<MenuItem> {
    let trimmed = raw_name.trim();
    if is_clsid_or_blank_noise(trimmed) {
        return None;
    }

    let meta = lookup_friendly_name(trimmed);
    let cleaned_label = registry_label.and_then(clean_registry_label);
    let fallback_display = cleaned_label.as_deref().unwrap_or(trimmed);
    let (default_cat_zh, default_cat_en) = if is_com_handler {
        ("COM 扩展", "COM Extension")
    } else if source == ItemSource::Hkcu {
        ("用户注册表", "User Registry")
    } else {
        ("系统注册表", "System Registry")
    };

    let protection = if is_com_handler {
        Some(ProtectionInfo {
            origin: format!("{origin_path} (COM 只读)"),
            reason_zh: "COM 右键扩展仅只读识别；请通过 shell.nss 隐藏，绝不删改注册表".to_string(),
            reason_en: "COM handler scanned read-only; hide via shell.nss without editing registry"
                .to_string(),
        })
    } else if source == ItemSource::HklmProtected {
        Some(ProtectionInfo {
            origin: origin_path.to_string(),
            reason_zh: "来自 HKLM（只读），仅通过 shell.nss 控制显示状态".to_string(),
            reason_en: "Read-only HKLM entry; control visibility via shell.nss".to_string(),
        })
    } else {
        None
    };

    Some(MenuItem {
        id: format!("{scope_prefix}_{}", trimmed.to_ascii_lowercase()),
        raw_key: trimmed.to_string(),
        display_zh: meta.map_or_else(
            || fallback_display.to_string(),
            |m| m.display_zh.to_string(),
        ),
        display_en: meta.map_or_else(
            || fallback_display.to_string(),
            |m| m.display_en.to_string(),
        ),
        category_zh: meta.map_or_else(|| default_cat_zh.to_string(), |m| m.category_zh.to_string()),
        category_en: meta.map_or_else(|| default_cat_en.to_string(), |m| m.category_en.to_string()),
        source,
        scenes: vec![scene],
        visibility: MenuVisibility::Show,
        group_id: None,
        protection,
        in_more_options: true,
        is_dynamic: is_com_handler,
        probe_clsid: None,
        probe_kind: None,
        runtime_state: None,
        children: Vec::new(),
        icon_path: None,
        scene_states: std::collections::BTreeMap::new(),
        scene_order: std::collections::BTreeMap::new(),
    })
}

fn extract_xml_attr(tag_text: &str, attr_name: &str) -> Option<String> {
    let bytes = tag_text.as_bytes();
    let lower = tag_text.to_ascii_lowercase();
    let needle = format!("{}=", attr_name.to_ascii_lowercase());
    let mut search_from = 0usize;
    while let Some(rel) = lower[search_from..].find(&needle) {
        let pos = search_from + rel;
        let preceded_by_boundary =
            pos == 0 || matches!(bytes[pos - 1], b' ' | b'\t' | b'\r' | b'\n' | b'<');
        let after_eq = pos + needle.len();
        if preceded_by_boundary && after_eq < bytes.len() {
            let quote = bytes[after_eq];
            if quote == b'"' || quote == b'\'' {
                let start = after_eq + 1;
                if let Some(end_rel) = tag_text[start..].find(quote as char) {
                    return Some(tag_text[start..start + end_rel].trim().to_string());
                }
            }
        }
        search_from = after_eq;
    }
    None
}

fn extract_package_display_name(manifest_xml: &str) -> Option<String> {
    let lower = manifest_xml.to_ascii_lowercase();
    let props_start = lower.find("<properties>")?;
    let props_end = lower[props_start..].find("</properties>")? + props_start;
    let props = &manifest_xml[props_start..props_end];
    let props_lower = props.to_ascii_lowercase();
    let open = props_lower.find("<displayname>")?;
    let after_open = open + "<displayname>".len();
    let close = props_lower[after_open..].find("</displayname>")? + after_open;
    clean_registry_label(&props[after_open..close])
}

fn is_generic_appx_verb_id(verb_id: &str) -> bool {
    let lower = verb_id.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower.starts_with("command")
        || lower.starts_with("verb")
        || lower == "editwith"
}

/// Returns `true` when an AppX context-menu extension should be treated as dynamic before
/// `osm-probe.exe` runs. Runtime visibility on any PC is determined directly via
/// `IExplorerCommand::GetState`, so no per-vendor allowlists or blocklists are hardcoded here.
#[must_use]
pub fn is_conditional_appx_extension(_package_name: &str, _verb_id: &str) -> bool {
    false
}

/// Returns a deterministic sort key approximating Windows 11's classic "Show more options"
/// ordering for images (`SceneFilter::Image`).
#[must_use]
pub fn win_classic_image_sort_key(item: &MenuItem) -> (u8, u16, String) {
    let key = item.raw_key.trim().to_ascii_lowercase();
    let label = item.display_zh.trim().to_ascii_lowercase();
    let (tier, rank) = match key.as_str() {
        "file_open" | "open" => (0, 0),
        "ashelledit" => (0, 1),
        "editinpaint" => (0, 2),
        "clipchamp.clipchamp" | "clipchamp" => (0, 3),
        "img_set_wallpaper" | "setdesktopwallpaper" => (0, 4),
        _ if key.contains("pin_to_screen") => (0, 5),
        "imageresizercommand" => (0, 6),
        "openinnotepad" => (0, 7),
        "img_add_favorites" | "addtofavorites" => (0, 8),
        "imageresizer" => (1, 0),
        "img_rotate_right" | "rotate" => (1, 1),
        "img_rotate_left" | "rotate90" => (1, 2),
        "aabdzctx" | "bandizipshellmenu" | "bandizip" => (2, 0),
        "open with" | "file_open_with" | "openwith" => (2, 1),
        "copyaspathmenu" | "file_copy_as_path" | "copyaspath" => (2, 2),
        "modernsharing" | "sharing" => (2, 3),
        "lenovosafemenu" => (2, 4),
        "powerrenameext" | "powerrename" => (2, 5),
        "classic_previous_versions" => (2, 6),
        "sendto" => (3, 0),
        "classic_cut" => (4, 0),
        "classic_copy" => (4, 1),
        "classic_create_shortcut" => (5, 0),
        "classic_delete" => (5, 1),
        "classic_rename" => (5, 2),
        "file_properties" | "properties" => (6, 0),
        _ => (2, 50),
    };
    (tier, rank, label)
}

/// Returns a deterministic sort key approximating Windows 11's classic "Show more options"
/// ordering for files (`SceneFilter::File` / `SceneFilter::CustomExt`).
#[must_use]
pub fn win_classic_file_sort_key(item: &MenuItem) -> (u8, u16, String) {
    let key = item.raw_key.trim().to_ascii_lowercase();
    let label = item.display_zh.trim().to_ascii_lowercase();
    let (tier, rank) = match key.as_str() {
        "file_open" | "open" => (0, 0),
        "openinnotepad" => (0, 1),
        "openwithcode" | "code" | "vscode" => (0, 2),
        "powerrenamecommand" => (0, 3),
        "qqextension" => (0, 4),
        "aabdzctx" | "bandizipshellmenu" | "bandizip" => (1, 0),
        "open with" | "file_open_with" | "openwith" => (2, 0),
        "copyaspathmenu" | "file_copy_as_path" | "copyaspath" => (2, 1),
        "lenovosafemenu" => (2, 2),
        "modernsharing" | "sharing" => (2, 3),
        "powerrenameext" | "powerrename" => (2, 4),
        "classic_previous_versions" => (2, 5),
        "sendto" => (3, 0),
        "classic_cut" => (4, 0),
        "classic_copy" => (4, 1),
        "classic_create_shortcut" => (5, 0),
        "classic_delete" => (5, 1),
        "classic_rename" => (5, 2),
        "file_properties" | "properties" => (6, 0),
        _ => (2, 50),
    };
    (tier, rank, label)
}

/// Returns a deterministic sort key approximating Windows 11's classic "Show more options"
/// ordering for folders (`SceneFilter::Dir`).
#[must_use]
pub fn win_classic_dir_sort_key(item: &MenuItem) -> (u8, u16, String) {
    let key = item.raw_key.trim().to_ascii_lowercase();
    let label = item.display_zh.trim().to_ascii_lowercase();
    let (tier, rank) = match key.as_str() {
        "dir_open" | "open" => (0, 0),
        "open_new_tab" => (0, 1),
        "open_new_window" => (0, 2),
        "openprojectincodex" => (1, 0),
        "openterminalhere" => (1, 1),
        "openwithcode" | "code" | "vscode" => (1, 2),
        "powerrenamecommand" => (1, 3),
        "git_shell" => (1, 4),
        "aabdzctx" | "bandizipshellmenu" | "bandizip" => (1, 5),
        "sharing" => (2, 0),
        "classic_previous_versions" => (2, 1),
        "pintostartscreen" | "pin_to_start" => (2, 2),
        "copyaspathmenu" | "copy_as_path" | "copyaspath" => (2, 3),
        "lenovosafemenu" => (2, 4),
        "powerrenameext" | "powerrename" => (2, 5),
        "sendto" => (3, 0),
        "classic_cut" => (4, 0),
        "classic_copy" => (4, 1),
        "classic_create_shortcut" => (5, 0),
        "classic_delete" => (5, 1),
        "classic_rename" => (5, 2),
        "dir_properties" | "properties" => (6, 0),
        _ => (2, 50),
    };
    (tier, rank, label)
}

/// Sort key approximating Windows 11's classic ("Show more options") desktop context menu order.
#[must_use]
pub fn win_classic_desktop_sort_key(item: &MenuItem) -> (u8, u16, String) {
    let key = item.raw_key.trim().to_ascii_lowercase();
    let label = item.display_zh.trim().to_ascii_lowercase();
    let (tier, rank) = match key.as_str() {
        "new_folder" => (0, 0),
        "view" => (0, 1),
        "sort_by" => (0, 2),
        "refresh" => (0, 3),
        _ if key.contains("amd") || label.contains("amd") => (1, 0),
        "git_shell" => (1, 1),
        "lenovo" => (1, 2),
        "undo" => (1, 3),
        "new" => (2, 0),
        "display" => (3, 0),
        "personalize" => (3, 1),
        _ => (4, 50),
    };
    (tier, rank, label)
}

fn map_appx_item_type_scene(item_type: &str) -> Option<SceneFilter> {
    let lower = item_type.trim().to_ascii_lowercase();
    match lower.as_str() {
        "directory\\background" => Some(SceneFilter::Desktop),
        "directory" => Some(SceneFilter::Dir),
        "*" => Some(SceneFilter::File),
        ext if ext.starts_with('.') && is_image_extension(ext) => Some(SceneFilter::Image),
        _ => None,
    }
}

/// Parses read-only Windows 11 modern context-menu verbs from an `AppxManifest.xml`.
#[must_use]
pub fn parse_appx_context_menu_entries(package_name: &str, manifest_xml: &str) -> Vec<MenuItem> {
    let lower = manifest_xml.to_ascii_lowercase();
    if !lower.contains("fileexplorercontextmenus") {
        return Vec::new();
    }

    let pkg_short = package_name
        .split('_')
        .next()
        .unwrap_or(package_name)
        .trim();
    let pkg_display = extract_package_display_name(manifest_xml);
    let mut items: Vec<MenuItem> = Vec::new();

    let mut cursor = 0usize;
    while let Some(rel_start) = lower[cursor..].find("itemtype") {
        let idx = cursor + rel_start;
        // Walk back to '<' to confirm this is an opening tag (not closing or attribute text).
        let Some(tag_open) = manifest_xml[..idx].rfind('<') else {
            cursor = idx + "itemtype".len();
            continue;
        };
        let prefix = manifest_xml[tag_open + 1..idx].trim();
        let is_open_tag = prefix.is_empty() || (prefix.ends_with(':') && !prefix.starts_with('/'));
        if !is_open_tag {
            cursor = idx + "itemtype".len();
            continue;
        }
        let Some(tag_close_rel) = manifest_xml[idx..].find('>') else {
            break;
        };
        let tag_close = idx + tag_close_rel;
        let open_tag_text = &manifest_xml[tag_open..=tag_close];
        cursor = tag_close + 1;

        let Some(item_type) = extract_xml_attr(open_tag_text, "Type") else {
            continue;
        };
        let Some(scene) = map_appx_item_type_scene(&item_type) else {
            continue;
        };

        // Find matching closing ItemType tag.
        let rest_lower = &lower[cursor..];
        let Some(end_rel) = rest_lower.find("itemtype>") else {
            continue;
        };
        let body_end = cursor + end_rel;
        let body = &manifest_xml[cursor..body_end];
        let body_lower = body.to_ascii_lowercase();
        cursor = body_end + "itemtype>".len();

        let mut vcursor = 0usize;
        while let Some(vrel) = body_lower[vcursor..].find("verb") {
            let vidx = vcursor + vrel;
            let Some(vopen) = body[..vidx].rfind('<') else {
                vcursor = vidx + "verb".len();
                continue;
            };
            let vprefix = body[vopen + 1..vidx].trim();
            let valid_verb =
                vprefix.is_empty() || (vprefix.ends_with(':') && !vprefix.starts_with('/'));
            if !valid_verb {
                vcursor = vidx + "verb".len();
                continue;
            }
            let Some(vclose_rel) = body[vidx..].find('>') else {
                break;
            };
            let vclose = vidx + vclose_rel;
            let vtag = &body[vopen..=vclose];
            vcursor = vclose + 1;

            let Some(verb_id) = extract_xml_attr(vtag, "Id") else {
                continue;
            };
            let verb_id = verb_id.trim();
            if verb_id.is_empty() {
                continue;
            }
            let verb_clsid = extract_xml_attr(vtag, "Clsid").map(|c| {
                let t = c.trim().trim_start_matches('{').trim_end_matches('}');
                format!("{{{t}}}")
            });

            let generic = is_generic_appx_verb_id(verb_id);
            let display_fallback = if generic {
                pkg_display
                    .as_deref()
                    .or(Some(pkg_short))
                    .unwrap_or(verb_id)
            } else {
                pkg_display.as_deref().unwrap_or(verb_id)
            };
            let raw_key = if generic {
                display_fallback.to_string()
            } else {
                verb_id.to_string()
            };
            let dict_meta =
                lookup_friendly_name(verb_id).or_else(|| lookup_friendly_name(&raw_key));
            let item_id = format!(
                "appx_{}_{}",
                pkg_short.to_ascii_lowercase(),
                verb_id.to_ascii_lowercase()
            );

            if let Some(existing) = items.iter_mut().find(|it| it.id == item_id) {
                if !existing.scenes.contains(&scene) {
                    existing.scenes.push(scene.clone());
                }
                continue;
            }

            items.push(MenuItem {
                id: item_id,
                raw_key,
                display_zh: dict_meta.map_or_else(
                    || display_fallback.to_string(),
                    |m| m.display_zh.to_string(),
                ),
                display_en: dict_meta.map_or_else(
                    || display_fallback.to_string(),
                    |m| m.display_en.to_string(),
                ),
                category_zh: dict_meta
                    .map_or_else(|| "新版菜单".to_string(), |m| m.category_zh.to_string()),
                category_en: dict_meta
                    .map_or_else(|| "Modern Menu".to_string(), |m| m.category_en.to_string()),
                source: ItemSource::HklmProtected,
                scenes: vec![scene.clone()],
                visibility: MenuVisibility::Show,
                group_id: None,
                protection: Some(ProtectionInfo {
                    origin: format!("AppX ({pkg_short})"),
                    reason_zh: "Win11 新版 AppX 右键扩展（只读扫描）；请通过 shell.nss 控制显示"
                        .to_string(),
                    reason_en: "Win11 modern AppX extension (read-only); control via shell.nss"
                        .to_string(),
                }),
                in_more_options: false,
                is_dynamic: is_conditional_appx_extension(pkg_short, verb_id),
                probe_clsid: verb_clsid,
                probe_kind: Some("explorer".to_string()),
                runtime_state: None,
                children: Vec::new(),
                icon_path: None,
                scene_states: std::collections::BTreeMap::new(),
                scene_order: std::collections::BTreeMap::new(),
            });
        }
    }

    items
}

/// Merges freshly scanned `OpenWithEntry` items into `existing`, deduplicating by `id`
/// or `(extension, raw_name)` case-insensitively while preserving user-configured
/// `visibility` and `group_id`.
pub fn merge_open_with_entries(existing: &mut Vec<OpenWithEntry>, incoming: Vec<OpenWithEntry>) {
    for fresh in incoming {
        if let Some(cur) = existing.iter_mut().find(|cur| {
            cur.id == fresh.id
                || (cur.extension.eq_ignore_ascii_case(&fresh.extension)
                    && cur.raw_name.eq_ignore_ascii_case(&fresh.raw_name))
        }) {
            if !fresh.display_zh.trim().is_empty()
                && !fresh.display_zh.eq_ignore_ascii_case(&fresh.raw_name)
            {
                cur.display_zh = fresh.display_zh;
            }
            if !fresh.display_en.trim().is_empty()
                && !fresh.display_en.eq_ignore_ascii_case(&fresh.raw_name)
            {
                cur.display_en = fresh.display_en;
            }
            if fresh.icon_path.is_some() {
                cur.icon_path = fresh.icon_path;
            }
        } else {
            existing.push(fresh);
        }
    }
}

/// Returns `true` for internal Windows OpenWith picker host executables that never appear as
/// selectable applications in Explorer's "Open with" menu.
#[must_use]
pub fn is_internal_open_with_host(raw_name: &str) -> bool {
    let trimmed = raw_name.trim();
    trimmed.eq_ignore_ascii_case("PickerHost.exe") || trimmed.eq_ignore_ascii_case("OpenWith.exe")
}

/// Synchronizes persisted `OpenWith` entries with a fresh live scan across `scanned_exts`.
///
/// - Internal Windows picker hosts (`PickerHost.exe`, `OpenWith.exe`) are always pruned.
/// - User-hidden entries (`MenuVisibility::Hide`) are **always preserved** so they can be
///   restored later even after being removed from `HKCU\...\OpenWithList` or hidden via `NoOpenWith`.
/// - Stale `Show` entries belonging to `scanned_exts` that are no longer reported by Windows
///   (e.g. ghost residuals filtered out by `SHAssocEnumHandlers` or uninstalled apps) are pruned.
pub fn sync_open_with_entries(
    existing: &mut Vec<OpenWithEntry>,
    incoming: Vec<OpenWithEntry>,
    scanned_exts: &[String],
) {
    let scanned_set: std::collections::HashSet<String> = scanned_exts
        .iter()
        .map(|ext| {
            let clean = ext.trim().trim_start_matches('.').to_ascii_lowercase();
            format!(".{clean}")
        })
        .collect();
    existing.retain(|cur| {
        if is_internal_open_with_host(&cur.raw_name) {
            return false;
        }
        if cur.visibility == MenuVisibility::Hide {
            return true;
        }
        let norm_ext = {
            let clean = cur
                .extension
                .trim()
                .trim_start_matches('.')
                .to_ascii_lowercase();
            format!(".{clean}")
        };
        if !scanned_set.contains(&norm_ext) {
            return true;
        }
        incoming.iter().any(|fresh| {
            cur.id == fresh.id
                || (cur.extension.eq_ignore_ascii_case(&fresh.extension)
                    && cur.raw_name.eq_ignore_ascii_case(&fresh.raw_name))
        })
    });
    merge_open_with_entries(existing, incoming);
}

/// Inserts `candidate` into `items`, deduplicating case-insensitively by `raw_key`
/// and merging `scenes` when the same key appears across multiple scopes.
/// Returns `true` when `item` is a per-scene classic `shell` registry verb (no COM/AppX CLSID,
/// not a synthetic built-in) that Windows can hide/show independently per scene via
/// `HKCU\Software\Classes\<scope>\shell\<verb>\LegacyDisable`.
#[must_use]
pub fn is_per_scene_classic_verb(item: &MenuItem) -> bool {
    item.probe_clsid.is_none() && !item.id.starts_with("builtin_") && !item.id.starts_with("com_")
}

/// Inserts or merges a [`MenuItem`] into `items`.
///
/// - Shared COM / AppX CLSID items and built-ins are deduplicated across scenes by `raw_key`
///   because Windows's `HKCU\...\Shell Extensions\Blocked` list operates globally per CLSID.
/// - Classic `shell` verbs are kept **separate per scene** (e.g. `Desktop` vs `Dir`) so each
///   scene can be hidden/shown independently, while still merging `HKCU` + `HKLM` duplicates
///   within the same scene.
pub fn merge_menu_item(items: &mut Vec<MenuItem>, candidate: MenuItem) {
    let candidate_per_scene = is_per_scene_classic_verb(&candidate);
    if let Some(existing) = items.iter_mut().find(|i| {
        if !i.raw_key.eq_ignore_ascii_case(&candidate.raw_key) {
            return false;
        }
        if candidate_per_scene && is_per_scene_classic_verb(i) {
            i.scenes == candidate.scenes
        } else {
            true
        }
    }) {
        for scene in candidate.scenes {
            if !existing.scenes.contains(&scene) {
                existing.scenes.push(scene);
            }
        }
        // If present in either Win11 modern menu or classic menu, mark primary rather than
        // exclusively hidden under "Show more options".
        existing.in_more_options = existing.in_more_options && candidate.in_more_options;
        existing.is_dynamic = existing.is_dynamic || candidate.is_dynamic;
        if existing.probe_clsid.is_none() {
            existing.probe_clsid = candidate.probe_clsid;
            existing.probe_kind = candidate.probe_kind;
        }
        if existing.runtime_state.is_none() {
            existing.runtime_state = candidate.runtime_state;
        }
        if existing.icon_path.is_none() {
            existing.icon_path = candidate.icon_path;
        }
        for (k, v) in candidate.scene_states {
            existing.scene_states.entry(k).or_insert(v);
        }
        for (k, v) in candidate.scene_order {
            existing.scene_order.entry(k).or_insert(v);
        }
        for child in candidate.children {
            if !existing
                .children
                .iter()
                .any(|c| c.raw_key.eq_ignore_ascii_case(&child.raw_key))
            {
                existing.children.push(child);
            }
        }
        return;
    }
    items.push(candidate);
}

/// Infers initial visibility from standard Windows shell verb hiding flags.
#[must_use]
pub const fn infer_shell_visibility(
    has_legacy_disable: bool,
    has_programmatic_only: bool,
    has_extended: bool,
    has_hide_velocity: bool,
    has_show_velocity: bool,
) -> MenuVisibility {
    if has_legacy_disable || has_programmatic_only || has_extended {
        return MenuVisibility::Hide;
    }
    if has_hide_velocity && !has_show_velocity {
        return MenuVisibility::Hide;
    }
    MenuVisibility::Show
}

#[cfg(windows)]
fn read_shell_verb_explorer_clsid(shell_key: &winreg::RegKey, name: &str) -> Option<String> {
    let sub = shell_key.open_subkey(name).ok()?;
    let val = sub.get_value::<String, _>("ExplorerCommandHandler").ok()?;
    let trimmed = val.trim();
    (trimmed.starts_with('{') && trimmed.ends_with('}')).then(|| trimmed.to_string())
}

#[cfg(windows)]
fn read_shell_verb_is_dynamic(shell_key: &winreg::RegKey, name: &str) -> bool {
    let Ok(sub) = shell_key.open_subkey(name) else {
        return false;
    };
    sub.get_raw_value("ExplorerCommandHandler").is_ok()
        || sub.get_raw_value("CommandStateSync").is_ok()
}

#[cfg(windows)]
fn read_shell_verb_visibility(shell_key: &winreg::RegKey, name: &str) -> MenuVisibility {
    let Ok(sub) = shell_key.open_subkey(name) else {
        return MenuVisibility::Show;
    };
    let has = |val_name: &str| sub.get_raw_value(val_name).is_ok();
    infer_shell_visibility(
        has("LegacyDisable"),
        has("ProgrammaticAccessOnly"),
        has("Extended"),
        has("HideBasedOnVelocityId"),
        has("ShowBasedOnVelocityId"),
    )
}

#[cfg(windows)]
fn read_blocked_clsids(
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
) -> std::collections::HashSet<String> {
    let mut blocked = std::collections::HashSet::new();
    for (hive, path) in [
        (
            hkcu,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Shell Extensions\\Blocked",
        ),
        (
            hklm,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Shell Extensions\\Blocked",
        ),
    ] {
        if let Ok(key) = hive.open_subkey(path) {
            for (name, _) in key.enum_values().flatten() {
                let norm = name.trim().to_ascii_lowercase();
                if !norm.is_empty() {
                    blocked.insert(norm);
                }
            }
        }
    }
    blocked
}

#[cfg(windows)]
fn push_child_from_key(
    out: &mut Vec<MenuChildItem>,
    parent_id: &str,
    shell_key: &winreg::RegKey,
    child_name: &str,
) {
    let trimmed = child_name.trim();
    if trimmed.is_empty()
        || trimmed == "|"
        || out.iter().any(|c| c.raw_key.eq_ignore_ascii_case(trimmed))
    {
        return;
    }
    let meta = lookup_friendly_name(trimmed);
    let label = read_shell_verb_label(shell_key, trimmed);
    let fallback = label.as_deref().unwrap_or(trimmed);
    let vis = read_shell_verb_visibility(shell_key, trimmed);
    out.push(MenuChildItem {
        id: format!("{parent_id}_sub_{}", trimmed.to_ascii_lowercase()),
        raw_key: trimmed.to_string(),
        display_zh: meta.map_or_else(|| fallback.to_string(), |m| m.display_zh.to_string()),
        display_en: meta.map_or_else(|| fallback.to_string(), |m| m.display_en.to_string()),
        visibility: vis,
    });
}

#[cfg(windows)]
fn read_shell_subcommands(
    parent_shell_key: &winreg::RegKey,
    name: &str,
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
    parent_id: &str,
) -> Vec<MenuChildItem> {
    let mut children = Vec::new();
    let Ok(parent_key) = parent_shell_key.open_subkey(name) else {
        return children;
    };

    // 1. Nested cascading `<verb>\shell\*`.
    if let Ok(nested) = parent_key.open_subkey("shell") {
        let child_names = nested.enum_keys().flatten().take(32);
        for child_name in child_names {
            push_child_from_key(&mut children, parent_id, &nested, &child_name);
        }
    }

    // 2. `ExtendedSubCommandsKey` referencing `<key>\shell\*` under HKCU/HKLM Classes.
    if let Ok(ext_sub) = parent_key.get_value::<String, _>("ExtendedSubCommandsKey") {
        let ext_trimmed = ext_sub.trim();
        if !ext_trimmed.is_empty() {
            for (hive, base) in [(hkcu, "Software\\Classes"), (hklm, "SOFTWARE\\Classes")] {
                let path = format!("{base}\\{ext_trimmed}\\shell");
                if let Ok(nested) = hive.open_subkey(&path) {
                    let child_names = nested.enum_keys().flatten().take(32);
                    for child_name in child_names {
                        push_child_from_key(&mut children, parent_id, &nested, &child_name);
                    }
                }
            }
        }
    }

    // 3. `SubCommands` referencing Explorer `CommandStore\shell\<cmd>`.
    if let Ok(sub_cmds) = parent_key.get_value::<String, _>("SubCommands") {
        if let Ok(cmd_store) = hklm.open_subkey(
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\CommandStore\\shell",
        ) {
            let sub_tokens = sub_cmds.split(';').take(32);
            for token in sub_tokens {
                let trimmed = token.trim();
                if trimmed.is_empty() || trimmed == "|" {
                    continue;
                }
                if cmd_store.open_subkey(trimmed).is_ok() {
                    push_child_from_key(&mut children, parent_id, &cmd_store, trimmed);
                }
            }
        }
    }

    children
}

#[cfg(windows)]
fn read_shell_verb_label(shell_key: &winreg::RegKey, name: &str) -> Option<String> {
    let sub = shell_key.open_subkey(name).ok()?;
    sub.get_value::<String, _>("MUIVerb")
        .ok()
        .and_then(|v| clean_registry_label(&v))
        .or_else(|| {
            sub.get_value::<String, _>("")
                .ok()
                .and_then(|v| clean_registry_label(&v))
        })
}

#[cfg(windows)]
fn read_com_handler_clsid(handlers_key: &winreg::RegKey, name: &str) -> Option<String> {
    let clsid = handlers_key
        .open_subkey(name)
        .ok()?
        .get_value::<String, _>("")
        .ok()?;
    let trimmed = clsid.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        Some(trimmed.to_string())
    } else {
        None
    }
}

#[cfg(windows)]
fn read_com_handler_label(
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
    clsid: &str,
) -> Option<String> {
    let hkcu_path = format!("Software\\Classes\\CLSID\\{clsid}");
    let hklm_path = format!("SOFTWARE\\Classes\\CLSID\\{clsid}");
    hkcu.open_subkey(&hkcu_path)
        .ok()
        .and_then(|k| k.get_value::<String, _>("").ok())
        .and_then(|v| clean_registry_label(&v))
        .or_else(|| {
            hklm.open_subkey(&hklm_path)
                .ok()
                .and_then(|k| k.get_value::<String, _>("").ok())
                .and_then(|v| clean_registry_label(&v))
        })
}

/// Returns `true` when `raw_key` is a built-in Explorer menu item whose submenu is rendered
/// read-only inside the live preview (`查看`, `排序方式`).
#[must_use]
pub fn has_builtin_preview_submenu(raw_key: &str) -> bool {
    matches!(
        raw_key.trim().to_ascii_lowercase().as_str(),
        "view" | "sort_by"
    )
}

/// Returns read-only preview submenu labels for built-in Explorer items (`view` / `sort_by`).
#[must_use]
pub fn builtin_preview_submenu_items(
    raw_key: &str,
    lang: crate::model::Language,
) -> &'static [&'static str] {
    match (raw_key.trim().to_ascii_lowercase().as_str(), lang) {
        ("view", crate::model::Language::ZhCn) => &[
            "大图标",
            "中等图标",
            "小图标",
            "自动排列图标",
            "将图标与网格对齐",
            "显示桌面图标",
        ],
        ("view", crate::model::Language::EnUs) => &[
            "Large icons",
            "Medium icons",
            "Small icons",
            "Auto arrange icons",
            "Align icons to grid",
            "Show desktop icons",
        ],
        ("sort_by", crate::model::Language::ZhCn) => &["名称", "大小", "项目类型", "修改日期"],
        ("sort_by", crate::model::Language::EnUs) => {
            &["Name", "Size", "Item type", "Date modified"]
        }
        _ => &[],
    }
}

/// Returns `true` when a `ShellNew` registry key contains a supported creation value.
#[must_use]
pub const fn is_valid_shell_new_flags(
    has_null_file: bool,
    has_data: bool,
    has_file_name: bool,
    has_command: bool,
) -> bool {
    has_null_file || has_data || has_file_name || has_command
}

/// Bilingual friendly labels for common Windows `ShellNew` (`新建 ›`) file extensions.
#[must_use]
pub fn lookup_shell_new_label(ext: &str) -> Option<(&'static str, &'static str)> {
    let norm = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    let pair = match norm.as_str() {
        "lnk" => ("快捷方式", "Shortcut"),
        "bmp" => ("位图图像", "Bitmap image"),
        "txt" => ("文本文档", "Text Document"),
        "rtf" => ("RTF 文档", "Rich Text Format"),
        "zip" => ("ZIP 压缩文件", "ZIP Archive"),
        "rar" => ("RAR 压缩文件", "RAR Archive"),
        "7z" => ("7z 压缩文件", "7z Archive"),
        "doc" => (
            "Microsoft Word 97-2003 文档",
            "Microsoft Word 97-2003 Document",
        ),
        "docx" => ("Microsoft Word 文档", "Microsoft Word Document"),
        "xls" => (
            "Microsoft Excel 97-2003 工作表",
            "Microsoft Excel 97-2003 Worksheet",
        ),
        "xlsx" => ("Microsoft Excel 工作表", "Microsoft Excel Worksheet"),
        "ppt" => (
            "Microsoft PowerPoint 97-2003 演示文稿",
            "Microsoft PowerPoint 97-2003 Presentation",
        ),
        "pptx" => (
            "Microsoft PowerPoint 演示文稿",
            "Microsoft PowerPoint Presentation",
        ),
        "pub" => ("Microsoft Publisher 文档", "Microsoft Publisher Document"),
        "accdb" => ("Microsoft Access 数据库", "Microsoft Access Database"),
        "one" => ("OneNote 分区", "OneNote Section"),
        "md" => ("Markdown 文档", "Markdown Document"),
        "json" => ("JSON 文件", "JSON File"),
        "xml" => ("XML 文档", "XML Document"),
        "csv" => ("CSV 文件", "CSV File"),
        "py" => ("Python 文件", "Python File"),
        "psd" => ("Photoshop 文档", "Photoshop Document"),
        _ => return None,
    };
    Some(pair)
}

/// Builds a normalized [`MenuChildItem`] for a `ShellNew` extension entry.
#[must_use]
pub fn build_shell_new_child(
    parent_id: &str,
    ext: &str,
    prog_id_label: Option<&str>,
    item_name: Option<&str>,
) -> Option<MenuChildItem> {
    let norm_ext = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    if norm_ext.is_empty()
        || !norm_ext
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }

    let (display_zh, display_en) = if let Some((zh, en)) = lookup_shell_new_label(&norm_ext) {
        (zh.to_string(), en.to_string())
    } else if let Some(label) = prog_id_label
        .and_then(clean_registry_label)
        .or_else(|| item_name.and_then(clean_registry_label))
    {
        (label.clone(), label)
    } else {
        let upper = norm_ext.to_ascii_uppercase();
        (format!("{upper} 文件"), format!("{upper} File"))
    };

    Some(MenuChildItem {
        id: format!("{parent_id}_shellnew_{norm_ext}"),
        raw_key: format!("shellnew_{norm_ext}"),
        display_zh,
        display_en,
        visibility: MenuVisibility::Show,
    })
}

/// Sort key for `ShellNew` child items (Shortcut first, then alphabetical by Chinese label).
#[must_use]
pub fn shell_new_sort_key(child: &MenuChildItem) -> (u8, String) {
    let tier = if child.raw_key.eq_ignore_ascii_case("shellnew_lnk") {
        0
    } else {
        1
    };
    (tier, child.display_zh.to_ascii_lowercase())
}

#[cfg(windows)]
fn read_shell_new_items(
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
    parent_id: &str,
) -> Vec<MenuChildItem> {
    let mut children: Vec<MenuChildItem> = Vec::new();
    let mut seen_exts = std::collections::HashSet::new();

    for (hive, base) in [(hkcu, "Software\\Classes"), (hklm, "SOFTWARE\\Classes")] {
        let Ok(classes) = hive.open_subkey(base) else {
            continue;
        };
        for ext in classes.enum_keys().flatten() {
            if !ext.starts_with('.') || ext.len() <= 1 {
                continue;
            }
            let norm_ext = ext.to_ascii_lowercase();
            if seen_exts.contains(&norm_ext) {
                continue;
            }
            let Ok(ext_key) = classes.open_subkey(&ext) else {
                continue;
            };
            let prog_id = ext_key
                .get_value::<String, _>("")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            // Check both `.<ext>\{ShellNew,ShellNew.osm_disabled}` and `.<ext>\<ProgId>\{ShellNew,ShellNew.osm_disabled}`.
            let disabled_name = crate::shell_new_reg::DISABLED_SHELL_NEW_NAME;
            let found_sn = ext_key
                .open_subkey("ShellNew")
                .ok()
                .map(|k| (k, false))
                .or_else(|| ext_key.open_subkey(disabled_name).ok().map(|k| (k, true)))
                .or_else(|| {
                    prog_id.as_deref().and_then(|pid| {
                        ext_key
                            .open_subkey(format!("{pid}\\ShellNew"))
                            .ok()
                            .map(|k| (k, false))
                            .or_else(|| {
                                ext_key
                                    .open_subkey(format!("{pid}\\{disabled_name}"))
                                    .ok()
                                    .map(|k| (k, true))
                            })
                    })
                });
            let Some((sn, is_disabled)) = found_sn else {
                continue;
            };

            let has = |val_name: &str| sn.get_raw_value(val_name).is_ok();
            if !is_valid_shell_new_flags(
                has("NullFile"),
                has("Data"),
                has("FileName"),
                has("Command"),
            ) {
                continue;
            }

            let prog_id_label = prog_id.as_deref().and_then(|pid| {
                hkcu.open_subkey(format!("Software\\Classes\\{pid}"))
                    .ok()
                    .and_then(|k| k.get_value::<String, _>("").ok())
                    .or_else(|| {
                        hklm.open_subkey(format!("SOFTWARE\\Classes\\{pid}"))
                            .ok()
                            .and_then(|k| k.get_value::<String, _>("").ok())
                    })
            });
            let item_name = sn.get_value::<String, _>("ItemName").ok();

            if let Some(mut child) = build_shell_new_child(
                parent_id,
                &norm_ext,
                prog_id_label.as_deref(),
                item_name.as_deref(),
            ) {
                if is_disabled {
                    child.visibility = MenuVisibility::Hide;
                }
                seen_exts.insert(norm_ext);
                children.push(child);
            }
        }
    }

    children.sort_by_key(shell_new_sort_key);
    children
}

/// Extracts the relative logo path (`Square44x44Logo` preferred, then `<Logo>`) from `AppxManifest.xml`.
#[must_use]
pub fn extract_appx_logo_rel(manifest_xml: &str) -> Option<String> {
    let lower = manifest_xml.to_ascii_lowercase();
    if let Some(pos) = lower.find("square44x44logo") {
        let open = manifest_xml[..pos].rfind('<')?;
        let close = manifest_xml[pos..].find('>')? + pos;
        let tag = &manifest_xml[open..=close];
        if let Some(val) = extract_xml_attr(tag, "Square44x44Logo") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    let open = lower.find("<logo>")?;
    let after = open + "<logo>".len();
    let close = lower[after..].find("</logo>")? + after;
    let val = manifest_xml[after..close].trim();
    (!val.is_empty()).then(|| val.to_string())
}

/// Sanitizes an item key into a safe lowercase PNG filename stem.
#[must_use]
pub fn sanitize_icon_filename(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for ch in key.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "icon".to_string()
    } else {
        out
    }
}

/// Extracts an executable path from a Windows shell `command` string (stripping quotes and args).
///
/// Handles both quoted paths (`"C:\Program Files\App\app.exe" %1`) and unquoted paths
/// containing spaces (`C:\Program Files\App\app.exe -arg "%1"`).
#[must_use]
pub fn extract_exe_from_command(raw_cmd: &str) -> Option<String> {
    let trimmed = raw_cmd.trim();
    if trimmed.is_empty() {
        return None;
    }
    let first = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        let lower = trimmed.to_ascii_lowercase();
        if let Some(pos) = lower.find(".exe") {
            let end = pos + ".exe".len();
            let after_ok = end == trimmed.len()
                || trimmed[end..].starts_with(char::is_whitespace)
                || trimmed[end..].starts_with(',')
                || trimmed[end..].starts_with('"');
            if after_ok {
                &trimmed[..end]
            } else {
                trimmed.split_whitespace().next()?
            }
        } else {
            trimmed.split_whitespace().next()?
        }
    };
    let clean = first.trim();
    (!clean.is_empty()).then(|| clean.to_string())
}

/// Extracts the lowercase package short name from an AppX `PackageFamilyName!AppId` string.
#[must_use]
pub fn appx_family_short_key(raw_name: &str) -> Option<String> {
    let (pkg_family, _) = raw_name.trim().split_once('!')?;
    let short = pkg_family.split('_').next()?.trim();
    (!short.is_empty()).then(|| short.to_ascii_lowercase())
}

#[cfg(windows)]
fn resolve_open_with_icon_spec(
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
    raw_name: &str,
) -> Option<String> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() || trimmed.contains('!') {
        return None;
    }
    let clean_path = trimmed.trim_matches('"');
    if clean_path.contains('\\') && std::path::Path::new(clean_path).is_file() {
        return Some(clean_path.to_string());
    }
    let app_key_candidates = [
        (hkcu, format!("Software\\Classes\\Applications\\{trimmed}")),
        (hklm, format!("SOFTWARE\\Classes\\Applications\\{trimmed}")),
    ];
    for (hive, base) in app_key_candidates {
        if let Ok(key) = hive.open_subkey(&base) {
            if let Ok(icon_key) = key.open_subkey("DefaultIcon") {
                if let Ok(val) = icon_key.get_value::<String, _>("") {
                    let expanded = expand_env_vars_simple(val.trim());
                    if !expanded.is_empty() {
                        return Some(expanded);
                    }
                }
            }
            if let Ok(cmd_key) = key.open_subkey("shell\\open\\command") {
                if let Ok(cmd) = cmd_key.get_value::<String, _>("") {
                    if let Some(exe) = extract_exe_from_command(&expand_env_vars_simple(&cmd)) {
                        return Some(exe);
                    }
                }
            }
        }
    }
    let app_paths = [
        (
            hkcu,
            format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{trimmed}"),
        ),
        (
            hklm,
            format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{trimmed}"),
        ),
    ];
    for (hive, path) in app_paths {
        if let Ok(key) = hive.open_subkey(&path) {
            if let Ok(val) = key.get_value::<String, _>("") {
                if let Some(exe) = extract_exe_from_command(&expand_env_vars_simple(&val)) {
                    return Some(exe);
                }
            }
        }
    }
    let win_dir = std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("windir"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("C:\\Windows"));
    for candidate in [
        win_dir.join("System32").join(trimmed),
        win_dir.join(trimmed),
    ] {
        if candidate.is_file() {
            return Some(candidate.display().to_string());
        }
    }
    None
}

#[cfg(windows)]
fn resolve_appx_logo_png(
    roots: &[std::path::PathBuf],
    rel_logo: &str,
) -> Option<std::path::PathBuf> {
    let rel_clean = rel_logo.replace('/', "\\");
    for root in roots {
        let exact = root.join(&rel_clean);
        if exact.is_file() {
            return Some(exact);
        }
        if let (Some(parent), Some(stem), Some(ext)) = (
            exact.parent(),
            exact.file_stem().and_then(|s| s.to_str()),
            exact.extension().and_then(|s| s.to_str()),
        ) {
            let Ok(entries) = std::fs::read_dir(parent) else {
                continue;
            };
            let prefix = format!("{}.", stem.to_ascii_lowercase());
            let ext_low = ext.to_ascii_lowercase();
            let mut candidates: Vec<(u8, std::path::PathBuf)> = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let flow = fname.to_ascii_lowercase();
                if !flow.starts_with(&prefix) || !flow.ends_with(&format!(".{ext_low}")) {
                    continue;
                }
                let rank = if flow.contains("targetsize-48") && flow.contains("unplated") {
                    0
                } else if flow.contains("targetsize-32") && flow.contains("unplated") {
                    1
                } else if flow.contains("targetsize-48") || flow.contains("targetsize-32") {
                    2
                } else if flow.contains("scale-200") {
                    3
                } else if flow.contains("scale-125") || flow.contains("scale-150") {
                    4
                } else if flow.contains("scale-100") {
                    5
                } else if flow.contains("targetsize-24") || flow.contains("targetsize-16") {
                    6
                } else {
                    7
                };
                candidates.push((rank, path));
            }
            candidates.sort_by_key(|(r, _)| *r);
            if let Some((_, best)) = candidates.into_iter().next() {
                return Some(best);
            }
        }
    }
    None
}

#[cfg(windows)]
fn expand_env_vars_simple(raw: &str) -> String {
    let mut out = raw.to_string();
    for var in [
        "SystemRoot",
        "windir",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "LOCALAPPDATA",
        "ProgramData",
        "USERPROFILE",
    ] {
        let token = format!("%{var}%");
        if out
            .to_ascii_lowercase()
            .contains(&token.to_ascii_lowercase())
        {
            if let Ok(val) = std::env::var(var) {
                let lower_out = out.to_ascii_lowercase();
                let lower_tok = token.to_ascii_lowercase();
                if let Some(pos) = lower_out.find(&lower_tok) {
                    out.replace_range(pos..pos + token.len(), &val);
                }
            }
        }
    }
    out
}

#[cfg(windows)]
fn read_shell_verb_icon_spec(shell_key: &winreg::RegKey, name: &str) -> Option<String> {
    let sub = shell_key.open_subkey(name).ok()?;
    if let Ok(icon_val) = sub.get_value::<String, _>("Icon") {
        let trimmed = expand_env_vars_simple(icon_val.trim());
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    if let Ok(cmd_key) = sub.open_subkey("command") {
        if let Ok(cmd_val) = cmd_key.get_value::<String, _>("") {
            if let Some(exe) = extract_exe_from_command(&expand_env_vars_simple(&cmd_val)) {
                if !exe.contains('\\') {
                    let sys =
                        std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
                    let cand = format!("{sys}\\System32\\{exe}");
                    if std::path::Path::new(&cand).is_file() {
                        return Some(cand);
                    }
                    let ps_cand = format!("{sys}\\System32\\WindowsPowerShell\\v1.0\\{exe}");
                    if std::path::Path::new(&ps_cand).is_file() {
                        return Some(ps_cand);
                    }
                }
                return Some(exe);
            }
        }
    }
    None
}

#[cfg(windows)]
fn icon_cache_dir() -> std::path::PathBuf {
    let dir = crate::backup::default_app_data_dir().join("icons");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(windows)]
fn extract_exe_dll_icons_batch(jobs: &[(String, std::path::PathBuf)]) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    if jobs.is_empty() {
        return;
    }
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut entries = String::new();
    for (spec, out_path) in jobs {
        let s = spec.replace('\'', "''");
        let o = out_path.display().to_string().replace('\'', "''");
        entries.push_str(&format!("@('{s}','{o}'),"));
    }
    let entries = entries.trim_end_matches(',');

    let script = format!(
        r#"
Add-Type -AssemblyName System.Drawing
$sig = @'
using System;
using System.Runtime.InteropServices;
public static class OsmIcon {{
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    public static extern int ExtractIconEx(string lpszFile, int nIconIndex, IntPtr[] phiconLarge, IntPtr[] phiconSmall, int nIcons);
    [DllImport("user32.dll")]
    public static extern bool DestroyIcon(IntPtr hIcon);
}}
'@
Add-Type -TypeDefinition $sig -ErrorAction Stop
$jobs = @({entries})
foreach ($j in $jobs) {{
    $spec = $j[0]; $out = $j[1]
    try {{
        $path = $spec; $idx = 0
        if ($spec -match '^(.*),\s*(-?\d+)$') {{
            $path = $Matches[1].Trim().Trim('"')
            $idx = [int]$Matches[2]
        }} else {{
            $path = $spec.Trim().Trim('"')
        }}
        if (-not (Test-Path -LiteralPath $path)) {{ continue }}
        if ($path.ToLower().EndsWith('.ico')) {{
            $ico = New-Object System.Drawing.Icon($path, 32, 32)
            $bmp = $ico.ToBitmap()
            $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
            $bmp.Dispose(); $ico.Dispose()
            continue
        }}
        $large = New-Object IntPtr[] 1
        $small = New-Object IntPtr[] 1
        $n = [OsmIcon]::ExtractIconEx($path, $idx, $large, $small, 1)
        if ($large[0] -eq [IntPtr]::Zero -and $small[0] -eq [IntPtr]::Zero -and $idx -lt 0) {{
            $null = [OsmIcon]::ExtractIconEx($path, 0, $large, $small, 1)
        }}
        $h = if ($large[0] -ne [IntPtr]::Zero) {{ $large[0] }} else {{ $small[0] }}
        if ($h -ne [IntPtr]::Zero) {{
            $ico = [System.Drawing.Icon]::FromHandle($h)
            $bmp = $ico.ToBitmap()
            $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
            $bmp.Dispose(); $ico.Dispose()
        }}
        if ($large[0] -ne [IntPtr]::Zero) {{ [OsmIcon]::DestroyIcon($large[0]) | Out-Null }}
        if ($small[0] -ne [IntPtr]::Zero) {{ [OsmIcon]::DestroyIcon($small[0]) | Out-Null }}
    }} catch {{}}
}}
"#
    );

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ])
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .creation_flags(CREATE_NO_WINDOW);
    let _ = run_command_with_timeout(cmd, std::time::Duration::from_secs(15));
}

#[cfg(windows)]
fn scan_windows() -> ScanResult {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let mut result = ScanResult {
        main_items: Vec::new(),
        open_with_items: Vec::new(),
        is_demo_data: false,
    };
    let icons_dir = icon_cache_dir();
    let mut icon_jobs: Vec<(String, std::path::PathBuf)> = Vec::new();
    let mut queued_icon_paths: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let default_ext_vec: Vec<String> = DEFAULT_OPENWITH_EXTS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let live_ow_map = query_live_open_with_handlers(&default_ext_vec);
    let mut ow_icon_fallback_by_raw: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for &ext in DEFAULT_OPENWITH_EXTS {
        let live_handlers = live_ow_map
            .get(&ext.to_ascii_lowercase())
            .map(Vec::as_slice);
        for (entry, exe_fallback) in
            collect_open_with_entries_for_ext(ext, live_handlers, &hkcu, &hklm)
        {
            if let Some(path) = exe_fallback {
                ow_icon_fallback_by_raw
                    .entry(entry.raw_name.to_ascii_lowercase())
                    .or_insert(path);
            }
            let exists = result.open_with_items.iter().any(|e| {
                e.extension == entry.extension && e.raw_name.eq_ignore_ascii_case(&entry.raw_name)
            });
            if !exists {
                result.open_with_items.push(entry);
            }
        }
    }

    // Scan user-writable HKCU Classes first so they are not misclassified as HklmProtected.
    let hkcu_shell_scopes = [
        (
            "Software\\Classes\\*\\shell",
            "hkcu_file",
            "HKCU\\Software\\Classes\\*\\shell",
            SceneFilter::File,
        ),
        (
            "Software\\Classes\\Directory\\shell",
            "hkcu_dir",
            "HKCU\\Software\\Classes\\Directory\\shell",
            SceneFilter::Dir,
        ),
        (
            "Software\\Classes\\Directory\\Background\\shell",
            "hkcu_desktop",
            "HKCU\\Software\\Classes\\Directory\\Background\\shell",
            SceneFilter::Desktop,
        ),
        (
            "Software\\Classes\\DesktopBackground\\Shell",
            "hkcu_deskbg",
            "HKCU\\Software\\Classes\\DesktopBackground\\Shell",
            SceneFilter::Desktop,
        ),
        (
            "Software\\Classes\\SystemFileAssociations\\image\\shell",
            "hkcu_img_generic",
            "HKCU\\Software\\Classes\\SystemFileAssociations\\image\\shell",
            SceneFilter::Image,
        ),
        (
            "Software\\Classes\\SystemFileAssociations\\.jpg\\shell",
            "hkcu_img_jpg",
            "HKCU\\Software\\Classes\\SystemFileAssociations\\.jpg\\shell",
            SceneFilter::Image,
        ),
        (
            "Software\\Classes\\SystemFileAssociations\\.png\\shell",
            "hkcu_img_png",
            "HKCU\\Software\\Classes\\SystemFileAssociations\\.png\\shell",
            SceneFilter::Image,
        ),
    ];
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for (subkey, prefix, origin, scene) in hkcu_shell_scopes {
        if let Ok(shell) = hkcu.open_subkey(subkey) {
            let is_more_options = !subkey.to_ascii_lowercase().contains("desktopbackground");
            let verb_names = shell.enum_keys().flatten().take(64);
            for name in verb_names {
                if name.starts_with('.') {
                    continue;
                }
                let label = read_shell_verb_label(&shell, &name);
                let visibility = read_shell_verb_visibility(&shell, &name);
                let is_dynamic = read_shell_verb_is_dynamic(&shell, &name);
                if let Some(mut item) = build_shell_menu_item_with_label(
                    &name,
                    label.as_deref(),
                    prefix,
                    origin,
                    scene.clone(),
                    ItemSource::Hkcu,
                    false,
                ) {
                    item.visibility = visibility;
                    item.in_more_options = is_more_options;
                    item.is_dynamic = is_dynamic;
                    if let Some(clsid) = read_shell_verb_explorer_clsid(&shell, &name) {
                        item.probe_clsid = Some(clsid);
                        item.probe_kind = Some("explorer".to_string());
                    }
                    item.children = read_shell_subcommands(&shell, &name, &hkcu, &hklm, &item.id);
                    let out_png =
                        icons_dir.join(format!("{}.png", sanitize_icon_filename(&item.raw_key)));
                    if out_png.is_file() {
                        item.icon_path = Some(out_png.display().to_string());
                    } else if let Some(spec) = read_shell_verb_icon_spec(&shell, &name) {
                        if queued_icon_paths.insert(out_png.clone()) {
                            icon_jobs.push((spec, out_png.clone()));
                        }
                        item.icon_path = Some(out_png.display().to_string());
                    }
                    merge_menu_item(&mut result.main_items, item);
                }
            }
        }
    }

    // Scan machine-scoped HKLM Classes strictly read-only.
    let hklm_shell_scopes = [
        (
            "SOFTWARE\\Classes\\*\\shell",
            "hklm_file",
            "HKLM\\SOFTWARE\\Classes\\*\\shell",
            SceneFilter::File,
        ),
        (
            "SOFTWARE\\Classes\\Directory\\shell",
            "hklm_dir",
            "HKLM\\SOFTWARE\\Classes\\Directory\\shell",
            SceneFilter::Dir,
        ),
        (
            "SOFTWARE\\Classes\\Directory\\Background\\shell",
            "hklm_desktop",
            "HKLM\\SOFTWARE\\Classes\\Directory\\Background\\shell",
            SceneFilter::Desktop,
        ),
        (
            "SOFTWARE\\Classes\\DesktopBackground\\Shell",
            "hklm_deskbg",
            "HKLM\\SOFTWARE\\Classes\\DesktopBackground\\Shell",
            SceneFilter::Desktop,
        ),
    ];
    for (subkey, prefix, origin, scene) in hklm_shell_scopes {
        if let Ok(shell) = hklm.open_subkey(subkey) {
            let is_more_options = !subkey.to_ascii_lowercase().contains("desktopbackground");
            let verb_names = shell.enum_keys().flatten().take(64);
            for name in verb_names {
                if name.starts_with('.') {
                    continue;
                }
                let label = read_shell_verb_label(&shell, &name);
                let visibility = read_shell_verb_visibility(&shell, &name);
                let is_dynamic = read_shell_verb_is_dynamic(&shell, &name);
                if let Some(mut item) = build_shell_menu_item_with_label(
                    &name,
                    label.as_deref(),
                    prefix,
                    origin,
                    scene.clone(),
                    ItemSource::HklmProtected,
                    false,
                ) {
                    item.visibility = visibility;
                    item.in_more_options = is_more_options;
                    item.is_dynamic = is_dynamic;
                    if let Some(clsid) = read_shell_verb_explorer_clsid(&shell, &name) {
                        item.probe_clsid = Some(clsid);
                        item.probe_kind = Some("explorer".to_string());
                    }
                    item.children = read_shell_subcommands(&shell, &name, &hkcu, &hklm, &item.id);
                    let out_png =
                        icons_dir.join(format!("{}.png", sanitize_icon_filename(&item.raw_key)));
                    if out_png.is_file() {
                        item.icon_path = Some(out_png.display().to_string());
                    } else if let Some(spec) = read_shell_verb_icon_spec(&shell, &name) {
                        if queued_icon_paths.insert(out_png.clone()) {
                            icon_jobs.push((spec, out_png.clone()));
                        }
                        item.icon_path = Some(out_png.display().to_string());
                    }
                    merge_menu_item(&mut result.main_items, item);
                }
            }
        }
    }

    // Scan COM ContextMenuHandlers strictly read-only across HKCU and HKLM (never modify or delete COM keys).
    let com_scopes = [
        (
            &hkcu,
            "Software\\Classes\\*\\shellex\\ContextMenuHandlers",
            "com_hkcu_file",
            "HKCU\\Software\\Classes\\*\\shellex\\ContextMenuHandlers",
            SceneFilter::File,
        ),
        (
            &hkcu,
            "Software\\Classes\\Directory\\shellex\\ContextMenuHandlers",
            "com_hkcu_dir",
            "HKCU\\Software\\Classes\\Directory\\shellex\\ContextMenuHandlers",
            SceneFilter::Dir,
        ),
        (
            &hkcu,
            "Software\\Classes\\Directory\\Background\\shellex\\ContextMenuHandlers",
            "com_hkcu_desktop",
            "HKCU\\Software\\Classes\\Directory\\Background\\shellex\\ContextMenuHandlers",
            SceneFilter::Desktop,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\*\\shellex\\ContextMenuHandlers",
            "com_hklm_file",
            "HKLM\\SOFTWARE\\Classes\\*\\shellex\\ContextMenuHandlers",
            SceneFilter::File,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\Directory\\shellex\\ContextMenuHandlers",
            "com_hklm_dir",
            "HKLM\\SOFTWARE\\Classes\\Directory\\shellex\\ContextMenuHandlers",
            SceneFilter::Dir,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\Directory\\Background\\shellex\\ContextMenuHandlers",
            "com_hklm_desktop",
            "HKLM\\SOFTWARE\\Classes\\Directory\\Background\\shellex\\ContextMenuHandlers",
            SceneFilter::Desktop,
        ),
        (
            &hkcu,
            "Software\\Classes\\Folder\\shellex\\ContextMenuHandlers",
            "com_hkcu_folder",
            "HKCU\\Software\\Classes\\Folder\\shellex\\ContextMenuHandlers",
            SceneFilter::Dir,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\Folder\\shellex\\ContextMenuHandlers",
            "com_hklm_folder",
            "HKLM\\SOFTWARE\\Classes\\Folder\\shellex\\ContextMenuHandlers",
            SceneFilter::Dir,
        ),
        (
            &hkcu,
            "Software\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
            "com_hkcu_allfs",
            "HKCU\\Software\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
            SceneFilter::Dir,
        ),
        (
            &hkcu,
            "Software\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
            "com_hkcu_allfs_file",
            "HKCU\\Software\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
            SceneFilter::File,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
            "com_hklm_allfs",
            "HKLM\\SOFTWARE\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
            SceneFilter::Dir,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
            "com_hklm_allfs_file",
            "HKLM\\SOFTWARE\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
            SceneFilter::File,
        ),
        (
            &hkcu,
            "Software\\Classes\\SystemFileAssociations\\image\\shellex\\ContextMenuHandlers",
            "com_hkcu_img_generic",
            "HKCU\\Software\\Classes\\SystemFileAssociations\\image\\shellex\\ContextMenuHandlers",
            SceneFilter::Image,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\SystemFileAssociations\\image\\shellex\\ContextMenuHandlers",
            "com_hklm_img_generic",
            "HKLM\\SOFTWARE\\Classes\\SystemFileAssociations\\image\\shellex\\ContextMenuHandlers",
            SceneFilter::Image,
        ),
        (
            &hkcu,
            "Software\\Classes\\SystemFileAssociations\\.jpg\\shellex\\ContextMenuHandlers",
            "com_hkcu_img_jpg",
            "HKCU\\Software\\Classes\\SystemFileAssociations\\.jpg\\shellex\\ContextMenuHandlers",
            SceneFilter::Image,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\SystemFileAssociations\\.jpg\\shellex\\ContextMenuHandlers",
            "com_hklm_img_jpg",
            "HKLM\\SOFTWARE\\Classes\\SystemFileAssociations\\.jpg\\shellex\\ContextMenuHandlers",
            SceneFilter::Image,
        ),
        (
            &hkcu,
            "Software\\Classes\\SystemFileAssociations\\.png\\shellex\\ContextMenuHandlers",
            "com_hkcu_img_png",
            "HKCU\\Software\\Classes\\SystemFileAssociations\\.png\\shellex\\ContextMenuHandlers",
            SceneFilter::Image,
        ),
        (
            &hklm,
            "SOFTWARE\\Classes\\SystemFileAssociations\\.png\\shellex\\ContextMenuHandlers",
            "com_hklm_img_png",
            "HKLM\\SOFTWARE\\Classes\\SystemFileAssociations\\.png\\shellex\\ContextMenuHandlers",
            SceneFilter::Image,
        ),
    ];
    let blocked_clsids = read_blocked_clsids(&hkcu, &hklm);
    for (hive, subkey, prefix, origin, scene) in com_scopes {
        if let Ok(handlers) = hive.open_subkey(subkey) {
            let handler_names = handlers.enum_keys().flatten().take(64);
            for name in handler_names {
                // Built-in Windows image rotate handler (`rotate90`/`rotate270`) is already
                // represented explicitly as `向右旋转` / `向左旋转`.
                if name.eq_ignore_ascii_case("ShellImagePreview") {
                    continue;
                }
                // Skip our own per-user HKCU disable overlay (`-{CLSID}`) so the matching HKLM
                // entry provides the canonical CLSID and label while `Blocked` tracks hide state.
                if prefix.starts_with("com_hkcu_")
                    && handlers
                        .open_subkey(&name)
                        .ok()
                        .and_then(|k| k.get_value::<String, _>("").ok())
                        .and_then(|v| crate::blocked_reg::parse_disabled_com_overlay(&v))
                        .is_some()
                {
                    continue;
                }
                let clsid = read_com_handler_clsid(&handlers, &name);
                let label = clsid
                    .as_deref()
                    .and_then(|c| read_com_handler_label(&hkcu, &hklm, c));
                let is_blocked = clsid
                    .as_deref()
                    .is_some_and(|c| blocked_clsids.contains(&c.to_ascii_lowercase()));
                if let Some(mut item) = build_shell_menu_item_with_label(
                    &name,
                    label.as_deref(),
                    prefix,
                    origin,
                    scene.clone(),
                    ItemSource::HklmProtected,
                    true,
                ) {
                    if name.eq_ignore_ascii_case("new") {
                        item.in_more_options = false;
                        if scene == SceneFilter::Desktop {
                            item.children = read_shell_new_items(&hkcu, &hklm, &item.id);
                        }
                    }
                    if let Some(c) = clsid {
                        item.probe_clsid = Some(c);
                        item.probe_kind = Some("context".to_string());
                    }
                    if is_blocked {
                        item.visibility = MenuVisibility::Hide;
                    }
                    merge_menu_item(&mut result.main_items, item);
                }
            }
        }
    }

    // Scan Windows 11 modern AppX fileExplorerContextMenus read-only directly from AppModel registry.
    // For sparse MSIX packages (AMD, PowerToys, VS Code, Bandizip), `PackageRootFolder` points to
    // the external app directory without `AppxManifest.xml`, so fall back to `WindowsApps\<pkg_name>`.
    let windows_apps_dir = std::env::var_os("ProgramW6432")
        .or_else(|| std::env::var_os("ProgramFiles"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("C:\\Program Files"))
        .join("WindowsApps");
    let appx_repo_key =
        "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages";
    let ow_appx_keys: std::collections::HashSet<String> = result
        .open_with_items
        .iter()
        .filter_map(|ow| appx_family_short_key(&ow.raw_name))
        .collect();
    let mut appx_logo_by_short: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    if let Ok(repo) = hkcu.open_subkey(appx_repo_key) {
        for pkg_name in repo.enum_keys().flatten() {
            let Ok(pkg_key) = repo.open_subkey(&pkg_name) else {
                continue;
            };
            let root_dir_opt = pkg_key
                .get_value::<String, _>("PackageRootFolder")
                .ok()
                .map(std::path::PathBuf::from);
            let win_apps_pkg_dir = windows_apps_dir.join(&pkg_name);
            let xml = root_dir_opt
                .as_ref()
                .and_then(|r| std::fs::read_to_string(r.join("AppxManifest.xml")).ok())
                .or_else(|| {
                    std::fs::read_to_string(win_apps_pkg_dir.join("AppxManifest.xml")).ok()
                });
            let Some(xml) = xml else {
                continue;
            };
            let parsed_items = parse_appx_context_menu_entries(&pkg_name, &xml);
            let pkg_short = pkg_name.split('_').next().unwrap_or(&pkg_name);
            let pkg_short_low = pkg_short.to_ascii_lowercase();
            // Skip copying logos for runtimes/codecs that have neither context menus nor OpenWith entries.
            if parsed_items.is_empty() && !ow_appx_keys.contains(&pkg_short_low) {
                continue;
            }
            let mut search_roots = Vec::new();
            if let Some(r) = root_dir_opt {
                if let Some(parent) = r.parent() {
                    search_roots.push(parent.to_path_buf());
                }
                search_roots.push(r);
            }
            search_roots.push(win_apps_pkg_dir);
            let cached_logo = extract_appx_logo_rel(&xml).and_then(|rel_logo| {
                let src = resolve_appx_logo_png(&search_roots, &rel_logo)?;
                let out_png =
                    icons_dir.join(format!("appx_{}.png", sanitize_icon_filename(pkg_short)));
                if out_png.is_file() {
                    return Some(out_png.display().to_string());
                }
                if std::fs::copy(&src, &out_png).is_ok() {
                    Some(out_png.display().to_string())
                } else {
                    // Fallback: readable in-place PNG path (for WindowsApps images).
                    Some(src.display().to_string())
                }
            });
            if let Some(ref logo) = cached_logo {
                appx_logo_by_short
                    .entry(pkg_short_low)
                    .or_insert_with(|| logo.clone());
            }
            for mut item in parsed_items {
                if item.icon_path.is_none() {
                    item.icon_path = cached_logo.clone();
                }
                merge_menu_item(&mut result.main_items, item);
            }
        }
    }

    // Resolve real icons for OpenWith entries (AppX PackageFamilyName!AppId via cached logos,
    // classic executables via registry `Applications` / `App Paths` / `System32` / live handler path).
    for ow in &mut result.open_with_items {
        if let Some(short_key) = appx_family_short_key(&ow.raw_name) {
            if let Some(logo) = appx_logo_by_short.get(&short_key) {
                ow.icon_path = Some(logo.clone());
            }
            continue;
        }
        let icon_spec = resolve_open_with_icon_spec(&hkcu, &hklm, &ow.raw_name).or_else(|| {
            ow_icon_fallback_by_raw
                .get(&ow.raw_name.to_ascii_lowercase())
                .cloned()
        });
        if let Some(spec) = icon_spec {
            let out_png =
                icons_dir.join(format!("ow_{}.png", sanitize_icon_filename(&ow.raw_name)));
            if out_png.is_file() {
                ow.icon_path = Some(out_png.display().to_string());
            } else {
                if queued_icon_paths.insert(out_png.clone()) {
                    icon_jobs.push((spec, out_png.clone()));
                }
                ow.icon_path = Some(out_png.display().to_string());
            }
        }
    }

    // Add built-in Windows Explorer desktop & folder commands (implemented in shell32.dll).
    // Note: "New folder" on the Win11 desktop right-click menu is often provided by a third-party
    // modern AppX handler (e.g. Bandizip), so it must not be fabricated as an un-hideable built-in.
    let explorer_builtins: &[(&str, &str, &str, &str, SceneFilter, &str, &str)] = &[
        (
            "builtin_desktop_view",
            "view",
            "查看",
            "View",
            SceneFilter::Desktop,
            "系统桌面",
            "System Desktop",
        ),
        (
            "builtin_desktop_sort_by",
            "sort_by",
            "排序方式",
            "Sort by",
            SceneFilter::Desktop,
            "系统桌面",
            "System Desktop",
        ),
        (
            "builtin_desktop_refresh",
            "refresh",
            "刷新",
            "Refresh",
            SceneFilter::Desktop,
            "系统桌面",
            "System Desktop",
        ),
        (
            "builtin_desktop_undo",
            "undo",
            "撤销",
            "Undo",
            SceneFilter::Desktop,
            "系统桌面",
            "System Desktop",
        ),
        (
            "builtin_dir_open",
            "dir_open",
            "打开",
            "Open",
            SceneFilter::Dir,
            "系统文件夹",
            "System Folder",
        ),
        (
            "builtin_dir_open_new_tab",
            "open_new_tab",
            "在新标签页中打开",
            "Open in new tab",
            SceneFilter::Dir,
            "系统文件夹",
            "System Folder",
        ),
        (
            "builtin_dir_open_new_window",
            "open_new_window",
            "在新窗口中打开",
            "Open in new window",
            SceneFilter::Dir,
            "系统文件夹",
            "System Folder",
        ),
        (
            "builtin_dir_pin_to_start",
            "pin_to_start",
            "固定到“开始”",
            "Pin to Start",
            SceneFilter::Dir,
            "系统文件夹",
            "System Folder",
        ),
        (
            "builtin_dir_compress_to",
            "compress_to",
            "压缩到...",
            "Compress to...",
            SceneFilter::Dir,
            "系统文件夹",
            "System Folder",
        ),
        (
            "builtin_dir_copy_as_path",
            "copy_as_path",
            "复制文件地址",
            "Copy as path",
            SceneFilter::Dir,
            "系统文件夹",
            "System Folder",
        ),
        (
            "builtin_dir_properties",
            "dir_properties",
            "属性",
            "Properties",
            SceneFilter::Dir,
            "系统文件夹",
            "System Folder",
        ),
        (
            "builtin_file_open",
            "file_open",
            "打开",
            "Open",
            SceneFilter::File,
            "系统文件",
            "System File",
        ),
        (
            "builtin_file_open_with",
            "file_open_with",
            "打开方式",
            "Open with",
            SceneFilter::File,
            "系统文件",
            "System File",
        ),
        (
            "builtin_file_compress_to",
            "file_compress_to",
            "压缩到...",
            "Compress to...",
            SceneFilter::File,
            "系统文件",
            "System File",
        ),
        (
            "builtin_file_copy_as_path",
            "file_copy_as_path",
            "复制文件地址",
            "Copy as path",
            SceneFilter::File,
            "系统文件",
            "System File",
        ),
        (
            "builtin_file_properties",
            "file_properties",
            "属性",
            "Properties",
            SceneFilter::File,
            "系统文件",
            "System File",
        ),
        (
            "builtin_img_ai_actions",
            "img_ai_actions",
            "AI 操作",
            "AI actions",
            SceneFilter::Image,
            "系统图片",
            "System Image",
        ),
        (
            "builtin_img_share_with",
            "img_share_with",
            "共享对象",
            "Share with",
            SceneFilter::Image,
            "系统图片",
            "System Image",
        ),
        (
            "builtin_img_set_wallpaper",
            "img_set_wallpaper",
            "设置为桌面背景",
            "Set as desktop background",
            SceneFilter::Image,
            "系统图片",
            "System Image",
        ),
        (
            "builtin_img_rotate_right",
            "img_rotate_right",
            "向右旋转",
            "Rotate right",
            SceneFilter::Image,
            "系统图片",
            "System Image",
        ),
        (
            "builtin_img_rotate_left",
            "img_rotate_left",
            "向左旋转",
            "Rotate left",
            SceneFilter::Image,
            "系统图片",
            "System Image",
        ),
        (
            "builtin_img_add_favorites",
            "img_add_favorites",
            "添加到收藏夹",
            "Add to Favorites",
            SceneFilter::Image,
            "系统图片",
            "System Image",
        ),
    ];
    for (id, key, zh, en, scene, cat_zh, cat_en) in explorer_builtins {
        merge_menu_item(
            &mut result.main_items,
            MenuItem {
                id: (*id).to_string(),
                raw_key: (*key).to_string(),
                display_zh: (*zh).to_string(),
                display_en: (*en).to_string(),
                category_zh: (*cat_zh).to_string(),
                category_en: (*cat_en).to_string(),
                source: ItemSource::ShellNss,
                scenes: vec![scene.clone()],
                visibility: MenuVisibility::Show,
                group_id: None,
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
            },
        );
    }

    // Classic "Show more options" built-in shell32 commands shared by Folder & File scenes
    // (hidden from primary menu where Cut/Copy/Rename/Delete already sit on the top toolbar).
    let classic_more_builtins: &[(&str, &str, &str, &str)] = &[
        (
            "builtin_classic_previous_versions",
            "classic_previous_versions",
            "还原以前的版本",
            "Restore previous versions",
        ),
        ("builtin_classic_cut", "classic_cut", "剪切", "Cut"),
        ("builtin_classic_copy", "classic_copy", "复制", "Copy"),
        (
            "builtin_classic_create_shortcut",
            "classic_create_shortcut",
            "创建快捷方式",
            "Create shortcut",
        ),
        ("builtin_classic_delete", "classic_delete", "删除", "Delete"),
        (
            "builtin_classic_rename",
            "classic_rename",
            "重命名",
            "Rename",
        ),
    ];
    for (id, key, zh, en) in classic_more_builtins {
        merge_menu_item(
            &mut result.main_items,
            MenuItem {
                id: (*id).to_string(),
                raw_key: (*key).to_string(),
                display_zh: (*zh).to_string(),
                display_en: (*en).to_string(),
                category_zh: "系统经典菜单".to_string(),
                category_en: "Classic System".to_string(),
                source: ItemSource::ShellNss,
                scenes: vec![SceneFilter::Dir, SceneFilter::File],
                visibility: MenuVisibility::Show,
                group_id: None,
                protection: None,
                in_more_options: true,
                is_dynamic: false,
                probe_clsid: None,
                probe_kind: None,
                runtime_state: None,
                children: Vec::new(),
                icon_path: None,
                scene_states: std::collections::BTreeMap::new(),
                scene_order: std::collections::BTreeMap::new(),
            },
        );
    }

    // Reuse sibling AppX icons for classic COM handlers belonging to the same app
    // (e.g. Bandizip, ImageResizer, PowerRename) when the COM key itself has no icon spec.
    let sibling_icon_pairs: &[(&str, &[&str])] = &[
        ("aabdzctx", &["bandizipshellmenu", "bandizipshellextension"]),
        ("imageresizer", &["imageresizercommand"]),
        ("powerrenameext", &["powerrenamecommand"]),
    ];
    for (target_key, source_keys) in sibling_icon_pairs {
        let borrowed_icon = result.main_items.iter().find_map(|it| {
            let k = it.raw_key.trim().to_ascii_lowercase();
            if source_keys.contains(&k.as_str()) {
                it.icon_path.clone()
            } else {
                None
            }
        });
        if let Some(icon) = borrowed_icon {
            for item in &mut result.main_items {
                if item.icon_path.is_none() && item.raw_key.eq_ignore_ascii_case(target_key) {
                    item.icon_path = Some(icon.clone());
                }
            }
        }
    }

    // Batch-extract all uncached classic `.exe` / `.dll` icons in one hidden PowerShell call.
    if !icon_jobs.is_empty() {
        extract_exe_dll_icons_batch(&icon_jobs);
        for item in &mut result.main_items {
            if let Some(p) = item.icon_path.as_deref() {
                if !std::path::Path::new(p).is_file() {
                    item.icon_path = None;
                }
            }
        }
        for ow in &mut result.open_with_items {
            if let Some(p) = ow.icon_path.as_deref() {
                if !std::path::Path::new(p).is_file() {
                    ow.icon_path = None;
                }
            }
        }
    }

    result
}

/// Scans `HKCU` and `HKLM` classic `shell` verbs and `shellex\ContextMenuHandlers` for user-added
/// custom extensions (`.psd`, `.docx`, `.mp4`, etc.), resolving each extension's ProgID dynamically
/// so arbitrary file-type menus work on any Windows PC without hardcoded extension rules.
#[must_use]
pub fn scan_custom_ext_shell_items(exts: &[String]) -> Vec<MenuItem> {
    let mut out: Vec<MenuItem> = Vec::new();
    #[cfg(windows)]
    {
        use std::collections::HashSet;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let blocked_clsids = read_blocked_clsids(&hkcu, &hklm);
        let icons_dir = icon_cache_dir();
        let mut icon_jobs: Vec<(String, std::path::PathBuf)> = Vec::new();
        let mut queued: HashSet<std::path::PathBuf> = HashSet::new();

        for raw_ext in exts {
            let clean = raw_ext.trim().trim_start_matches('.').to_ascii_lowercase();
            if clean.is_empty() {
                continue;
            }
            let dotted = format!(".{clean}");
            let scene = SceneFilter::CustomExt(clean.clone());

            let mut class_roots: Vec<String> = vec![format!("SystemFileAssociations\\{dotted}")];
            for hive in [&hkcu, &hklm] {
                if let Ok(ext_key) = hive.open_subkey(format!("Software\\Classes\\{dotted}")) {
                    if let Ok(prog_id) = ext_key.get_value::<String, _>("") {
                        let trimmed = prog_id.trim();
                        if !trimmed.is_empty()
                            && !class_roots.iter().any(|r| r.eq_ignore_ascii_case(trimmed))
                        {
                            class_roots.push(trimmed.to_string());
                        }
                    }
                }
            }

            for root in &class_roots {
                for (hive, hive_name, source) in [
                    (&hkcu, "HKCU", ItemSource::Hkcu),
                    (&hklm, "HKLM", ItemSource::HklmProtected),
                ] {
                    let shell_path = format!("Software\\Classes\\{root}\\shell");
                    if let Ok(shell) = hive.open_subkey(&shell_path) {
                        let origin = format!("{hive_name}\\{shell_path}");
                        let verb_names = shell.enum_keys().flatten().take(48);
                        for name in verb_names {
                            if name.starts_with('.')
                                || matches!(
                                    name.to_ascii_lowercase().as_str(),
                                    "open" | "print" | "printto" | "edit" | "new"
                                )
                            {
                                continue;
                            }
                            let label = read_shell_verb_label(&shell, &name);
                            let visibility = read_shell_verb_visibility(&shell, &name);
                            let is_dynamic = read_shell_verb_is_dynamic(&shell, &name);
                            if let Some(mut item) = build_shell_menu_item_with_label(
                                &name,
                                label.as_deref(),
                                &format!("ext_{clean}"),
                                &origin,
                                scene.clone(),
                                source,
                                false,
                            ) {
                                item.visibility = visibility;
                                item.in_more_options = true;
                                item.is_dynamic = is_dynamic;
                                if let Some(clsid) = read_shell_verb_explorer_clsid(&shell, &name) {
                                    item.probe_clsid = Some(clsid);
                                    item.probe_kind = Some("explorer".to_string());
                                }
                                item.children =
                                    read_shell_subcommands(&shell, &name, &hkcu, &hklm, &item.id);
                                let out_png = icons_dir
                                    .join(format!("{}.png", sanitize_icon_filename(&item.raw_key)));
                                if out_png.is_file() {
                                    item.icon_path = Some(out_png.display().to_string());
                                } else if let Some(spec) = read_shell_verb_icon_spec(&shell, &name)
                                {
                                    if queued.insert(out_png.clone()) {
                                        icon_jobs.push((spec, out_png.clone()));
                                    }
                                    item.icon_path = Some(out_png.display().to_string());
                                }
                                merge_menu_item(&mut out, item);
                            }
                        }
                    }

                    let com_path =
                        format!("Software\\Classes\\{root}\\shellex\\ContextMenuHandlers");
                    if let Ok(handlers) = hive.open_subkey(&com_path) {
                        let origin = format!("{hive_name}\\{com_path}");
                        let handler_names = handlers.enum_keys().flatten().take(48);
                        for name in handler_names {
                            if name.eq_ignore_ascii_case("ShellImagePreview") {
                                continue;
                            }
                            let clsid = read_com_handler_clsid(&handlers, &name);
                            let label = clsid
                                .as_deref()
                                .and_then(|c| read_com_handler_label(&hkcu, &hklm, c));
                            let is_blocked = clsid
                                .as_deref()
                                .is_some_and(|c| blocked_clsids.contains(&c.to_ascii_lowercase()));
                            if let Some(mut item) = build_shell_menu_item_with_label(
                                &name,
                                label.as_deref(),
                                &format!("com_ext_{clean}"),
                                &origin,
                                scene.clone(),
                                ItemSource::HklmProtected,
                                true,
                            ) {
                                if let Some(c) = clsid {
                                    item.probe_clsid = Some(c);
                                    item.probe_kind = Some("context".to_string());
                                }
                                if is_blocked {
                                    item.visibility = MenuVisibility::Hide;
                                }
                                merge_menu_item(&mut out, item);
                            }
                        }
                    }
                }
            }
        }

        if !icon_jobs.is_empty() {
            extract_exe_dll_icons_batch(&icon_jobs);
            for item in &mut out {
                if let Some(p) = item.icon_path.as_deref() {
                    if !std::path::Path::new(p).is_file() {
                        item.icon_path = None;
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = exts;
    }
    out
}

#[cfg(windows)]
#[derive(Debug, Clone, serde::Deserialize)]
struct LiveOpenWithHandler {
    name: String,
    exe: String,
    ui_name: String,
}

#[cfg(windows)]
#[derive(Debug, Clone, serde::Deserialize)]
struct LiveOpenWithExtLine {
    ext: String,
    handlers: Vec<LiveOpenWithHandler>,
}

#[cfg(windows)]
fn find_probe_exe() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("osm-probe.exe")))
        .filter(|p| p.is_file())
    {
        return Some(p);
    }
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    [
        manifest_dir.join("target\\release\\osm-probe.exe"),
        manifest_dir.join("probe-helper\\target\\release\\osm-probe.exe"),
        manifest_dir.join("target\\debug\\osm-probe.exe"),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
}

/// Runs `cmd` with a hard wall-clock `timeout`, draining piped `stdout` on a helper thread so
/// large responses never deadlock the pipe buffer and stalled child processes are terminated.
#[cfg(windows)]
fn run_command_with_timeout(
    mut cmd: std::process::Command,
    timeout: std::time::Duration,
) -> Option<(std::process::ExitStatus, Vec<u8>)> {
    use std::io::Read;
    use std::time::Instant;

    let mut child = cmd.spawn().ok()?;
    let reader_handle = child.stdout.take().map(|mut stdout| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.read_to_end(&mut buf);
            buf
        })
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(25)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let out_bytes = reader_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    status.map(|st| (st, out_bytes))
}

/// Queries Windows's real recommended OpenWith handlers for `exts` via `osm-probe.exe --open-with`.
/// Returns an empty map if the probe helper is unavailable or times out.
#[cfg(windows)]
fn query_live_open_with_handlers(
    exts: &[String],
) -> std::collections::BTreeMap<String, Vec<LiveOpenWithHandler>> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut map = std::collections::BTreeMap::new();
    let Some(probe_exe) = find_probe_exe() else {
        return map;
    };
    let csv: String = exts
        .iter()
        .filter_map(|raw| {
            let clean = raw.trim().trim_start_matches('.').to_ascii_lowercase();
            (!clean.is_empty()).then(|| format!(".{clean}"))
        })
        .collect::<Vec<_>>()
        .join(",");
    if csv.is_empty() {
        return map;
    }

    let mut cmd = Command::new(&probe_exe);
    cmd.args(["--open-with", &csv])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);

    let Some((status, stdout_bytes)) =
        run_command_with_timeout(cmd, std::time::Duration::from_secs(6))
    else {
        return map;
    };
    if !status.success() {
        return map;
    }
    let stdout = String::from_utf8_lossy(&stdout_bytes);
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(parsed) = serde_json::from_str::<LiveOpenWithExtLine>(trimmed) {
            map.insert(parsed.ext.to_ascii_lowercase(), parsed.handlers);
        }
    }
    map
}

/// Broadcasts `SHChangeNotify(SHCNE_ASSOCCHANGED)` via `osm-probe.exe --notify-assoc` so
/// Windows Explorer flushes its cached "Open with" / file-association menus immediately.
pub fn notify_shell_assoc_changed() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let Some(probe_exe) = find_probe_exe() else {
            return;
        };
        let mut cmd = Command::new(probe_exe);
        cmd.arg("--notify-assoc")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        let _ = run_command_with_timeout(cmd, std::time::Duration::from_secs(3));
    }
}

#[cfg(windows)]
fn extract_exe_basename_from_command(cmd: &str) -> Option<String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        let lower = trimmed.to_ascii_lowercase();
        if let Some(pos) = lower.find(".exe") {
            &trimmed[..pos + 4]
        } else {
            trimmed.split_whitespace().next().unwrap_or("")
        }
    };
    let file_name = std::path::Path::new(candidate.trim())
        .file_name()
        .and_then(|n| n.to_str())?
        .trim();
    (!file_name.is_empty()).then(|| file_name.to_string())
}

#[cfg(windows)]
fn resolve_application_command_exe(
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
    raw_name: &str,
) -> Option<String> {
    let hkcu_path = format!("Software\\Classes\\Applications\\{raw_name}\\shell\\open\\command");
    let hklm_path = format!("SOFTWARE\\Classes\\Applications\\{raw_name}\\shell\\open\\command");
    for (hive, path) in [(hkcu, &hkcu_path), (hklm, &hklm_path)] {
        if let Ok(key) = hive.open_subkey(path) {
            if let Ok(cmd) = key.get_value::<String, _>("") {
                if let Some(exe) = extract_exe_basename_from_command(&cmd) {
                    return Some(exe);
                }
            }
        }
    }
    None
}

/// Checks whether a `HKCU\...\OpenWithList` entry (`raw_name`) corresponds to one of Windows's
/// live recommended handlers from `SHAssocEnumHandlers`, returning its index in `handlers`.
#[cfg(windows)]
fn match_live_open_with_handler_index(
    raw_name: &str,
    handlers: &[LiveOpenWithHandler],
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
) -> Option<usize> {
    let raw_trimmed = raw_name.trim();
    if raw_trimmed.is_empty() {
        return None;
    }
    let raw_low = raw_trimmed.to_ascii_lowercase();

    if raw_low.contains('!') {
        let family = raw_low.split('!').next().unwrap_or("");
        let (stem, pub_id) = match family.rfind('_') {
            Some(pos) if pos > 0 && family.len() - pos >= 8 => (&family[..pos], &family[pos + 1..]),
            _ => (family, ""),
        };
        let zh =
            friendly_open_with_name(raw_trimmed, crate::model::Language::ZhCn).to_ascii_lowercase();
        let en =
            friendly_open_with_name(raw_trimmed, crate::model::Language::EnUs).to_ascii_lowercase();
        let stem_token = stem.rsplit('.').next().unwrap_or(stem);

        for (idx, h) in handlers.iter().enumerate() {
            let name_low = h.name.to_ascii_lowercase();
            let ui_low = h.ui_name.to_ascii_lowercase();
            let matches_path = !stem.is_empty()
                && name_low.contains(stem)
                && (pub_id.is_empty() || name_low.contains(pub_id));
            let matches_exact = name_low == raw_low;
            let matches_label = (!zh.is_empty() && zh != raw_low && ui_low == zh)
                || (!en.is_empty() && en != raw_low && ui_low == en);
            let is_non_path_uwp = !h.name.contains('\\') && !h.name.contains('/');
            let matches_token =
                is_non_path_uwp && stem_token.len() >= 4 && ui_low.contains(stem_token);
            if matches_path || matches_exact || matches_label || matches_token {
                return Some(idx);
            }
        }
        return None;
    }

    // Classic `.exe` entry: check direct exe name match first.
    for (idx, h) in handlers.iter().enumerate() {
        if h.exe.eq_ignore_ascii_case(raw_trimmed) || h.name.eq_ignore_ascii_case(raw_trimmed) {
            return Some(idx);
        }
    }

    // Check alias executable target from `Applications\<raw_name>\shell\open\command`
    // (e.g. `LenovoAppStore.exe` -> `LenovoAppStoreNotify.exe`).
    if let Some(cmd_exe) = resolve_application_command_exe(hkcu, hklm, raw_trimmed) {
        for (idx, h) in handlers.iter().enumerate() {
            if h.exe.eq_ignore_ascii_case(&cmd_exe) {
                return Some(idx);
            }
        }
    }

    None
}

/// Extracts the package short prefix (before `_`) from a `WindowsApps\<pkg_dir>\...` path.
fn extract_windowsapps_pkg_short(path: &str) -> Option<String> {
    let lower = path.to_ascii_lowercase();
    let marker = "\\windowsapps\\";
    let start = lower.find(marker)? + marker.len();
    let rest = &path[start..];
    let pkg_dir = rest.split(['\\', '/']).next()?.trim();
    let short = pkg_dir.split('_').next()?.trim();
    (!short.is_empty()).then(|| short.to_string())
}

#[cfg(windows)]
fn collect_ext_open_with_appx_aumids(
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
    ext: &str,
) -> Vec<String> {
    use std::collections::HashSet;

    let mut progids: HashSet<String> = HashSet::new();
    let mut scopes = vec![
        (
            hkcu,
            format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}\\OpenWithProgids"),
        ),
        (hkcu, format!("Software\\Classes\\{ext}\\OpenWithProgids")),
        (hklm, format!("SOFTWARE\\Classes\\{ext}\\OpenWithProgids")),
        (hkcu, "Software\\Classes\\*\\OpenWithProgids".to_string()),
        (hklm, "SOFTWARE\\Classes\\*\\OpenWithProgids".to_string()),
        (
            hkcu,
            format!("Software\\Classes\\SystemFileAssociations\\{ext}\\OpenWithProgids"),
        ),
        (
            hklm,
            format!("SOFTWARE\\Classes\\SystemFileAssociations\\{ext}\\OpenWithProgids"),
        ),
    ];
    let perceived = hkcu
        .open_subkey(format!("Software\\Classes\\{ext}"))
        .ok()
        .and_then(|k| k.get_value::<String, _>("PerceivedType").ok())
        .or_else(|| {
            hklm.open_subkey(format!("SOFTWARE\\Classes\\{ext}"))
                .ok()
                .and_then(|k| k.get_value::<String, _>("PerceivedType").ok())
        });
    if let Some(p) = perceived
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        scopes.push((
            hkcu,
            format!("Software\\Classes\\SystemFileAssociations\\{p}\\OpenWithProgids"),
        ));
        scopes.push((
            hklm,
            format!("SOFTWARE\\Classes\\SystemFileAssociations\\{p}\\OpenWithProgids"),
        ));
    }

    for (hive, path) in scopes {
        if let Ok(key) = hive.open_subkey(&path) {
            let values = key.enum_values().flatten().take(64);
            for (name, _) in values {
                if !name.trim().is_empty() {
                    progids.insert(name);
                }
            }
        }
    }

    let mut aumids = Vec::new();
    for progid in progids {
        let aumid = hkcu
            .open_subkey(format!("Software\\Classes\\{progid}\\Application"))
            .ok()
            .and_then(|k| k.get_value::<String, _>("AppUserModelID").ok())
            .or_else(|| {
                hklm.open_subkey(format!("SOFTWARE\\Classes\\{progid}\\Application"))
                    .ok()
                    .and_then(|k| k.get_value::<String, _>("AppUserModelID").ok())
            });
        if let Some(id) = aumid
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            if !aumids.iter().any(|x: &String| x.eq_ignore_ascii_case(&id)) {
                aumids.push(id);
            }
        }
    }
    aumids
}

#[cfg(windows)]
fn resolve_live_handler_raw_name(
    ext: &str,
    handler: &LiveOpenWithHandler,
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
) -> String {
    let name_trimmed = handler.name.trim();
    let ui_trimmed = handler.ui_name.trim();

    if let Some(pkg_short) = extract_windowsapps_pkg_short(name_trimmed) {
        let prefix = format!("{}_", pkg_short.to_ascii_lowercase());
        for aumid in collect_ext_open_with_appx_aumids(hkcu, hklm, ext) {
            if aumid.to_ascii_lowercase().starts_with(&prefix) {
                return aumid;
            }
        }
    }

    let is_non_path_uwp = !name_trimmed.contains('\\') && !name_trimmed.contains('/');
    if is_non_path_uwp {
        let ui_low = ui_trimmed.to_ascii_lowercase();
        let aumids = collect_ext_open_with_appx_aumids(hkcu, hklm, ext);
        for aumid in &aumids {
            let zh =
                friendly_open_with_name(aumid, crate::model::Language::ZhCn).to_ascii_lowercase();
            let en =
                friendly_open_with_name(aumid, crate::model::Language::EnUs).to_ascii_lowercase();
            if (!ui_low.is_empty() && (zh == ui_low || en == ui_low))
                || (aumid.to_ascii_lowercase().contains("zunemusic")
                    && (ui_low.contains("媒体播放器") || ui_low.contains("media player")))
                || (aumid.to_ascii_lowercase().contains("zunevideo")
                    && (ui_low.contains("电影和电视") || ui_low.contains("movies")))
            {
                return aumid.clone();
            }
        }
        for aumid in &aumids {
            if let Some(short) = appx_family_short_key(aumid) {
                let token = short.rsplit('.').next().unwrap_or(&short);
                if token.len() >= 4 && ui_low.contains(token) {
                    return aumid.clone();
                }
            }
        }
    }

    let exe_trimmed = handler.exe.trim();
    if !exe_trimmed.is_empty() {
        exe_trimmed.to_string()
    } else if !ui_trimmed.is_empty() {
        ui_trimmed.to_string()
    } else {
        name_trimmed.to_string()
    }
}

/// Collects real `OpenWith` entries for a single dotted extension by merging `HKCU\...\OpenWithList`
/// with Windows Shell's authoritative `SHAssocEnumHandlers` list so apps registered via
/// `OpenWithProgids` / AppX (such as Paint, Snipping Tool, WorkBuddy) are always represented 1:1.
#[cfg(windows)]
fn collect_open_with_entries_for_ext(
    ext: &str,
    live_handlers: Option<&[LiveOpenWithHandler]>,
    hkcu: &winreg::RegKey,
    hklm: &winreg::RegKey,
) -> Vec<(OpenWithEntry, Option<String>)> {
    let clean = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    let dotted = format!(".{clean}");
    let mut entries: Vec<(OpenWithEntry, Option<String>)> = Vec::new();
    let handlers_slice = live_handlers.unwrap_or(&[]);
    let mut covered_live = vec![false; handlers_slice.len()];

    let subkey = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{dotted}\\OpenWithList"
    );
    if let Ok(key) = hkcu.open_subkey(&subkey) {
        let values = key.enum_values().flatten();
        for (name, _val) in values {
            if name.eq_ignore_ascii_case("MRUList") {
                continue;
            }
            let Ok(raw) = key.get_value::<String, _>(&name) else {
                continue;
            };
            let raw_trimmed = raw.trim();
            if raw_trimmed.is_empty() || is_internal_open_with_host(raw_trimmed) {
                continue;
            }
            let mut live_ui_name: Option<String> = None;
            let mut exe_fallback: Option<String> = None;
            if !handlers_slice.is_empty() {
                let Some(idx) =
                    match_live_open_with_handler_index(raw_trimmed, handlers_slice, hkcu, hklm)
                else {
                    continue;
                };
                covered_live[idx] = true;
                let h = &handlers_slice[idx];
                if !h.ui_name.trim().is_empty() {
                    live_ui_name = Some(h.ui_name.trim().to_string());
                }
                let path = h.name.trim();
                if std::path::Path::new(path).is_file() {
                    exe_fallback = Some(path.to_string());
                }
            }
            let exists = entries
                .iter()
                .any(|(e, _)| e.raw_name.eq_ignore_ascii_case(raw_trimmed));
            if exists {
                continue;
            }
            let meta = lookup_friendly_name(raw_trimmed);
            let fallback_label = live_ui_name.as_deref().unwrap_or(raw_trimmed);
            entries.push((
                OpenWithEntry {
                    id: format!("ow_hkcu_{clean}_{}", name.to_ascii_lowercase()),
                    raw_name: raw_trimmed.to_string(),
                    display_zh: live_ui_name.clone().unwrap_or_else(|| {
                        meta.map_or_else(
                            || fallback_label.to_string(),
                            |m| m.display_zh.to_string(),
                        )
                    }),
                    display_en: meta
                        .map_or_else(|| fallback_label.to_string(), |m| m.display_en.to_string()),
                    registry_scope: format!("HKCU\\...\\FileExts\\{dotted}\\OpenWithList"),
                    extension: dotted.clone(),
                    source: ItemSource::Hkcu,
                    visibility: MenuVisibility::Show,
                    group_id: None,
                    protection: None,
                    icon_path: None,
                },
                exe_fallback,
            ));
        }
    }

    // Add remaining real handlers returned by `SHAssocEnumHandlers` (e.g. `OpenWithProgids`
    // and AppX handlers like Paint, Snipping Tool, WorkBuddy, Edge, VS Code).
    for (idx, h) in handlers_slice.iter().enumerate() {
        if covered_live[idx] {
            continue;
        }
        let raw_name = resolve_live_handler_raw_name(&dotted, h, hkcu, hklm);
        if raw_name.trim().is_empty() || is_internal_open_with_host(&raw_name) {
            continue;
        }
        let exists = entries
            .iter()
            .any(|(e, _)| e.raw_name.eq_ignore_ascii_case(&raw_name));
        if exists {
            continue;
        }
        let meta = lookup_friendly_name(&raw_name);
        let ui_label = h.ui_name.trim();
        let fallback_label = if ui_label.is_empty() {
            raw_name.as_str()
        } else {
            ui_label
        };
        let display_zh = if !ui_label.is_empty() {
            ui_label.to_string()
        } else {
            meta.map_or_else(|| fallback_label.to_string(), |m| m.display_zh.to_string())
        };
        let display_en =
            meta.map_or_else(|| fallback_label.to_string(), |m| m.display_en.to_string());
        let id = format!("ow_live_{clean}_{}", sanitize_icon_filename(&raw_name));
        let exe_fallback = {
            let p = h.name.trim();
            std::path::Path::new(p).is_file().then(|| p.to_string())
        };
        entries.push((
            OpenWithEntry {
                id,
                raw_name,
                display_zh,
                display_en,
                registry_scope: format!("HKCU\\...\\FileExts\\{dotted}\\OpenWithAssoc"),
                extension: dotted.clone(),
                source: ItemSource::Hkcu,
                visibility: MenuVisibility::Show,
                group_id: None,
                protection: None,
                icon_path: None,
            },
            exe_fallback,
        ));
    }

    entries
}

/// Scans `OpenWith` handlers for an explicit list of dotted extensions (e.g. custom extensions
/// added by the user via `+`), matching Windows Shell's live `SHAssocEnumHandlers` list, and
/// extracts icons.
#[must_use]
pub fn scan_open_with_for_exts(exts: &[String]) -> Vec<OpenWithEntry> {
    let mut out: Vec<OpenWithEntry> = Vec::new();
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let icons_dir = icon_cache_dir();
        let mut icon_jobs: Vec<(String, std::path::PathBuf)> = Vec::new();
        let mut queued: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        let live_ow_map = query_live_open_with_handlers(exts);

        for raw_ext in exts {
            let clean = raw_ext.trim().trim_start_matches('.').to_ascii_lowercase();
            if clean.is_empty() {
                continue;
            }
            let ext = format!(".{clean}");
            let live_handlers = live_ow_map.get(&ext).map(Vec::as_slice);
            for (mut entry, exe_fallback) in
                collect_open_with_entries_for_ext(&ext, live_handlers, &hkcu, &hklm)
            {
                let exists = out.iter().any(|e| {
                    e.extension == entry.extension
                        && e.raw_name.eq_ignore_ascii_case(&entry.raw_name)
                });
                if exists {
                    continue;
                }
                if let Some(short_key) = appx_family_short_key(&entry.raw_name) {
                    let appx_png =
                        icons_dir.join(format!("appx_{}.png", sanitize_icon_filename(&short_key)));
                    if appx_png.is_file() {
                        entry.icon_path = Some(appx_png.display().to_string());
                    }
                } else if let Some(spec) =
                    resolve_open_with_icon_spec(&hkcu, &hklm, &entry.raw_name).or(exe_fallback)
                {
                    let png = icons_dir.join(format!(
                        "ow_{}.png",
                        sanitize_icon_filename(&entry.raw_name)
                    ));
                    if !png.is_file() && queued.insert(png.clone()) {
                        icon_jobs.push((spec, png.clone()));
                    }
                    entry.icon_path = Some(png.display().to_string());
                }
                out.push(entry);
            }
        }

        if !icon_jobs.is_empty() {
            extract_exe_dll_icons_batch(&icon_jobs);
            for ow in &mut out {
                if let Some(p) = ow.icon_path.as_deref() {
                    if !std::path::Path::new(p).is_file() {
                        ow.icon_path = None;
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = exts;
    }
    out
}

/// Parses a single JSON line printed by the isolated `osm-probe.exe` helper.
#[must_use]
pub fn parse_probe_json(stdout: &str) -> Option<RuntimeState> {
    let line = stdout.lines().find(|l| l.trim_start().starts_with('{'))?;
    let val: serde_json::Value = serde_json::from_str(line).ok()?;
    match val.get("state")?.as_str()? {
        "visible" => Some(RuntimeState::Visible),
        "hidden" => Some(RuntimeState::Hidden),
        "disabled" => Some(RuntimeState::Disabled),
        _ => Some(RuntimeState::Unknown),
    }
}

/// Probes runtime visibility and live Windows `IContextMenu::QueryContextMenu` ordering across
/// Desktop, Folder, File, and Image scenes using the isolated `osm-probe.exe` helper process.
pub fn probe_dynamic_items(items: &mut Vec<MenuItem>) {
    probe_dynamic_items_for_scenes(items, &[]);
}

/// Probes runtime visibility and live Windows `IContextMenu::QueryContextMenu` ordering across
/// the 4 core scenes plus any user-added custom file extensions (`extra_exts`, e.g. `[".psd"]`).
///
/// Strictly read-only, isolated out-of-process with per-scene timeouts, and zero `unsafe` in the
/// main crate. Works generically on any Windows PC without hardcoded software allowlists.
pub fn probe_dynamic_items_for_scenes(items: &mut Vec<MenuItem>, extra_exts: &[String]) {
    #[cfg(windows)]
    {
        use std::collections::{BTreeMap, HashMap, HashSet};
        use std::io::{Read, Write};
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const SCENE_TIMEOUT: Duration = Duration::from_millis(4500);

        #[derive(Debug, Clone)]
        struct LiveMenuRow {
            tier: u8,
            rank: u16,
            title: String,
            verb: Option<String>,
        }

        #[derive(Debug, Clone)]
        struct LiveClsidOutcome {
            state: RuntimeState,
            title: Option<String>,
            titles: Vec<String>,
            verbs: Vec<String>,
        }

        struct SceneProbeDump {
            scene_key: String,
            scene_filter: SceneFilter,
            menu_rows: Vec<LiveMenuRow>,
            clsid_outcomes: HashMap<(String, String), LiveClsidOutcome>,
        }

        fn parse_state(s: &str) -> RuntimeState {
            match s {
                "visible" => RuntimeState::Visible,
                "hidden" => RuntimeState::Hidden,
                "disabled" => RuntimeState::Disabled,
                _ => RuntimeState::Unknown,
            }
        }

        fn item_applies_to_scene(item: &MenuItem, scene: &SceneFilter) -> bool {
            match scene {
                SceneFilter::Image => item
                    .scenes
                    .iter()
                    .any(|s| matches!(s, SceneFilter::Image | SceneFilter::File)),
                SceneFilter::CustomExt(ext) => {
                    let clean = ext.trim().trim_start_matches('.').to_ascii_lowercase();
                    let dotted = format!(".{clean}");
                    let is_img = is_image_extension(&dotted);
                    item.scenes.iter().any(|s| match s {
                        SceneFilter::File => true,
                        SceneFilter::Image => is_img,
                        SceneFilter::CustomExt(e) => e
                            .trim()
                            .trim_start_matches('.')
                            .eq_ignore_ascii_case(&clean),
                        _ => false,
                    })
                }
                other => item.scenes.contains(other),
            }
        }

        fn verb_matches_item(verb_low: &str, item: &MenuItem) -> bool {
            let k = item.raw_key.trim().to_ascii_lowercase();
            if k == verb_low {
                return true;
            }
            if let Some(clsid) = item.probe_clsid.as_deref() {
                if clsid.trim().eq_ignore_ascii_case(verb_low) {
                    return true;
                }
            }
            matches!(
                (verb_low, k.as_str()),
                ("open", "dir_open" | "file_open")
                    | ("openas", "open with" | "file_open_with")
                    | (
                        "copyaspath",
                        "copyaspathmenu" | "copy_as_path" | "file_copy_as_path"
                    )
                    | ("windows.modernshare", "modernsharing")
                    | ("previousversions", "classic_previous_versions")
                    | ("pintostartscreen", "pintostartscreen" | "pin_to_start")
                    | ("cut", "classic_cut")
                    | ("copy", "classic_copy")
                    | ("link", "classic_create_shortcut")
                    | ("delete", "classic_delete")
                    | ("rename", "classic_rename")
                    | ("properties", "dir_properties" | "file_properties")
                    | ("setdesktopwallpaper", "img_set_wallpaper")
                    | ("pintohomefile", "img_add_favorites")
                    | ("rotate90", "img_rotate_right")
                    | ("rotate270", "img_rotate_left")
                    | ("resize", "imageresizer")
            )
        }

        fn is_system_builtin_verb(verb_low: &str) -> bool {
            matches!(
                verb_low,
                "open"
                    | "edit"
                    | "print"
                    | "printto"
                    | "openas"
                    | "copyaspath"
                    | "windows.modernshare"
                    | "previousversions"
                    | "pintostartscreen"
                    | "cut"
                    | "copy"
                    | "link"
                    | "delete"
                    | "rename"
                    | "properties"
                    | "setdesktopwallpaper"
                    | "pintohomefile"
                    | "rotate90"
                    | "rotate270"
                    | "new"
                    | "resize"
                    | "view"
                    | "arrange"
                    | "refresh"
                    | "paste"
                    | "undo"
            )
        }

        let Some(probe_exe) = find_probe_exe() else {
            return;
        };

        let mut scenes: Vec<(String, String, SceneFilter)> = vec![
            (
                "desktop".to_string(),
                "desktop".to_string(),
                SceneFilter::Desktop,
            ),
            ("dir".to_string(), "dir".to_string(), SceneFilter::Dir),
            ("file".to_string(), "file".to_string(), SceneFilter::File),
            ("image".to_string(), "image".to_string(), SceneFilter::Image),
        ];
        let mut seen_scene_keys: HashSet<String> =
            scenes.iter().map(|(k, _, _)| k.clone()).collect();
        for ext in extra_exts {
            let clean = ext.trim().trim_start_matches('.').to_ascii_lowercase();
            if clean.is_empty() {
                continue;
            }
            let key = format!(".{clean}");
            if seen_scene_keys.insert(key.clone()) {
                scenes.push((key, format!("ext:.{clean}"), SceneFilter::CustomExt(clean)));
            }
        }

        struct SceneProbeJob {
            scene_key: String,
            scene_arg: String,
            scene_filter: SceneFilter,
            pairs: Vec<(String, String)>,
        }

        // Build per-scene CLSID probe lists before launching parallel probe workers.
        let scene_jobs: Vec<SceneProbeJob> = scenes
            .into_iter()
            .map(|(scene_key, scene_arg, scene_filter)| {
                let mut pairs: Vec<(String, String)> = Vec::new();
                let mut seen: HashSet<(String, String)> = HashSet::new();
                for item in items.iter() {
                    if !item_applies_to_scene(item, &scene_filter) {
                        continue;
                    }
                    let (Some(clsid), Some(kind)) =
                        (item.probe_clsid.as_deref(), item.probe_kind.as_deref())
                    else {
                        continue;
                    };
                    let pair = (kind.to_ascii_lowercase(), clsid.trim().to_ascii_uppercase());
                    if seen.insert(pair.clone()) {
                        pairs.push(pair);
                    }
                }
                SceneProbeJob {
                    scene_key,
                    scene_arg,
                    scene_filter,
                    pairs,
                }
            })
            .collect();

        let dumps: Vec<SceneProbeDump> = std::thread::scope(|s| {
            let handles: Vec<_> = scene_jobs
                .into_iter()
                .map(|job| {
                    let SceneProbeJob {
                        scene_key,
                        scene_arg,
                        scene_filter,
                        pairs,
                    } = job;
                    let probe_exe = probe_exe.clone();
                    s.spawn(move || {
                        let mut dump = SceneProbeDump {
                            scene_key,
                            scene_filter,
                            menu_rows: Vec::new(),
                            clsid_outcomes: HashMap::new(),
                        };

                        // Run batch probe with per-CLSID crash recovery: if a buggy third-party
                        // COM DLL crashes `osm-probe.exe` mid-batch, mark that CLSID `Unknown`
                        // and respawn with `--skip-menu` for the remaining CLSIDs.
                        let mut cursor = 0usize;
                        let mut menu_dumped = false;
                        let mut attempts = 0usize;
                        const MAX_CRASH_RETRIES: usize = 6;

                        while (!menu_dumped || cursor < pairs.len()) && attempts < MAX_CRASH_RETRIES
                        {
                            attempts += 1;
                            let mut cmd = Command::new(&probe_exe);
                            cmd.args(["--batch-scene", &scene_arg]);
                            if menu_dumped {
                                cmd.arg("--skip-menu");
                            }
                            let Ok(mut child) = cmd
                                .stdin(Stdio::piped())
                                .stdout(Stdio::piped())
                                .stderr(Stdio::null())
                                .creation_flags(CREATE_NO_WINDOW)
                                .spawn()
                            else {
                                break;
                            };

                            let remaining = &pairs[cursor..];
                            if let Some(mut stdin) = child.stdin.take() {
                                let mut payload = String::new();
                                for (kind, clsid) in remaining {
                                    payload.push_str(kind);
                                    payload.push('\t');
                                    payload.push_str(clsid);
                                    payload.push('\n');
                                }
                                let _ = stdin.write_all(payload.as_bytes());
                            }

                            let stdout_handle = child.stdout.take().map(|mut stdout| {
                                std::thread::spawn(move || {
                                    let mut buf = String::new();
                                    let _ = stdout.read_to_string(&mut buf);
                                    buf
                                })
                            });

                            let deadline = Instant::now() + SCENE_TIMEOUT;
                            let exited = loop {
                                match child.try_wait() {
                                    Ok(Some(_)) => break true,
                                    Ok(None) if Instant::now() < deadline => {
                                        std::thread::sleep(Duration::from_millis(20));
                                    }
                                    _ => break false,
                                }
                            };
                            if !exited {
                                let _ = child.kill();
                                let _ = child.wait();
                            }

                            let out = stdout_handle
                                .and_then(|h| h.join().ok())
                                .unwrap_or_default();

                            let mut completed_in_run = 0usize;
                            for line in out.lines() {
                                let trimmed = line.trim();
                                if !trimmed.starts_with('{') {
                                    continue;
                                }
                                let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
                                else {
                                    continue;
                                };
                                if let Some(arr) = val.get("items").and_then(|v| v.as_array()) {
                                    for (idx, row) in arr.iter().enumerate() {
                                        let tier = row
                                            .get("tier")
                                            .and_then(serde_json::Value::as_u64)
                                            .unwrap_or(0)
                                            .min(250)
                                            as u8;
                                        let title = row
                                            .get("title")
                                            .and_then(serde_json::Value::as_str)
                                            .unwrap_or("")
                                            .trim()
                                            .to_string();
                                        let verb = row
                                            .get("verb")
                                            .and_then(serde_json::Value::as_str)
                                            .map(|v| v.trim().to_string())
                                            .filter(|v| !v.is_empty());
                                        if !title.is_empty() {
                                            dump.menu_rows.push(LiveMenuRow {
                                                tier,
                                                rank: idx as u16,
                                                title,
                                                verb,
                                            });
                                        }
                                    }
                                } else if let (Some(clsid), Some(kind), Some(res)) = (
                                    val.get("clsid").and_then(serde_json::Value::as_str),
                                    val.get("kind").and_then(serde_json::Value::as_str),
                                    val.get("result"),
                                ) {
                                    completed_in_run += 1;
                                    let state = res
                                        .get("state")
                                        .and_then(serde_json::Value::as_str)
                                        .map(parse_state)
                                        .unwrap_or(RuntimeState::Unknown);
                                    let title = res
                                        .get("title")
                                        .and_then(serde_json::Value::as_str)
                                        .map(|s| s.trim().to_string())
                                        .filter(|s| !s.is_empty());
                                    let titles = res
                                        .get("titles")
                                        .and_then(serde_json::Value::as_array)
                                        .map(|a| {
                                            a.iter()
                                                .filter_map(|v| {
                                                    v.as_str().map(|s| s.trim().to_string())
                                                })
                                                .filter(|s| !s.is_empty())
                                                .collect()
                                        })
                                        .unwrap_or_default();
                                    let verbs = res
                                        .get("verbs")
                                        .and_then(serde_json::Value::as_array)
                                        .map(|a| {
                                            a.iter()
                                                .filter_map(|v| {
                                                    v.as_str().map(|s| s.trim().to_string())
                                                })
                                                .filter(|s| !s.is_empty())
                                                .collect()
                                        })
                                        .unwrap_or_default();
                                    dump.clsid_outcomes.insert(
                                        (
                                            kind.to_ascii_lowercase(),
                                            clsid.trim().to_ascii_uppercase(),
                                        ),
                                        LiveClsidOutcome {
                                            state,
                                            title,
                                            titles,
                                            verbs,
                                        },
                                    );
                                }
                            }

                            menu_dumped = true;
                            cursor += completed_in_run;
                            if cursor < pairs.len() {
                                let crashed = &pairs[cursor];
                                dump.clsid_outcomes.entry(crashed.clone()).or_insert(
                                    LiveClsidOutcome {
                                        state: RuntimeState::Unknown,
                                        title: None,
                                        titles: Vec::new(),
                                        verbs: Vec::new(),
                                    },
                                );
                                cursor += 1;
                            }
                        }

                        dump
                    })
                })
                .collect();

            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });

        let mut discovered_extras: Vec<MenuItem> = Vec::new();

        for dump in dumps {
            // 1. Apply per-scene CLSID probe outcomes (visibility + real localized titles).
            for item in items.iter_mut() {
                if !item_applies_to_scene(item, &dump.scene_filter) {
                    continue;
                }
                let (Some(clsid), Some(kind)) =
                    (item.probe_clsid.as_deref(), item.probe_kind.as_deref())
                else {
                    continue;
                };
                let key = (kind.to_ascii_lowercase(), clsid.trim().to_ascii_uppercase());
                if let Some(outcome) = dump.clsid_outcomes.get(&key) {
                    item.scene_states
                        .insert(dump.scene_key.clone(), outcome.state);
                    // Aggregate runtime_state: Visible wins across scenes.
                    match (item.runtime_state, outcome.state) {
                        (Some(RuntimeState::Visible), _) => {}
                        (_, RuntimeState::Visible) => {
                            item.runtime_state = Some(RuntimeState::Visible);
                        }
                        (None, st) => item.runtime_state = Some(st),
                        (Some(RuntimeState::Unknown), st) if st != RuntimeState::Unknown => {
                            item.runtime_state = Some(st);
                        }
                        _ => {}
                    }
                    // Use the real localized title returned by Windows for unknown apps or
                    // AppX `IExplorerCommand` verbs (avoiding duplicate names on classic COM siblings).
                    if let Some(live_title) = outcome.title.as_deref() {
                        let is_unknown_label = lookup_friendly_name(&item.raw_key).is_none()
                            && item.display_zh.eq_ignore_ascii_case(&item.raw_key);
                        if is_unknown_label {
                            item.display_zh = live_title.to_string();
                            item.display_en = live_title.to_string();
                        }
                    }
                }
            }

            // 2. Align real Windows `QueryContextMenu` ordering (`scene_order`) and catch any
            // unknown third-party classic shell verb not covered by static registry paths.
            for row in &dump.menu_rows {
                let verb_low = row.verb.as_deref().map(str::to_ascii_lowercase);
                let title_low = row.title.to_ascii_lowercase();
                let mut matched_any = false;

                for item in items.iter_mut() {
                    if !item_applies_to_scene(item, &dump.scene_filter) {
                        continue;
                    }
                    let matched_by_verb = verb_low
                        .as_deref()
                        .is_some_and(|v| verb_matches_item(v, item));
                    let matched_by_clsid_probe = if let (Some(clsid), Some(kind)) =
                        (item.probe_clsid.as_deref(), item.probe_kind.as_deref())
                    {
                        let key = (kind.to_ascii_lowercase(), clsid.trim().to_ascii_uppercase());
                        dump.clsid_outcomes.get(&key).is_some_and(|o| {
                            o.state == RuntimeState::Visible
                                && (o.titles.iter().any(|t| t.eq_ignore_ascii_case(&row.title))
                                    || verb_low.as_deref().is_some_and(|vl| {
                                        o.verbs.iter().any(|v| v.eq_ignore_ascii_case(vl))
                                    }))
                        })
                    } else {
                        false
                    };
                    let matched_by_title = item.display_zh.to_ascii_lowercase() == title_low
                        || item.display_en.to_ascii_lowercase() == title_low;

                    if matched_by_verb || matched_by_clsid_probe || matched_by_title {
                        item.scene_order
                            .entry(dump.scene_key.clone())
                            .or_insert((row.tier, row.rank));
                        if item.is_dynamic && !item.scene_states.contains_key(&dump.scene_key) {
                            item.scene_states
                                .insert(dump.scene_key.clone(), RuntimeState::Visible);
                        }
                        if lookup_friendly_name(&item.raw_key).is_none()
                            && item.display_zh.eq_ignore_ascii_case(&item.raw_key)
                            && !row.title.trim().is_empty()
                        {
                            item.display_zh = row.title.clone();
                            item.display_en = row.title.clone();
                        }
                        matched_any = true;
                    }
                }

                // Auto-discover any unknown third-party classic shell verb on ANY PC directly
                // from Windows `QueryContextMenu` so nothing installed by the user is ever missed.
                if !matched_any {
                    if let Some(ref verb) = row.verb {
                        let vl = verb.to_ascii_lowercase();
                        let is_guid = vl.starts_with('{') && vl.ends_with('}');
                        if !is_guid && !is_system_builtin_verb(&vl) {
                            let mut scene_states = BTreeMap::new();
                            scene_states.insert(dump.scene_key.clone(), RuntimeState::Visible);
                            let mut scene_order = BTreeMap::new();
                            scene_order.insert(dump.scene_key.clone(), (row.tier, row.rank));
                            discovered_extras.push(MenuItem {
                                id: format!("shell_live_{}_{}", dump.scene_key, vl),
                                raw_key: verb.clone(),
                                display_zh: row.title.clone(),
                                display_en: row.title.clone(),
                                category_zh: "系统实时读取".to_string(),
                                category_en: "Live Shell".to_string(),
                                source: ItemSource::HklmProtected,
                                scenes: vec![dump.scene_filter.clone()],
                                visibility: MenuVisibility::Show,
                                group_id: None,
                                protection: None,
                                in_more_options: true,
                                is_dynamic: false,
                                probe_clsid: None,
                                probe_kind: None,
                                runtime_state: Some(RuntimeState::Visible),
                                children: Vec::new(),
                                icon_path: None,
                                scene_states,
                                scene_order,
                            });
                        }
                    }
                }
            }
            // 3. Align DefView-owned `classic_rename` right after `classic_delete` in the exact
            // same tier so Rename never falls below Properties when standalone `QueryContextMenu`
            // omits it.
            let delete_order = items
                .iter()
                .find(|i| i.raw_key.eq_ignore_ascii_case("classic_delete"))
                .and_then(|i| i.scene_order.get(&dump.scene_key).copied());
            if let Some((del_tier, del_rank)) = delete_order {
                if let Some(rename_item) = items
                    .iter_mut()
                    .find(|i| i.raw_key.eq_ignore_ascii_case("classic_rename"))
                {
                    rename_item
                        .scene_order
                        .entry(dump.scene_key.clone())
                        .or_insert((del_tier, del_rank.saturating_add(1)));
                }
            }
        }

        for extra in discovered_extras {
            merge_menu_item(items, extra);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (items, extra_exts);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_shell_menu_item, build_shell_menu_item_with_label, clean_registry_label,
        demo_scan_result, filter_main_items, filter_open_with, friendly_open_with_name,
        is_clsid_or_blank_noise, lookup_friendly_name, merge_menu_item, merge_open_with_entries,
        parse_appx_context_menu_entries,
    };
    use crate::model::{ItemSource, SceneFilter, StatusFilter};

    #[test]
    fn dictionary_covers_all_required_main_and_openwith_items() {
        let required_main = [
            "打开",
            "打开方式",
            "AI 操作",
            "共享对象",
            "设为桌面背景",
            "旋转",
            "添加到收藏夹",
            "压缩到",
            "复制文件地址",
            "属性",
            "Bandizip",
            "Clipchamp",
            "图像大小调整器",
            "PowerRename",
            "通过QQ发送到",
            "Code",
            "照片编辑",
            "画图编辑",
            "记事本编辑",
        ];
        for name in required_main {
            assert!(
                lookup_friendly_name(name).is_some(),
                "missing dictionary entry for main item: {name}"
            );
        }

        let required_ow = [
            "ViewRS",
            "WorkBuddy",
            "画图",
            "截图工具",
            "照片",
            "在应用商店中搜索",
            "搜索 Microsoft Store",
        ];
        for name in required_ow {
            assert!(
                lookup_friendly_name(name).is_some(),
                "missing dictionary entry for OpenWith item: {name}"
            );
        }
    }

    #[test]
    fn demo_dataset_contains_19_main_and_7_openwith_items() {
        let scan = demo_scan_result();
        assert_eq!(scan.main_items.len(), 19);
        assert_eq!(scan.open_with_items.len(), 7);
        assert!(
            scan.is_demo_data,
            "demo_scan_result must set is_demo_data = true"
        );
    }

    #[test]
    fn filters_by_scene_status_and_search_query() {
        let scan = demo_scan_result();
        let img_items =
            filter_main_items(&scan.main_items, &SceneFilter::Image, StatusFilter::All, "");
        assert!(img_items.iter().any(|i| i.id == "rotate"));
        assert!(!img_items.iter().any(|i| i.id == "notepadedit"));

        let all_store_ow =
            filter_open_with(&scan.open_with_items, StatusFilter::Protected, "Store");
        assert_eq!(all_store_ow.len(), 2);

        let ms_store_ow = filter_open_with(
            &scan.open_with_items,
            StatusFilter::Protected,
            "Microsoft Store",
        );
        assert_eq!(ms_store_ow.len(), 1);
        assert_eq!(ms_store_ow[0].id, "ow_store_ms");
    }

    #[test]
    fn friendly_open_with_name_cleans_uwp_and_exe_names() {
        use crate::model::Language;
        assert_eq!(
            friendly_open_with_name("Microsoft.Windows.Photos_8wekyb3d8bbwe!App", Language::ZhCn),
            "照片"
        );
        assert_eq!(
            friendly_open_with_name("Microsoft.Windows.Photos_8wekyb3d8bbwe!App", Language::EnUs),
            "Photos"
        );
        assert_eq!(
            friendly_open_with_name("LenovoAppStore.exe", Language::ZhCn),
            "联想应用商店"
        );
        assert_eq!(
            friendly_open_with_name("O+Connect.exe", Language::ZhCn),
            "O+ 互联"
        );
        assert_eq!(
            friendly_open_with_name("chrome.exe", Language::ZhCn),
            "Google Chrome"
        );
        assert_eq!(
            friendly_open_with_name("msedge.exe", Language::EnUs),
            "Microsoft Edge"
        );
        assert_eq!(
            friendly_open_with_name("CustomTool.exe", Language::ZhCn),
            "CustomTool"
        );
        assert_eq!(
            friendly_open_with_name("Vendor.MyApp_123456789abcd!App", Language::EnUs),
            "Vendor.MyApp"
        );
    }

    #[test]
    fn custom_ext_filter_matches_file_and_image_items() {
        let scan = demo_scan_result();
        let psd_items = filter_main_items(
            &scan.main_items,
            &SceneFilter::CustomExt("psd".to_string()),
            StatusFilter::All,
            "",
        );
        assert!(
            psd_items.iter().any(|i| i.id == "rotate"),
            "image ext should match Image items"
        );
        assert!(
            psd_items.iter().any(|i| i.id == "copyaspath"),
            "custom ext should match File items"
        );

        let json_items = filter_main_items(
            &scan.main_items,
            &SceneFilter::CustomExt("json".to_string()),
            StatusFilter::All,
            "",
        );
        assert!(
            !json_items.iter().any(|i| i.id == "rotate"),
            "non-image ext should not match Image-only items"
        );
        assert!(
            json_items.iter().any(|i| i.id == "copyaspath"),
            "custom ext should match File items"
        );
    }

    #[test]
    fn clsid_and_blank_noise_are_filtered_out() {
        assert!(is_clsid_or_blank_noise(""));
        assert!(is_clsid_or_blank_noise("   \t "));
        assert!(is_clsid_or_blank_noise("{}"));
        assert!(is_clsid_or_blank_noise("{   }"));
        assert!(is_clsid_or_blank_noise(
            "{09A47860-11B0-4DA5-AFA5-26D86198A780}"
        ));
        assert!(!is_clsid_or_blank_noise("Bandizip"));
        assert!(!is_clsid_or_blank_noise("PowerRename"));
    }

    #[test]
    fn build_shell_menu_item_grades_hkcu_hklm_and_com_handlers() {
        assert!(build_shell_menu_item(
            "{09A47860-11B0-4DA5-AFA5-26D86198A780}",
            "com_hklm_file",
            "HKLM\\SOFTWARE\\Classes\\*\\shellex\\ContextMenuHandlers",
            SceneFilter::File,
            ItemSource::HklmProtected,
            true,
        )
        .is_none());

        let hkcu_dir = build_shell_menu_item(
            "Code",
            "hkcu_dir",
            "HKCU\\Software\\Classes\\Directory\\shell",
            SceneFilter::Dir,
            ItemSource::Hkcu,
            false,
        )
        .expect("Code should be parsed");
        assert_eq!(hkcu_dir.source, ItemSource::Hkcu);
        assert!(hkcu_dir.protection.is_none());
        assert_eq!(hkcu_dir.scenes, vec![SceneFilter::Dir]);

        let hklm_desktop = build_shell_menu_item(
            "CustomDesktopItem",
            "hklm_desktop",
            "HKLM\\SOFTWARE\\Classes\\Directory\\Background\\shell",
            SceneFilter::Desktop,
            ItemSource::HklmProtected,
            false,
        )
        .expect("Desktop item should be parsed");
        assert_eq!(hklm_desktop.source, ItemSource::HklmProtected);
        assert!(hklm_desktop.protection.is_some());
        assert_eq!(hklm_desktop.scenes, vec![SceneFilter::Desktop]);

        let com_item = build_shell_menu_item(
            "Bandizip",
            "com_hklm_file",
            "HKLM\\SOFTWARE\\Classes\\*\\shellex\\ContextMenuHandlers",
            SceneFilter::File,
            ItemSource::HklmProtected,
            true,
        )
        .expect("Bandizip COM handler should be parsed");
        assert_eq!(com_item.source, ItemSource::HklmProtected);
        assert!(com_item
            .protection
            .as_ref()
            .is_some_and(|p| p.origin.contains("COM 只读")));
    }

    #[test]
    fn merge_menu_item_deduplicates_and_merges_scenes() {
        let mut items = Vec::new();
        let file_item = build_shell_menu_item(
            "Bandizip",
            "com_hklm_file",
            "HKLM\\SOFTWARE\\Classes\\*\\shellex\\ContextMenuHandlers",
            SceneFilter::File,
            ItemSource::HklmProtected,
            true,
        )
        .expect("valid item");
        let dir_item = build_shell_menu_item(
            "bandizip",
            "com_hklm_dir",
            "HKLM\\SOFTWARE\\Classes\\Directory\\shellex\\ContextMenuHandlers",
            SceneFilter::Dir,
            ItemSource::HklmProtected,
            true,
        )
        .expect("valid item");

        merge_menu_item(&mut items, file_item);
        merge_menu_item(&mut items, dir_item);
        assert_eq!(items.len(), 1);
        assert!(items[0].scenes.contains(&SceneFilter::File));
        assert!(items[0].scenes.contains(&SceneFilter::Dir));
    }

    #[test]
    fn merge_open_with_entries_dedups_by_ext_and_raw_name_and_preserves_state() {
        let mut existing = demo_scan_result().open_with_items;
        existing[0].visibility = crate::model::MenuVisibility::Hide;
        let orig_len = existing.len();

        let mut dup = existing[0].clone();
        dup.id = "ow_hkcu_png_z".to_string(); // different id, same ext + raw_name
        dup.raw_name = dup.raw_name.to_ascii_uppercase();
        dup.visibility = crate::model::MenuVisibility::Show;

        merge_open_with_entries(&mut existing, vec![dup]);
        assert_eq!(existing.len(), orig_len);
        assert_eq!(existing[0].visibility, crate::model::MenuVisibility::Hide);
    }

    #[test]
    fn friendly_dictionary_maps_common_system_verbs() {
        use super::friendly_menu_display_name;
        use crate::model::{Language, MenuItem, MenuVisibility};
        let cases = [
            ("pintohomefile", "添加到收藏夹", "Add to Favorites"),
            ("removeproperties", "移除属性", "Remove properties"),
            ("git_gui", "Git GUI", "Git GUI"),
            ("git_shell", "Git Bash", "Git Bash"),
            ("cmd", "命令提示符", "Command Prompt"),
            ("Powershell", "PowerShell", "PowerShell"),
            ("find", "搜索", "Search"),
            (
                "UpdateEncryptionSettings",
                "更新加密设置",
                "Update encryption settings",
            ),
            (
                "UpdateEncryptionSettingsWork",
                "更新加密设置（工作）",
                "Update encryption settings (Work)",
            ),
            ("OppoConnectShare", "OPPO 互传", "OPPO Connect Share"),
            ("ZCode.OpenInZCode", "用 ZCode 打开", "Open in ZCode"),
            ("AnyCode", "在代码编辑器打开", "Open with Code"),
            ("WSL", "WSL", "WSL"),
        ];
        for (raw, zh, en) in cases {
            let meta = lookup_friendly_name(raw).expect("verb must exist in dictionary");
            assert_eq!(meta.display_zh, zh, "zh mismatch for {raw}");
            assert_eq!(meta.display_en, en, "en mismatch for {raw}");
        }
        let item = MenuItem {
            id: "pintohomefile".to_string(),
            raw_key: "pintohomefile".to_string(),
            display_zh: "pintohomefile".to_string(),
            display_en: "pintohomefile".to_string(),
            source: ItemSource::HklmProtected,
            category_zh: "系统".to_string(),
            category_en: "System".to_string(),
            scenes: vec![SceneFilter::File],
            visibility: MenuVisibility::Show,
            group_id: None,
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
        };
        assert_eq!(
            friendly_menu_display_name(&item, Language::ZhCn),
            "添加到收藏夹"
        );
        assert_eq!(
            friendly_menu_display_name(&item, Language::EnUs),
            "Add to Favorites"
        );
        assert_eq!(
            super::lookup_item_description("OppoConnectShare", Language::ZhCn),
            Some("跨设备发送文件")
        );
        assert_eq!(
            super::lookup_item_description("UnknownCustomVerb_XYZ", Language::ZhCn),
            None
        );
    }

    #[test]
    fn clean_registry_label_strips_ampersand_and_rejects_resource_refs() {
        assert_eq!(
            clean_registry_label("Open Git &GUI here"),
            Some("Open Git GUI here".to_string())
        );
        assert_eq!(
            clean_registry_label("护眼卫士"),
            Some("护眼卫士".to_string())
        );
        assert_eq!(clean_registry_label("@shell32.dll,-8506"), None);
        assert_eq!(clean_registry_label("ms-resource:AppDisplayName"), None);
        assert_eq!(clean_registry_label("   "), None);
    }

    #[test]
    fn build_shell_menu_item_with_label_uses_registry_fallback() {
        let lenovo = build_shell_menu_item_with_label(
            "Lenovo",
            Some("护眼卫士"),
            "hklm_desktop",
            "HKLM\\SOFTWARE\\Classes\\Directory\\Background\\shell",
            SceneFilter::Desktop,
            ItemSource::HklmProtected,
            false,
        )
        .expect("Lenovo key should build");
        assert_eq!(lenovo.display_zh, "护眼卫士");
        assert_eq!(lenovo.display_en, "护眼卫士");
        assert_eq!(lenovo.raw_key, "Lenovo");

        let display = build_shell_menu_item_with_label(
            "Display",
            Some("@C:\\WINDOWS\\System32\\display.dll,-4"),
            "hklm_deskbg",
            "HKLM\\SOFTWARE\\Classes\\DesktopBackground\\Shell",
            SceneFilter::Desktop,
            ItemSource::HklmProtected,
            false,
        )
        .expect("Display key should build");
        assert_eq!(display.display_zh, "显示设置");
        assert_eq!(display.display_en, "Display settings");
    }

    #[test]
    fn parse_appx_context_menu_entries_parses_verbs_and_merges_scenes() {
        let amd_xml = r#"
<Package>
  <Properties>
    <DisplayName>AMD Radeon Software</DisplayName>
  </Properties>
  <Applications>
    <Application>
      <Extensions>
        <desktop4:Extension Category="windows.fileExplorerContextMenus">
          <desktop4:FileExplorerContextMenus>
            <desktop5:ItemType Type="Directory\Background">
              <desktop5:Verb Id="Command1" Clsid="FDADFEE3-02D1-4E7C-A511-380F4C98D73B" />
            </desktop5:ItemType>
          </desktop4:FileExplorerContextMenus>
        </desktop4:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>"#;
        let amd_items =
            parse_appx_context_menu_entries("AdvancedMicroDevicesInc-RSXCM_22.10.0.0_x64", amd_xml);
        assert_eq!(amd_items.len(), 1);
        assert_eq!(amd_items[0].display_zh, "AMD Radeon Software");
        assert_eq!(amd_items[0].scenes, vec![SceneFilter::Desktop]);
        assert!(amd_items[0]
            .protection
            .as_ref()
            .is_some_and(|p| p.origin.contains("AppX")));

        let term_xml = r#"
<Package>
  <Properties>
    <DisplayName>Windows Terminal</DisplayName>
  </Properties>
  <desktop4:FileExplorerContextMenus>
    <desktop5:ItemType Type="Directory">
      <desktop5:Verb Id="OpenTerminalHere" Clsid="9f156763-7844-4dc4-b2b1-901f640f5155" />
    </desktop5:ItemType>
    <desktop5:ItemType Type="Directory\Background">
      <desktop5:Verb Id="OpenTerminalHere" Clsid="9f156763-7844-4dc4-b2b1-901f640f5155" />
    </desktop5:ItemType>
  </desktop4:FileExplorerContextMenus>
</Package>"#;
        let term_items =
            parse_appx_context_menu_entries("Microsoft.WindowsTerminal_1.25.0_x64", term_xml);
        assert_eq!(term_items.len(), 1);
        assert_eq!(term_items[0].display_zh, "在终端中打开");
        assert_eq!(term_items[0].display_en, "Open in Terminal");
        assert!(term_items[0].scenes.contains(&SceneFilter::Dir));
        assert!(term_items[0].scenes.contains(&SceneFilter::Desktop));
    }

    #[test]
    fn infer_shell_visibility_matches_windows_hidden_flags() {
        use super::infer_shell_visibility;
        use crate::model::MenuVisibility;

        assert_eq!(
            infer_shell_visibility(false, false, false, false, false),
            MenuVisibility::Show
        );
        // git_gui / AnyCode / OppoConnectShare pattern
        assert_eq!(
            infer_shell_visibility(true, true, false, true, false),
            MenuVisibility::Hide
        );
        // LegacyDisable alone (e.g. find)
        assert_eq!(
            infer_shell_visibility(true, false, false, false, false),
            MenuVisibility::Hide
        );
        // ProgrammaticAccessOnly alone (e.g. removeproperties)
        assert_eq!(
            infer_shell_visibility(false, true, false, false, false),
            MenuVisibility::Hide
        );
        // Extended Shift-only verbs (e.g. cmd, Powershell, WSL)
        assert_eq!(
            infer_shell_visibility(false, false, true, false, true),
            MenuVisibility::Hide
        );
        // HideBasedOnVelocityId without ShowBasedOnVelocityId
        assert_eq!(
            infer_shell_visibility(false, false, false, true, false),
            MenuVisibility::Hide
        );
        // HideBasedOnVelocityId overridden by ShowBasedOnVelocityId
        assert_eq!(
            infer_shell_visibility(false, false, false, true, true),
            MenuVisibility::Show
        );
    }

    #[test]
    fn merge_menu_item_merges_children_and_more_options_flag() {
        use crate::model::{MenuChildItem, MenuVisibility};

        let mut items = Vec::new();
        let mut classic = build_shell_menu_item(
            "OppoConnectShare",
            "hkcu_file",
            "HKCU\\Software\\Classes\\*\\shell",
            SceneFilter::File,
            ItemSource::Hkcu,
            false,
        )
        .expect("classic item");
        classic.in_more_options = true;
        classic.children.push(MenuChildItem {
            id: "hkcu_file_oppoconnectshare_sub_dev1".to_string(),
            raw_key: "ShareToDev_1".to_string(),
            display_zh: "OPPO Find X8 Ultra".to_string(),
            display_en: "OPPO Find X8 Ultra".to_string(),
            visibility: MenuVisibility::Show,
        });

        let mut dup = build_shell_menu_item(
            "oppoconnectshare",
            "hklm_file",
            "HKLM\\SOFTWARE\\Classes\\*\\shell",
            SceneFilter::File,
            ItemSource::HklmProtected,
            false,
        )
        .expect("same-scene file item");
        dup.in_more_options = false;
        dup.children.push(MenuChildItem {
            id: "hklm_file_oppoconnectshare_sub_dev1".to_string(),
            raw_key: "sharetodev_1".to_string(),
            display_zh: "OPPO Find X8 Ultra".to_string(),
            display_en: "OPPO Find X8 Ultra".to_string(),
            visibility: MenuVisibility::Show,
        });
        dup.children.push(MenuChildItem {
            id: "hklm_file_oppoconnectshare_sub_dev2".to_string(),
            raw_key: "ShareToDev_2".to_string(),
            display_zh: "Tablet".to_string(),
            display_en: "Tablet".to_string(),
            visibility: MenuVisibility::Hide,
        });

        merge_menu_item(&mut items, classic);
        merge_menu_item(&mut items, dup);
        assert_eq!(items.len(), 1);

        // Classic shell verbs in DIFFERENT scenes must remain separate so Desktop and Dir
        // can be toggled independently.
        let dir_git = build_shell_menu_item(
            "git_shell",
            "hklm_dir",
            "HKLM\\SOFTWARE\\Classes\\Directory\\shell",
            SceneFilter::Dir,
            ItemSource::HklmProtected,
            false,
        )
        .expect("dir git_shell");
        let desktop_git = build_shell_menu_item(
            "git_shell",
            "hklm_desktop",
            "HKLM\\SOFTWARE\\Classes\\Directory\\Background\\shell",
            SceneFilter::Desktop,
            ItemSource::HklmProtected,
            false,
        )
        .expect("desktop git_shell");
        merge_menu_item(&mut items, dir_git);
        merge_menu_item(&mut items, desktop_git);
        let git_count = items
            .iter()
            .filter(|i| i.raw_key.eq_ignore_ascii_case("git_shell"))
            .count();
        assert_eq!(
            git_count, 2,
            "classic shell verbs in different scenes must stay independent"
        );
        assert!(!items[0].in_more_options);
        assert_eq!(items[0].children.len(), 2);
    }

    #[test]
    fn filter_open_with_by_scene_filters_dir_desktop_image_and_ext() {
        use super::filter_open_with_by_scene;
        let scan = demo_scan_result();
        assert!(filter_open_with_by_scene(
            &scan.open_with_items,
            &SceneFilter::Dir,
            StatusFilter::All,
            ""
        )
        .is_empty());
        assert!(filter_open_with_by_scene(
            &scan.open_with_items,
            &SceneFilter::Desktop,
            StatusFilter::All,
            ""
        )
        .is_empty());
        let img = filter_open_with_by_scene(
            &scan.open_with_items,
            &SceneFilter::Image,
            StatusFilter::All,
            "",
        );
        assert!(!img.is_empty());
        let png = filter_open_with_by_scene(
            &scan.open_with_items,
            &SceneFilter::CustomExt("png".to_string()),
            StatusFilter::All,
            "",
        );
        assert!(!png.is_empty());
        let pdf = filter_open_with_by_scene(
            &scan.open_with_items,
            &SceneFilter::CustomExt("pdf".to_string()),
            StatusFilter::All,
            "",
        );
        assert!(pdf.iter().all(|e| e.extension == "*"));
    }

    #[test]
    fn win_menu_sort_key_orders_desktop_items_like_windows_11() {
        use super::win_menu_sort_key;
        use crate::model::{MenuItem, MenuVisibility};
        let make = |raw: &str, zh: &str| MenuItem {
            id: raw.to_string(),
            raw_key: raw.to_string(),
            display_zh: zh.to_string(),
            display_en: zh.to_string(),
            category_zh: String::new(),
            category_en: String::new(),
            source: ItemSource::ShellNss,
            scenes: vec![SceneFilter::Desktop],
            visibility: MenuVisibility::Show,
            group_id: None,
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
        };
        let mut items = [
            make("OpenTerminalHere", "在终端中打开"),
            make("Personalize", "个性化"),
            make("AMD Radeon Software", "AMD Radeon Software"),
            make("new", "新建"),
            make("view", "查看"),
            make("Display", "显示设置"),
            make("refresh", "刷新"),
            make("sort_by", "排序方式"),
            make("undo", "撤销"),
            make("new_folder", "新建文件夹"),
            make("PowerRenameCommand", "使用 PowerRename 重命名"),
            make("OpenWithCode", "通过 Code 打开"),
        ];
        items.sort_by_key(|it| win_menu_sort_key(it, &SceneFilter::Desktop));
        let keys: Vec<&str> = items.iter().map(|i| i.raw_key.as_str()).collect();
        assert_eq!(
            keys,
            vec![
                "view",
                "sort_by",
                "refresh",
                "undo",
                "new",
                "Display",
                "Personalize",
                "AMD Radeon Software",
                "new_folder",
                "PowerRenameCommand",
                "OpenWithCode",
                "OpenTerminalHere",
            ]
        );
    }

    #[test]
    fn parse_probe_json_maps_all_runtime_states() {
        use super::parse_probe_json;
        use crate::model::RuntimeState;
        assert_eq!(
            parse_probe_json(r#"{"state":"visible","title":"Open","detail":"ok"}"#),
            Some(RuntimeState::Visible)
        );
        assert_eq!(
            parse_probe_json(r#"{"state":"hidden","title":"EditStickers","detail":"ECS_HIDDEN"}"#),
            Some(RuntimeState::Hidden)
        );
        assert_eq!(
            parse_probe_json(r#"{"state":"disabled","title":null,"detail":"ECS_DISABLED"}"#),
            Some(RuntimeState::Disabled)
        );
        assert_eq!(
            parse_probe_json(r#"{"state":"unknown","title":null,"detail":"err"}"#),
            Some(RuntimeState::Unknown)
        );
        assert_eq!(parse_probe_json("not json"), None);
    }

    #[test]
    fn builtin_preview_submenus_return_expected_readonly_entries() {
        use super::{builtin_preview_submenu_items, has_builtin_preview_submenu};
        use crate::model::Language;
        assert!(has_builtin_preview_submenu("view"));
        assert!(has_builtin_preview_submenu("SORT_BY"));
        assert!(!has_builtin_preview_submenu("refresh"));
        assert_eq!(
            builtin_preview_submenu_items("view", Language::ZhCn).len(),
            6
        );
        assert_eq!(
            builtin_preview_submenu_items("sort_by", Language::EnUs),
            &["Name", "Size", "Item type", "Date modified"]
        );
    }

    #[test]
    fn shell_new_helpers_validate_flags_build_labels_and_sort_shortcut_first() {
        use super::{
            build_shell_new_child, is_valid_shell_new_flags, lookup_shell_new_label,
            shell_new_sort_key,
        };
        assert!(!is_valid_shell_new_flags(false, false, false, false));
        assert!(is_valid_shell_new_flags(true, false, false, false));
        assert!(is_valid_shell_new_flags(false, false, true, false));

        assert_eq!(
            lookup_shell_new_label(".DOCX"),
            Some(("Microsoft Word 文档", "Microsoft Word Document"))
        );

        let zip =
            build_shell_new_child("new_id", ".zip", Some("ZIP 压缩文件"), None).expect("zip child");
        assert_eq!(zip.raw_key, "shellnew_zip");
        assert_eq!(zip.display_zh, "ZIP 压缩文件");

        let custom = build_shell_new_child("new_id", ".foo", Some("Foo &Document"), None)
            .expect("custom child");
        assert_eq!(custom.display_zh, "Foo Document");
        assert_eq!(custom.display_en, "Foo Document");

        let lnk =
            build_shell_new_child("new_id", ".lnk", Some("Shortcut"), None).expect("lnk child");
        assert!(shell_new_sort_key(&lnk) < shell_new_sort_key(&zip));
        assert!(build_shell_new_child("new_id", ".", None, None).is_none());
        assert!(build_shell_new_child("new_id", ".a/b", None, None).is_none());
    }

    #[test]
    fn icon_helpers_extract_manifest_logo_sanitize_stem_and_parse_command() {
        use super::{extract_appx_logo_rel, extract_exe_from_command, sanitize_icon_filename};

        let xml_visual = r#"
            <Package>
              <Properties><Logo>Assets\StoreLogo.png</Logo></Properties>
              <Applications>
                <Application Id="App">
                  <uap:VisualElements Square44x44Logo="Assets\Square44x44Logo.png" />
                </Application>
              </Applications>
            </Package>
        "#;
        assert_eq!(
            extract_appx_logo_rel(xml_visual).as_deref(),
            Some(r"Assets\Square44x44Logo.png")
        );

        let xml_fallback =
            r#"<Package><Properties><Logo>Images\App.png</Logo></Properties></Package>"#;
        assert_eq!(
            extract_appx_logo_rel(xml_fallback).as_deref(),
            Some(r"Images\App.png")
        );
        assert_eq!(extract_appx_logo_rel("<Package></Package>"), None);

        assert_eq!(sanitize_icon_filename("{1861E28B-A1F0}"), "_1861e28b-a1f0_");
        assert_eq!(sanitize_icon_filename("   "), "icon");

        assert_eq!(
            extract_exe_from_command(r#""C:\Program Files\Git\git-bash.exe" --cd=%V"#).as_deref(),
            Some(r"C:\Program Files\Git\git-bash.exe")
        );
        assert_eq!(
            extract_exe_from_command(r"C:\Windows\notepad.exe %1").as_deref(),
            Some(r"C:\Windows\notepad.exe")
        );
        assert_eq!(
            extract_exe_from_command(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
                .as_deref(),
            Some(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
        );
        assert_eq!(
            extract_exe_from_command(
                r#"C:\Program Files (x86)\Common Files\LenovoAppStoreNotify\LenovoAppStoreNotify.exe -c popup "%1""#
            )
            .as_deref(),
            Some(r"C:\Program Files (x86)\Common Files\LenovoAppStoreNotify\LenovoAppStoreNotify.exe")
        );
        assert_eq!(extract_exe_from_command("   "), None);

        use super::appx_family_short_key;
        assert_eq!(
            appx_family_short_key("Microsoft.Windows.Photos_8wekyb3d8bbwe!App").as_deref(),
            Some("microsoft.windows.photos")
        );
        assert_eq!(appx_family_short_key("chrome.exe"), None);
        assert_eq!(appx_family_short_key("!App"), None);
    }

    #[test]
    fn filter_open_with_by_scene_separates_file_and_image_extensions() {
        use super::{demo_openwith, filter_open_with_by_scene};
        use crate::model::MenuVisibility;
        let entries = vec![
            demo_openwith(
                "ow_png_1",
                "viewrs.exe",
                "OpenWithList",
                ".png",
                ItemSource::Hkcu,
                MenuVisibility::Show,
                None,
            ),
            demo_openwith(
                "ow_jpg_1",
                "Microsoft.Windows.Photos_8wekyb3d8bbwe!App",
                "OpenWithList",
                ".jpg",
                ItemSource::Hkcu,
                MenuVisibility::Show,
                None,
            ),
            demo_openwith(
                "ow_docx_1",
                "WINWORD.EXE",
                "OpenWithList",
                ".docx",
                ItemSource::Hkcu,
                MenuVisibility::Show,
                None,
            ),
            demo_openwith(
                "ow_pdf_1",
                "msedge.exe",
                "OpenWithList",
                ".pdf",
                ItemSource::Hkcu,
                MenuVisibility::Show,
                None,
            ),
        ];

        let file_ow =
            filter_open_with_by_scene(&entries, &SceneFilter::File, StatusFilter::All, "");
        assert_eq!(file_ow.len(), 2);
        assert!(file_ow
            .iter()
            .all(|e| matches!(e.extension.as_str(), ".docx" | ".pdf")));

        let img_ow =
            filter_open_with_by_scene(&entries, &SceneFilter::Image, StatusFilter::All, "");
        assert_eq!(img_ow.len(), 2);
        assert!(img_ow
            .iter()
            .all(|e| matches!(e.extension.as_str(), ".png" | ".jpg")));
    }

    #[test]
    fn sync_open_with_entries_prunes_stale_shown_but_preserves_user_hidden() {
        use super::{demo_openwith, sync_open_with_entries};
        use crate::model::MenuVisibility;

        let mut existing = vec![
            demo_openwith(
                "ow_docx_word",
                "WINWORD.EXE",
                "OpenWithList",
                ".docx",
                ItemSource::Hkcu,
                MenuVisibility::Show,
                None,
            ),
            demo_openwith(
                "ow_docx_ghost_chrome",
                "chrome.exe",
                "OpenWithList",
                ".docx",
                ItemSource::Hkcu,
                MenuVisibility::Show,
                None,
            ),
            demo_openwith(
                "ow_docx_hidden_lenovo",
                "LenovoAppStore.exe",
                "OpenWithList",
                ".docx",
                ItemSource::Hkcu,
                MenuVisibility::Hide,
                None,
            ),
            demo_openwith(
                "ow_unscanned_psd",
                "Photoshop.exe",
                "OpenWithList",
                ".psd",
                ItemSource::Hkcu,
                MenuVisibility::Show,
                None,
            ),
        ];

        let incoming = vec![demo_openwith(
            "ow_docx_word",
            "WINWORD.EXE",
            "OpenWithList",
            ".docx",
            ItemSource::Hkcu,
            MenuVisibility::Show,
            None,
        )];
        sync_open_with_entries(&mut existing, incoming, &[".docx".to_string()]);

        assert!(existing.iter().any(|e| e.raw_name == "WINWORD.EXE"));
        assert!(!existing.iter().any(|e| e.raw_name == "chrome.exe"));
        assert!(existing
            .iter()
            .any(|e| e.raw_name == "LenovoAppStore.exe" && e.visibility == MenuVisibility::Hide));
        assert!(existing.iter().any(|e| e.extension == ".psd"));

        // Internal picker hosts must be pruned even when marked hidden.
        existing.push(demo_openwith(
            "ow_picker",
            "PickerHost.exe",
            "OpenWithList",
            ".jpg",
            ItemSource::Hkcu,
            MenuVisibility::Hide,
            None,
        ));
        sync_open_with_entries(&mut existing, vec![], &[".jpg".to_string()]);
        assert!(!existing
            .iter()
            .any(|e| e.raw_name.eq_ignore_ascii_case("PickerHost.exe")));
    }

    #[test]
    fn extract_windowsapps_pkg_short_parses_store_exe_paths() {
        use super::{extract_windowsapps_pkg_short, is_internal_open_with_host};

        assert_eq!(
            extract_windowsapps_pkg_short(
                r"C:\Program Files\WindowsApps\Microsoft.Paint_11.2609.441.0_x64__8wekyb3d8bbwe\PaintApp\mspaint.exe"
            )
            .as_deref(),
            Some("Microsoft.Paint")
        );
        assert_eq!(
            extract_windowsapps_pkg_short(r"C:\Program Files\WorkBuddy\WorkBuddy.exe"),
            None
        );
        assert!(is_internal_open_with_host("PickerHost.exe"));
        assert!(is_internal_open_with_host("openwith.exe"));
        assert!(!is_internal_open_with_host("viewrs.exe"));
    }

    #[test]
    fn friendly_open_with_display_name_uses_live_ui_name_fallback() {
        use super::{demo_openwith, friendly_open_with_display_name};
        use crate::model::{Language, MenuVisibility};

        let mut entry = demo_openwith(
            "ow_mp4_screenbox",
            "18496Starpine.Screenbox_rm8wvch11q4my!App",
            "OpenWithList",
            ".mp4",
            ItemSource::Hkcu,
            MenuVisibility::Show,
            None,
        );
        entry.display_zh = "Screenbox 媒体播放器".to_string();
        entry.display_en = "Screenbox Media Player".to_string();

        assert_eq!(
            friendly_open_with_display_name(&entry, Language::ZhCn),
            "Screenbox 媒体播放器"
        );
        assert_eq!(
            friendly_open_with_display_name(&entry, Language::EnUs),
            "Screenbox Media Player"
        );
    }

    #[cfg(windows)]
    #[test]
    fn live_windows_open_with_scan_separates_scenes_and_filters_ghosts() {
        use super::{filter_open_with_by_scene, is_image_extension, scan_all};
        let scan = scan_all();
        let file_ow = filter_open_with_by_scene(
            &scan.open_with_items,
            &SceneFilter::File,
            StatusFilter::All,
            "",
        );
        assert!(
            file_ow.iter().all(|e| !is_image_extension(&e.extension)),
            "File scene OpenWith must not include image extensions"
        );
        if std::env::var_os("OSM_STRICT_LOCAL_APPS").is_some() {
            let docx_ow = filter_open_with_by_scene(
                &scan.open_with_items,
                &SceneFilter::CustomExt("docx".to_string()),
                StatusFilter::All,
                "",
            );
            assert!(
                !docx_ow
                    .iter()
                    .any(|e| e.raw_name.eq_ignore_ascii_case("chrome.exe")),
                "Ghost chrome.exe entry must not appear in live .docx OpenWith"
            );
        }

        // Verify every live `.jpg` / `.docx` OpenWith entry resolves cleanly and produces a real
        // reversible registry action when toggled to Hide (no silent no-ops, no PickerHost).
        let current_mru = crate::openwith_reg::capture_open_with_list_snapshots(&[".jpg", ".docx"]);
        for ext in [".jpg", ".docx"] {
            let ext_items: Vec<_> = scan
                .open_with_items
                .iter()
                .filter(|e| e.extension.eq_ignore_ascii_case(ext))
                .cloned()
                .collect();
            assert!(
                !ext_items
                    .iter()
                    .any(|e| super::is_internal_open_with_host(&e.raw_name)),
                "{ext} must never include internal picker hosts"
            );
            for mut item in ext_items {
                item.visibility = crate::model::MenuVisibility::Hide;
                let mru_plan = crate::openwith_reg::plan_open_with_changes_with_snapshots(
                    std::slice::from_ref(&item),
                    &current_mru,
                    &current_mru,
                );
                let has_mru_action = mru_plan
                    .iter()
                    .any(|p| matches!(p.outcome, crate::openwith_reg::OpenWithOutcome::Planned(_)));
                let assoc_actions = crate::openwith_reg::plan_open_with_assoc_overrides(
                    std::slice::from_ref(&item),
                );
                assert!(
                    has_mru_action || !assoc_actions.is_empty(),
                    "Hide on {ext} -> {} ({}) must produce at least one real registry action",
                    item.display_zh,
                    item.raw_name
                );
            }
        }
    }
}
