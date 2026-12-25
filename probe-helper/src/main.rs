//! Isolated out-of-process Windows Shell & COM probe for **OpenShellMenu**.
//!
//! Runs out-of-process with a strict timeout so any buggy third-party shell extension
//! DLL can never crash or freeze the main GUI process (which remains `#![forbid(unsafe_code)]`).
//!
//! Supported modes:
//! 1. Full real Windows context-menu dump for any scene (uses `IContextMenu::QueryContextMenu`
//!    on Desktop / Folder / File / Image / arbitrary `.ext` sample targets):
//!    `osm-probe.exe --dump-menu --scene <desktop|dir|file|image|ext:.xxx>`
//! 2. Individual COM / AppX extension probe with proper `IDataObject` (for file/folder/image)
//!    or `pidlFolder` (for desktop background):
//!    `osm-probe.exe --kind <explorer|context> --clsid <{GUID}> [--scene <...>] [--path <...>]`

use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use windows::core::{IUnknown, Interface, GUID, HSTRING, PCWSTR, PSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IDataObject,
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Diagnostics::Debug::{
    SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX,
};
use windows::Win32::System::Ole::IObjectWithSite;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, BHID_SFUIObject, FOLDERID_Desktop, IAssocHandler, IContextMenu,
    IExplorerCommand, ILCreateFromPathW, ILFree, IShellExtInit, IShellItem, IShellItemArray,
    IShellWindows, SHAssocEnumHandlers, SHChangeNotify, SHCreateItemFromIDList,
    SHCreateItemFromParsingName, SHCreateShellItemArrayFromShellItem, SHGetDesktopFolder,
    SHGetKnownFolderPath, ShellWindows, ASSOC_FILTER_RECOMMENDED, CMF_EXPLORE, CMF_NORMAL,
    CSIDL_DESKTOP, ECS_DISABLED, ECS_HIDDEN, GCS_VERBW, KNOWN_FOLDER_FLAG, SHCNE_ASSOCCHANGED,
    SHCNF_IDLIST, SWC_DESKTOP, SWFO_NEEDDISPATCH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUITEMINFOW,
    MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STRING, MIIM_SUBMENU,
};

/// Minimal spec-valid 1x1 JPEG image bytes so Windows treats the sample target as a genuine JPEG.
const MINIMAL_JPEG: &[u8] = &[
    0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01, 0x00, 0x48,
    0x00, 0x48, 0x00, 0x00, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x03, 0x02, 0x02, 0x03, 0x02, 0x02, 0x03,
    0x03, 0x03, 0x03, 0x04, 0x03, 0x03, 0x04, 0x05, 0x08, 0x05, 0x05, 0x04, 0x04, 0x05, 0x0a, 0x07,
    0x07, 0x06, 0x08, 0x0c, 0x0a, 0x0c, 0x0c, 0x0b, 0x0a, 0x0b, 0x0b, 0x0d, 0x0e, 0x12, 0x10, 0x0d,
    0x0e, 0x11, 0x0e, 0x0b, 0x0b, 0x10, 0x16, 0x10, 0x11, 0x13, 0x14, 0x15, 0x15, 0x15, 0x0c, 0x0f,
    0x17, 0x18, 0x16, 0x14, 0x18, 0x12, 0x14, 0x15, 0x14, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x01,
    0x00, 0x01, 0x01, 0x01, 0x11, 0x00, 0xff, 0xc4, 0x00, 0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0xff, 0xc4, 0x00, 0x14,
    0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0xd2, 0xcf, 0x20, 0xff,
    0xd9,
];

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn json_string_array(items: &[String]) -> String {
    let inner: Vec<String> = items
        .iter()
        .map(|s| format!("\"{}\"", escape_json(s)))
        .collect();
    format!("[{}]", inner.join(","))
}

fn format_probe_json(
    state: &str,
    title: Option<&str>,
    titles: &[String],
    verbs: &[String],
    detail: &str,
) -> String {
    let title_part = match title {
        Some(t) if !t.trim().is_empty() => format!("\"{}\"", escape_json(t.trim())),
        _ => "null".to_string(),
    };
    format!(
        "{{\"state\":\"{state}\",\"title\":{title_part},\"titles\":{},\"verbs\":{},\"detail\":\"{}\"}}",
        json_string_array(titles),
        json_string_array(verbs),
        escape_json(detail)
    )
}

fn emit_probe_json(
    state: &str,
    title: Option<&str>,
    titles: &[String],
    verbs: &[String],
    detail: &str,
) {
    println!("{}", format_probe_json(state, title, titles, verbs, detail));
}

/// Strips Win32 mnemonic accelerators such as `(&O)`, `(O)`, `&`, and invisible Unicode
/// formatting marks (`\u{200b}`, `\u{200e}`, etc.) from a menu label.
fn clean_menu_title(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{200e}' | '\u{200f}' | '\u{feff}'
            )
        })
        .collect();
    s = s.trim().to_string();
    // Strip trailing tab shortcut hints (e.g. "Open\tEnter").
    if let Some((head, _)) = s.split_once('\t') {
        s = head.trim().to_string();
    }
    // Strip trailing "(&X)" or "(X)" mnemonic commonly used in localized Windows menus.
    let bytes = s.as_bytes();
    if bytes.len() >= 4
        && bytes[bytes.len() - 4] == b'('
        && bytes[bytes.len() - 3] == b'&'
        && bytes[bytes.len() - 1] == b')'
    {
        s = s[..bytes.len() - 4].trim_end().to_string();
    } else if bytes.len() >= 3
        && bytes[bytes.len() - 3] == b'('
        && bytes[bytes.len() - 2].is_ascii_alphanumeric()
        && bytes[bytes.len() - 1] == b')'
    {
        s = s[..bytes.len() - 3].trim_end().to_string();
    }
    // Replace remaining single '&' accelerators while preserving literal "&&".
    s.replace("&&", "\x01")
        .replace('&', "")
        .replace('\x01', "&")
        .trim()
        .to_string()
}

fn parse_guid(raw: &str) -> Option<GUID> {
    let trimmed = raw.trim().trim_start_matches('{').trim_end_matches('}');
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 5 {
        return None;
    }
    let data1 = u32::from_str_radix(parts[0], 16).ok()?;
    let data2 = u16::from_str_radix(parts[1], 16).ok()?;
    let data3 = u16::from_str_radix(parts[2], 16).ok()?;
    let p3 = parts[3];
    let p4 = parts[4];
    if p3.len() != 4 || p4.len() != 12 {
        return None;
    }
    let mut data4 = [0u8; 8];
    data4[0] = u8::from_str_radix(&p3[0..2], 16).ok()?;
    data4[1] = u8::from_str_radix(&p3[2..4], 16).ok()?;
    for i in 0..6 {
        data4[2 + i] = u8::from_str_radix(&p4[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(GUID {
        data1,
        data2,
        data3,
        data4,
    })
}

fn desktop_dir() -> PathBuf {
    // SAFETY: `SHGetKnownFolderPath` allocates a COM task string when `Ok`, which we
    // immediately copy to a `PathBuf` and release via `CoTaskMemFree`.
    unsafe {
        if let Ok(pwstr) = SHGetKnownFolderPath(&FOLDERID_Desktop, KNOWN_FOLDER_FLAG(0), None) {
            if !pwstr.is_null() {
                let resolved = pwstr.to_string().ok();
                CoTaskMemFree(Some(pwstr.0.cast()));
                if let Some(dir) = resolved.map(PathBuf::from).filter(|p| p.is_dir()) {
                    return dir;
                }
            }
        }
    }
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|p| {
            let onedrive = p.join("OneDrive").join("Desktop");
            if onedrive.is_dir() {
                onedrive
            } else {
                p.join("Desktop")
            }
        })
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Public\\Desktop"))
}

/// Prepares a real filesystem sample target for a given scene so Windows Shell evaluates
/// extensions identically to a real user right-click on any PC.
fn ensure_scene_target(scene: &str) -> Result<PathBuf, String> {
    let s = scene.trim().to_ascii_lowercase();
    if s == "desktop" {
        return Ok(desktop_dir());
    }
    let probe_root = env::temp_dir().join("OpenShellMenu_Probe");
    fs::create_dir_all(&probe_root).map_err(|e| format!("mkdir probe_root: {e}"))?;

    if s == "dir" {
        let dir = probe_root.join("SampleFolder");
        fs::create_dir_all(&dir).map_err(|e| format!("mkdir SampleFolder: {e}"))?;
        return Ok(dir);
    }
    if s == "image" {
        let img = probe_root.join("sample.jpg");
        let needs_write = fs::metadata(&img).map_or(true, |m| m.len() != MINIMAL_JPEG.len() as u64);
        if needs_write {
            fs::write(&img, MINIMAL_JPEG).map_err(|e| format!("write sample.jpg: {e}"))?;
        }
        return Ok(img);
    }
    if s == "file" {
        let file = probe_root.join("sample.txt");
        if !file.is_file() {
            fs::write(&file, b"OpenShellMenu probe sample\r\n")
                .map_err(|e| format!("write sample.txt: {e}"))?;
        }
        return Ok(file);
    }
    if let Some(ext_raw) = s.strip_prefix("ext:") {
        let clean: String = ext_raw
            .trim()
            .trim_start_matches('.')
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if !clean.is_empty() {
            let file = probe_root.join(format!("sample.{clean}"));
            if !file.is_file() {
                let bytes: &[u8] = if clean == "jpg" || clean == "jpeg" {
                    MINIMAL_JPEG
                } else {
                    b"OpenShellMenu probe sample\r\n"
                };
                fs::write(&file, bytes).map_err(|e| format!("write sample.{clean}: {e}"))?;
            }
            return Ok(file);
        }
    }
    Ok(desktop_dir())
}

struct MenuRow {
    tier: u32,
    title: String,
    raw_title: String,
    verb: Option<String>,
    has_submenu: bool,
}

/// Queries the canonical wide verb string (`GCS_VERBW`) for `cmd_offset` from `menu`.
///
/// # Safety
/// Caller must have initialized COM on the current STA thread and provide a valid `IContextMenu`.
unsafe fn query_verb_w(menu: &IContextMenu, cmd_offset: usize) -> Option<String> {
    let mut buf = [0u16; 256];
    let hr = menu.GetCommandString(
        cmd_offset,
        GCS_VERBW,
        None,
        PSTR(buf.as_mut_ptr().cast()),
        buf.len() as u32,
    );
    if hr.is_err() {
        return None;
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..nul]).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Walks all top-level entries in a populated Win32 popup `HMENU` and extracts labels and verbs.
///
/// # Safety
/// Caller must pass a live `HMENU` populated by `menu_iface.QueryContextMenu` starting at
/// `id_first`, with COM initialized on the current thread.
unsafe fn read_hmenu_rows(hmenu: HMENU, menu_iface: &IContextMenu, id_first: u32) -> Vec<MenuRow> {
    let count = GetMenuItemCount(Some(hmenu));
    if count <= 0 {
        return Vec::new();
    }
    let mut rows = Vec::new();
    let mut tier = 0u32;
    let mut seen_item_in_tier = false;

    for pos in 0..(count as u32) {
        let mut text_buf = [0u16; 256];
        let mut mii = MENUITEMINFOW {
            cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_ID | MIIM_STRING | MIIM_SUBMENU,
            dwTypeData: windows::core::PWSTR(text_buf.as_mut_ptr()),
            cch: text_buf.len() as u32,
            ..Default::default()
        };
        if GetMenuItemInfoW(hmenu, pos, true, &mut mii).is_err() {
            continue;
        }
        if (mii.fType.0 & MFT_SEPARATOR.0) != 0 {
            if seen_item_in_tier {
                tier += 1;
                seen_item_in_tier = false;
            }
            continue;
        }
        let len = (mii.cch as usize).min(text_buf.len());
        let raw_title = String::from_utf16_lossy(&text_buf[..len])
            .trim()
            .to_string();
        if raw_title.is_empty() {
            continue;
        }
        let title = clean_menu_title(&raw_title);
        if title.is_empty() {
            continue;
        }
        let verb = if mii.wID >= id_first && mii.wID < 0x8000 {
            query_verb_w(menu_iface, (mii.wID - id_first) as usize)
        } else {
            None
        };
        let has_submenu = !mii.hSubMenu.is_invalid();
        seen_item_in_tier = true;
        rows.push(MenuRow {
            tier,
            title,
            raw_title,
            verb,
            has_submenu,
        });
    }
    rows
}

fn dump_scene_menu(scene: &str) {
    let target = match ensure_scene_target(scene) {
        Ok(p) => p,
        Err(err) => {
            println!(
                "{{\"scene\":\"{}\",\"items\":[],\"error\":\"{}\"}}",
                escape_json(scene),
                escape_json(&err)
            );
            return;
        }
    };

    // SAFETY: COM is initialized STA on this thread in `main()`, `CreatePopupMenu` is paired with
    // `DestroyMenu`, and all Win32 interface pointers are released via RAII drops.
    unsafe {
        let menu_iface: Result<IContextMenu, String> = if scene.eq_ignore_ascii_case("desktop") {
            SHGetDesktopFolder()
                .map_err(|e| format!("SHGetDesktopFolder: {e}"))
                .and_then(|folder| {
                    folder
                        .CreateViewObject::<IContextMenu>(HWND::default())
                        .map_err(|e| format!("CreateViewObject(IContextMenu): {e}"))
                })
        } else {
            let path_h = HSTRING::from(target.to_string_lossy().as_ref());
            SHCreateItemFromParsingName::<_, _, IShellItem>(&path_h, None)
                .map_err(|e| format!("SHCreateItemFromParsingName: {e}"))
                .and_then(|item| {
                    item.BindToHandler::<_, IContextMenu>(None, &BHID_SFUIObject)
                        .map_err(|e| format!("BindToHandler(BHID_SFUIObject): {e}"))
                })
        };

        let menu_iface = match menu_iface {
            Ok(m) => m,
            Err(err) => {
                println!(
                    "{{\"scene\":\"{}\",\"items\":[],\"error\":\"{}\"}}",
                    escape_json(scene),
                    escape_json(&err)
                );
                return;
            }
        };

        let Ok(hmenu) = CreatePopupMenu() else {
            println!(
                "{{\"scene\":\"{}\",\"items\":[],\"error\":\"CreatePopupMenu failed\"}}",
                escape_json(scene)
            );
            return;
        };

        const ID_FIRST: u32 = 1;
        let hr = menu_iface.QueryContextMenu(hmenu, 0, ID_FIRST, 0x7fff, CMF_NORMAL | CMF_EXPLORE);
        let rows = if hr.is_ok() {
            read_hmenu_rows(hmenu, &menu_iface, ID_FIRST)
        } else {
            Vec::new()
        };
        let _ = DestroyMenu(hmenu);

        let items_json: Vec<String> = rows
            .iter()
            .map(|r| {
                let verb_part = match r.verb.as_deref() {
                    Some(v) => format!("\"{}\"", escape_json(v)),
                    None => "null".to_string(),
                };
                format!(
                    "{{\"tier\":{},\"title\":\"{}\",\"raw_title\":\"{}\",\"verb\":{},\"has_submenu\":{}}}",
                    r.tier,
                    escape_json(&r.title),
                    escape_json(&r.raw_title),
                    verb_part,
                    r.has_submenu
                )
            })
            .collect();

        if hr.is_err() {
            println!(
                "{{\"scene\":\"{}\",\"items\":[],\"error\":\"QueryContextMenu: {:?}\"}}",
                escape_json(scene),
                hr
            );
        } else {
            println!(
                "{{\"scene\":\"{}\",\"items\":[{}]}}",
                escape_json(scene),
                items_json.join(",")
            );
        }
    }
}

fn probe_explorer_command(clsid: &GUID, target_path: &str, is_background: bool) {
    println!(
        "{}",
        probe_explorer_command_json(clsid, target_path, is_background)
    );
}

/// Returns `true` when this probe process is running with an elevated Administrator token.
///
/// Windows 11 per-user `PackagedCom` AppX `IExplorerCommand` classes only activate reliably at
/// standard user (Medium IL) matching `explorer.exe`, so `CoCreateInstance` failures under an
/// elevated token must be reported as `"unknown"` rather than `"hidden"`.
fn is_process_elevated() -> bool {
    // SAFETY: `OpenProcessToken` returns a valid handle on success, `GetTokenInformation` writes
    // into a properly sized `TOKEN_ELEVATION` struct, and `CloseHandle` always releases the token.
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elev as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

/// Queries Windows Explorer's live Desktop shell window (`SWC_DESKTOP`) as an `IUnknown` site
/// suitable for `IObjectWithSite::SetSite`, so Desktop-only `Directory\Background` extensions
/// (such as AMD / NVIDIA / Intel GPU control panels) accurately detect the Desktop context.
///
/// # Safety
/// Caller must have initialized COM on the current STA thread.
unsafe fn get_desktop_shell_site() -> Option<IUnknown> {
    let shell_windows: IShellWindows =
        CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).ok()?;
    let loc = VARIANT::from(CSIDL_DESKTOP as i32);
    let empty = VARIANT::default();
    let mut hwnd = 0i32;
    let disp = shell_windows
        .FindWindowSW(&loc, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)
        .ok()?;
    disp.cast::<IUnknown>().ok()
}

fn probe_explorer_command_json(clsid: &GUID, target_path: &str, is_background: bool) -> String {
    // SAFETY: Isolated probe process; COM is initialized STA on this thread and all
    // returned buffers are released before exit.
    unsafe {
        let elevated = is_process_elevated();
        let cmd: IExplorerCommand =
            match CoCreateInstance(clsid, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER) {
                Ok(c) => c,
                Err(err) => {
                    // Only treat `0x80073d5a` (APPMODEL_ERROR_PACKAGE_UNAVAILABLE) and `0x80040154`
                    // (REGDB_E_CLASSNOTREG) as `hidden` when running at standard user (Medium IL)
                    // matching Explorer. Under an elevated Admin token, Windows blocks per-user
                    // PackagedCom activation, so report `unknown` to avoid hiding valid AppX items.
                    let code = err.code().0 as u32;
                    let state = if !elevated && matches!(code, 0x8007_3d5a | 0x8004_0154) {
                        "hidden"
                    } else {
                        "unknown"
                    };
                    return format_probe_json(
                        state,
                        None,
                        &[],
                        &[],
                        &format!("CoCreateInstance failed (elevated={elevated}): {err}"),
                    );
                }
            };

        // Supply Explorer's genuine Desktop site via `IObjectWithSite::SetSite` on desktop
        // background probes so extensions that inspect `IShellBrowser` / `IFolderView` (e.g. GPU
        // control panels) evaluate identically to a real desktop right-click.
        let bound_site: Option<IObjectWithSite> = if is_background {
            if let (Ok(ow_site), Some(desktop_site)) =
                (cmd.cast::<IObjectWithSite>(), get_desktop_shell_site())
            {
                if ow_site.SetSite(&desktop_site).is_ok() {
                    Some(ow_site)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let path_h = HSTRING::from(target_path);
        let item: IShellItem = match SHCreateItemFromParsingName(&path_h, None) {
            Ok(it) => it,
            Err(err) => {
                return format_probe_json(
                    "unknown",
                    None,
                    &[],
                    &[],
                    &format!("SHCreateItemFromParsingName failed: {err}"),
                );
            }
        };
        let array: IShellItemArray = match SHCreateShellItemArrayFromShellItem(&item) {
            Ok(a) => a,
            Err(err) => {
                return format_probe_json(
                    "unknown",
                    None,
                    &[],
                    &[],
                    &format!("SHCreateShellItemArrayFromShellItem failed: {err}"),
                );
            }
        };

        let read_title = |sel: Option<&IShellItemArray>| -> Option<String> {
            cmd.GetTitle(sel).ok().and_then(|pwstr| {
                if pwstr.is_null() {
                    None
                } else {
                    let s = pwstr.to_string().ok().map(|raw| clean_menu_title(&raw));
                    CoTaskMemFree(Some(pwstr.as_ptr().cast()));
                    s.filter(|t| !t.is_empty())
                }
            })
        };

        // For Desktop background right-clicks, Windows Explorer passes:
        // 1. The Desktop filesystem folder item (`Some(&array)`) to `Directory\Background` apps
        //    such as Windows Terminal / Bandizip / VS Code;
        // 2. The virtual Desktop namespace root PIDL (`SHCreateItemFromIDList(&EMPTY_PIDL)`) to
        //    Desktop-only `Directory\Background` handlers such as AMD / NVIDIA / Intel GPU panels
        //    (which intentionally return `ECS_HIDDEN` for regular filesystem folder paths);
        // 3. `None` to `DesktopBackground` handlers that expect no selection array.
        let root_desktop_array: Option<IShellItemArray> = if is_background {
            let empty_pidl = ITEMIDLIST::default();
            SHCreateItemFromIDList::<IShellItem>(&raw const empty_pidl)
                .ok()
                .and_then(|root_item| SHCreateShellItemArrayFromShellItem(&root_item).ok())
        } else {
            None
        };

        let (state_res, best_sel_kind) = if is_background {
            match cmd.GetState(Some(&array), true) {
                Ok(flags) if (flags & ECS_HIDDEN.0 as u32) == 0 => (Ok(flags), 0u8),
                first => {
                    let root_try = root_desktop_array
                        .as_ref()
                        .map(|ra| cmd.GetState(Some(ra), true));
                    match root_try {
                        Some(Ok(flags)) if (flags & ECS_HIDDEN.0 as u32) == 0 => (Ok(flags), 1u8),
                        _ => match cmd.GetState(None, true) {
                            Ok(flags) if (flags & ECS_HIDDEN.0 as u32) == 0 => (Ok(flags), 2u8),
                            _ => (first, 0u8),
                        },
                    }
                }
            }
        } else {
            (cmd.GetState(Some(&array), true), 0u8)
        };

        let title = match best_sel_kind {
            1 => root_desktop_array
                .as_ref()
                .and_then(|ra| read_title(Some(ra)))
                .or_else(|| read_title(Some(&array)))
                .or_else(|| read_title(None)),
            2 => read_title(None).or_else(|| read_title(Some(&array))),
            _ if is_background => read_title(Some(&array)).or_else(|| read_title(None)),
            _ => read_title(Some(&array)),
        };
        let titles: Vec<String> = title.iter().cloned().collect();

        let result_json = match state_res {
            Ok(flags) => {
                if (flags & ECS_HIDDEN.0 as u32) != 0 {
                    format_probe_json(
                        "hidden",
                        title.as_deref(),
                        &titles,
                        &[],
                        &format!("ECS_HIDDEN ({flags})"),
                    )
                } else if (flags & ECS_DISABLED.0 as u32) != 0 {
                    format_probe_json(
                        "disabled",
                        title.as_deref(),
                        &titles,
                        &[],
                        &format!("ECS_DISABLED ({flags})"),
                    )
                } else {
                    format_probe_json(
                        "visible",
                        title.as_deref(),
                        &titles,
                        &[],
                        &format!("ECS_ENABLED ({flags})"),
                    )
                }
            }
            Err(err) => format_probe_json(
                "unknown",
                title.as_deref(),
                &titles,
                &[],
                &format!("GetState failed: {err}"),
            ),
        };
        if let Some(ow_site) = bound_site {
            let _ = ow_site.SetSite(None);
        }
        result_json
    }
}

fn probe_context_menu(clsid: &GUID, target_path: &str, is_background: bool) {
    println!(
        "{}",
        probe_context_menu_json(clsid, target_path, is_background)
    );
}

fn probe_context_menu_json(clsid: &GUID, target_path: &str, is_background: bool) -> String {
    // SAFETY: Isolated probe process; COM is initialized STA on this thread and all
    // allocated PIDLs/menus are freed before exit.
    unsafe {
        let ext: IShellExtInit = match CoCreateInstance(clsid, None, CLSCTX_INPROC_SERVER) {
            Ok(e) => e,
            Err(err) => {
                return format_probe_json(
                    "unknown",
                    None,
                    &[],
                    &[],
                    &format!("CoCreateInstance failed: {err}"),
                );
            }
        };

        let path_h = HSTRING::from(target_path);
        let init_res = if is_background {
            let pidl = ILCreateFromPathW(PCWSTR(path_h.as_ptr()));
            if pidl.is_null() {
                return format_probe_json(
                    "unknown",
                    None,
                    &[],
                    &[],
                    "ILCreateFromPathW returned null",
                );
            }
            let r = ext.Initialize(Some(pidl), None, None);
            ILFree(Some(pidl));
            r
        } else {
            let item: IShellItem = match SHCreateItemFromParsingName(&path_h, None) {
                Ok(it) => it,
                Err(err) => {
                    return format_probe_json(
                        "unknown",
                        None,
                        &[],
                        &[],
                        &format!("SHCreateItemFromParsingName failed: {err}"),
                    );
                }
            };
            let data_obj: IDataObject = match item.BindToHandler(None, &BHID_DataObject) {
                Ok(d) => d,
                Err(err) => {
                    return format_probe_json(
                        "unknown",
                        None,
                        &[],
                        &[],
                        &format!("BindToHandler(BHID_DataObject) failed: {err}"),
                    );
                }
            };
            ext.Initialize(None, Some(&data_obj), None)
        };

        if let Err(err) = init_res {
            return format_probe_json(
                "unknown",
                None,
                &[],
                &[],
                &format!("Initialize failed: {err}"),
            );
        }

        let menu_iface: IContextMenu = match ext.cast() {
            Ok(m) => m,
            Err(err) => {
                return format_probe_json(
                    "unknown",
                    None,
                    &[],
                    &[],
                    &format!("cast IContextMenu failed: {err}"),
                );
            }
        };

        let Ok(hmenu) = CreatePopupMenu() else {
            return format_probe_json("unknown", None, &[], &[], "CreatePopupMenu failed");
        };

        const ID_FIRST: u32 = 1;
        let hr = menu_iface.QueryContextMenu(hmenu, 0, ID_FIRST, 0x7fff, CMF_NORMAL | CMF_EXPLORE);
        let rows = if hr.is_ok() {
            read_hmenu_rows(hmenu, &menu_iface, ID_FIRST)
        } else {
            Vec::new()
        };
        let _ = DestroyMenu(hmenu);

        if hr.is_err() {
            format_probe_json(
                "unknown",
                None,
                &[],
                &[],
                &format!("QueryContextMenu failed: {hr:?}"),
            )
        } else if !rows.is_empty() {
            let titles: Vec<String> = rows.iter().map(|r| r.title.clone()).collect();
            let verbs: Vec<String> = rows.iter().filter_map(|r| r.verb.clone()).collect();
            let first = titles.first().map(String::as_str);
            format_probe_json(
                "visible",
                first,
                &titles,
                &verbs,
                &format!("items={}", rows.len()),
            )
        } else {
            format_probe_json("hidden", None, &[], &[], "items=0")
        }
    }
}

fn run_batch_scene(scene: &str, skip_menu_dump: bool) {
    if !skip_menu_dump {
        dump_scene_menu(scene);
        let _ = io::stdout().flush();
    }

    let is_background = scene.eq_ignore_ascii_case("desktop");
    let target = match ensure_scene_target(scene) {
        Ok(p) => p.to_string_lossy().to_string(),
        Err(_) => return,
    };

    let stdin = io::stdin();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((kind, clsid_raw)) = trimmed.split_once('\t') else {
            continue;
        };
        let clsid_clean = clsid_raw.trim();
        let Some(clsid) = parse_guid(clsid_clean) else {
            continue;
        };
        print!(
            "{{\"clsid\":\"{}\",\"kind\":\"{}\",\"result\":",
            escape_json(clsid_clean),
            escape_json(kind.trim())
        );
        let _ = io::stdout().flush();
        let json = match kind.trim() {
            "explorer" => probe_explorer_command_json(&clsid, &target, is_background),
            "context" => probe_context_menu_json(&clsid, &target, is_background),
            _ => format_probe_json("unknown", None, &[], &[], "unknown kind"),
        };
        println!("{json}}}");
        let _ = io::stdout().flush();
    }
}

/// Enumerates Windows's genuine recommended "Open with" handlers for each comma-separated
/// extension via `SHAssocEnumHandlers(ext, ASSOC_FILTER_RECOMMENDED)` and prints one JSON
/// line per extension.
///
/// # Safety
/// Caller must have initialized COM (`CoInitializeEx`) on the current STA thread; all returned
/// `PWSTR` allocations are freed with `CoTaskMemFree`.
unsafe fn dump_open_with_handlers(exts_csv: &str) {
    for raw_ext in exts_csv.split(',') {
        let clean = raw_ext.trim().trim_start_matches('.').to_ascii_lowercase();
        if clean.is_empty() {
            continue;
        }
        let ext = format!(".{clean}");
        let ext_h = HSTRING::from(&ext);
        let mut entries_json: Vec<String> = Vec::new();
        if let Ok(enumerator) =
            SHAssocEnumHandlers(PCWSTR(ext_h.as_ptr()), ASSOC_FILTER_RECOMMENDED)
        {
            for _ in 0..64 {
                let mut slots: [Option<IAssocHandler>; 1] = [None];
                let mut fetched = 0u32;
                let hr = enumerator.Next(&mut slots, Some(&mut fetched));
                if hr.is_err() || fetched == 0 {
                    break;
                }
                let Some(handler) = slots[0].take() else {
                    break;
                };
                let name = match handler.GetName() {
                    Ok(pw) if !pw.is_null() => {
                        let s = pw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pw.0 as *const _));
                        s
                    }
                    _ => String::new(),
                };
                let ui_name = match handler.GetUIName() {
                    Ok(pw) if !pw.is_null() => {
                        let s = pw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pw.0 as *const _));
                        s
                    }
                    _ => String::new(),
                };
                if name.trim().is_empty() && ui_name.trim().is_empty() {
                    continue;
                }
                let exe = if name.contains('!') {
                    name.trim().to_string()
                } else {
                    std::path::Path::new(name.trim())
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(name.trim())
                        .to_string()
                };
                entries_json.push(format!(
                    "{{\"name\":\"{}\",\"exe\":\"{}\",\"ui_name\":\"{}\"}}",
                    escape_json(name.trim()),
                    escape_json(&exe),
                    escape_json(ui_name.trim())
                ));
            }
        }
        println!(
            "{{\"ext\":\"{}\",\"handlers\":[{}]}}",
            escape_json(&ext),
            entries_json.join(",")
        );
    }
    let _ = io::stdout().flush();
}

fn main() {
    // SAFETY: `SetErrorMode` is a process-wide Win32 flag update that suppresses modal OS crash
    // dialogs inside this isolated probe helper process.
    unsafe {
        let _ = SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
    }

    let args: Vec<String> = env::args().collect();
    let mut dump_menu = false;
    let mut batch_scene = false;
    let mut skip_menu_dump = false;
    let mut notify_assoc = false;
    let mut open_with_exts = String::new();
    let mut kind = String::new();
    let mut clsid_str = String::new();
    let mut target_path = String::new();
    let mut scene = String::new();

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--dump-menu" => {
                dump_menu = true;
                i += 1;
            }
            "--skip-menu" => {
                skip_menu_dump = true;
                i += 1;
            }
            "--notify-assoc" => {
                notify_assoc = true;
                i += 1;
            }
            "--open-with" if i + 1 < args.len() => {
                open_with_exts = args[i + 1].clone();
                i += 2;
            }
            "--batch-scene" if i + 1 < args.len() => {
                batch_scene = true;
                scene = args[i + 1].clone();
                i += 2;
            }
            "--scene" if i + 1 < args.len() => {
                scene = args[i + 1].clone();
                i += 2;
            }
            "--kind" if i + 1 < args.len() => {
                kind = args[i + 1].clone();
                i += 2;
            }
            "--clsid" if i + 1 < args.len() => {
                clsid_str = args[i + 1].clone();
                i += 2;
            }
            "--path" if i + 1 < args.len() => {
                target_path = args[i + 1].clone();
                i += 2;
            }
            _ => {
                i += 1;
            }
        }
    }

    if notify_assoc {
        // SAFETY: `SHChangeNotify` with `SHCNE_ASSOCCHANGED | SHCNF_IDLIST` and null pointers
        // broadcasts a standard Explorer association-cache refresh with no pointer dereference.
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
        return;
    }

    // SAFETY: Balanced CoInitializeEx / CoUninitialize around COM probing.
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            emit_probe_json("unknown", None, &[], &[], "CoInitializeEx failed");
            return;
        }

        if !open_with_exts.trim().is_empty() {
            dump_open_with_handlers(&open_with_exts);
            CoUninitialize();
            return;
        }

        if batch_scene {
            let effective_scene = if scene.trim().is_empty() {
                "desktop"
            } else {
                scene.trim()
            };
            run_batch_scene(effective_scene, skip_menu_dump);
            CoUninitialize();
            return;
        }

        if dump_menu {
            let effective_scene = if scene.trim().is_empty() {
                "desktop"
            } else {
                scene.trim()
            };
            dump_scene_menu(effective_scene);
            CoUninitialize();
            return;
        }

        let Some(clsid) = parse_guid(&clsid_str) else {
            emit_probe_json("unknown", None, &[], &[], "invalid CLSID");
            CoUninitialize();
            return;
        };

        let is_background = scene.eq_ignore_ascii_case("desktop")
            || (scene.trim().is_empty() && !target_path.trim().is_empty());

        let effective_path = if !scene.trim().is_empty() {
            match ensure_scene_target(&scene) {
                Ok(p) => p.to_string_lossy().to_string(),
                Err(err) => {
                    emit_probe_json("unknown", None, &[], &[], &err);
                    CoUninitialize();
                    return;
                }
            }
        } else if !target_path.trim().is_empty() {
            target_path
        } else {
            emit_probe_json("unknown", None, &[], &[], "missing --scene or --path");
            CoUninitialize();
            return;
        };

        match kind.as_str() {
            "explorer" => probe_explorer_command(&clsid, &effective_path, is_background),
            "context" => probe_context_menu(&clsid, &effective_path, is_background),
            _ => emit_probe_json("unknown", None, &[], &[], "unknown --kind"),
        }
        CoUninitialize();
    }
}
