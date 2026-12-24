# Third-Party Notices

OpenShellMenu is a pure native Windows 11 context-menu manager with **no bundled third-party shell-hook DLLs or engines** (legacy Nilesoft Shell integration has been completely removed).

## Direct Rust Dependencies

### Main Application (`openshellmenu`)

| Crate | Version | License | Purpose |
| --- | --- | --- | --- |
| `gpui` / `gpui_platform` | `=0.3.0` | Apache-2.0 | Native GPU-accelerated desktop UI framework |
| `chrono` | `0.4` | MIT OR Apache-2.0 | Local/UTC backup timestamps and formatting |
| `serde` / `serde_json` | `1.0` | MIT OR Apache-2.0 | Configuration and snapshot serialization |
| `thiserror` | `2.0` | MIT OR Apache-2.0 | Structured error definitions |
| `winreg` | `0.55` | MIT | Safe Windows Registry access (`HKCU` / read-only `HKLM`) |
| `winres` *(build)* | `0.1` | MIT | Windows PE icon & version resource embedding |

### Isolated Shell Probe Helper (`osm-probe`)

| Crate | Version | License | Purpose |
| --- | --- | --- | --- |
| `windows` | `0.61.3` | MIT OR Apache-2.0 | Official Microsoft Win32 / COM / Shell API bindings |

## Icons

- Inline monochrome UI icons in `assets/` follow minimalist Lucide-style stroke geometry (MIT License).
- Application icons displayed inside the menu preview are extracted locally at runtime from the user's own installed Windows apps and are never redistributed in this repository.
