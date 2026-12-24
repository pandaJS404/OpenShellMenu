//! Embedded static assets implementing GPUI's `AssetSource`.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

/// Bundled icon assets compiled into the binary for zero-runtime-dependency startup.
pub struct EmbeddedAssets;

macro_rules! bundle_assets {
    ($($name:literal),* $(,)?) => {
        impl AssetSource for EmbeddedAssets {
            fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
                match path {
                    $(
                        $name | concat!("assets/", $name) => {
                            Ok(Some(Cow::Borrowed(include_bytes!(concat!("../assets/", $name)))))
                        }
                    )*
                    _ => Ok(None),
                }
            }

            fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
                if path.is_empty() || path == "assets" {
                    Ok(vec![
                        $(SharedString::from(concat!("assets/", $name)),)*
                    ])
                } else {
                    Ok(Vec::new())
                }
            }
        }
    };
}

bundle_assets!(
    "icon.svg",
    "icon.png",
    "win-min.svg",
    "win-max.svg",
    "win-close.svg",
    "ic-grid.svg",
    "ic-sort.svg",
    "ic-refresh.svg",
    "ic-undo.svg",
    "ic-plus-circle.svg",
    "ic-display.svg",
    "ic-palette.svg",
    "ic-terminal.svg",
    "ic-code.svg",
    "ic-archive.svg",
    "ic-folder.svg",
    "ic-edit.svg",
    "ic-image.svg",
    "ic-share.svg",
    "ic-chevron-right.svg",
    "ic-eye.svg",
    "ic-eye-off.svg",
    "ic-lock.svg",
    "ic-cut.svg",
    "ic-copy.svg",
    "ic-trash.svg",
    "ic-app.svg",
    "ic-more.svg",
    "ic-shield.svg",
    "ic-search.svg",
);
