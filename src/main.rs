//! Entry point for the **OpenShellMenu** native Windows 11 GPUI desktop application.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod app;
mod assets;

use app::OpenShellMenuApp;
use assets::EmbeddedAssets;
use gpui::{px, size, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions};

fn main() {
    // Run at standard user privileges (Medium IL, matching `explorer.exe`) so Windows 11
    // per-user `PackagedCom` AppX context-menu extensions can be probed accurately; any
    // HKLM operation triggers an on-demand single UAC prompt automatically.
    gpui_platform::application()
        .with_assets(EmbeddedAssets)
        .run(|cx| {
            let initial_bounds: Bounds<gpui::Pixels> =
                Bounds::centered(None, size(px(1240.0), px(780.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(initial_bounds)),
                titlebar: Some(TitlebarOptions {
                    title: None,
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..WindowOptions::default()
            };

            let open_task = cx.open_window(options, |_window, cx| cx.new(OpenShellMenuApp::new));
            cx.spawn(async move |_cx| {
                if let Err(err) = open_task.await {
                    eprintln!("Failed to open OpenShellMenu window: {err}");
                }
            })
            .detach();
        });
}
