#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

// Retain verified `codex` backend methods and Event payloads until Phase 2 wires them
// into `src/frontend/` after the legacy `src/ui/` cutover.
#[allow(dead_code)]
mod codex;
mod frontend;
#[cfg(windows)]
mod titlebar;
#[cfg(windows)]
mod tray;

use gpui::{
    App, AppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use gpui_platform::application;

fn main() {
    let mut show_design_gallery = false;
    let mut show_live = false;
    let mut show_preview = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--design-gallery" => show_design_gallery = true,
            "--live" | "--new-app" => show_live = true,
            "--preview" => show_preview = true,
            _ => {}
        }
    }
    application()
        .with_assets(frontend::FrontendAssets)
        .run(move |cx: &mut App| {
            if let Err(error) = frontend::register_fonts(cx) {
                eprintln!("Could not load frontend fonts: {error}");
                return;
            }
            let bounds = Bounds::centered(None, size(px(1240.0), px(860.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    appears_transparent: cfg!(windows),
                    ..Default::default()
                }),
                ..Default::default()
            };
            if show_design_gallery {
                cx.open_window(options, |window, cx| {
                    window.set_window_title("Open Codex · Design System (M1)");
                    quit_on_close(window, cx);
                    cx.new(|cx| frontend::gallery::DesignGallery::new(window, cx))
                })
                .detach_and_log_err(cx);
            } else if show_live && !show_preview {
                cx.open_window(options, |window, cx| {
                    window.set_window_title("Open Codex");
                    #[cfg(windows)]
                    titlebar::install(window, cx);
                    #[cfg(windows)]
                    if let Err(error) = tray::install(window) {
                        eprintln!(
                            "Could not register Open Codex in the notification area: {error}"
                        );
                    }
                    quit_on_close(window, cx);
                    cx.new(|cx| frontend::shell::AppShell::new_live(window, cx))
                })
                .detach_and_log_err(cx);
            } else {
                // Default launch uses the isolated preview shell until Phase 2 connects
                // all live codex app-server actions and events.
                cx.open_window(options, |window, cx| {
                    window.set_window_title("Open Codex · Frontend Preview");
                    #[cfg(windows)]
                    titlebar::install(window, cx);
                    quit_on_close(window, cx);
                    cx.new(|cx| frontend::shell::AppShell::new_preview(window, cx))
                })
                .detach_and_log_err(cx);
            }
            cx.activate(true);
        });
}

fn quit_on_close(window: &mut gpui::Window, cx: &mut App) {
    window.on_window_should_close(cx, |_, cx| {
        cx.defer(|cx| cx.quit());
        true
    });
}
