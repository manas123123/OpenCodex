#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod codex;
mod frontend;
#[cfg(windows)]
mod tray;
mod ui;

use gpui::{
    App, AppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use gpui_platform::application;
use std::borrow::Cow;

fn main() {
    let mut show_gallery = false;
    let mut show_design_gallery = false;
    let mut show_new_app = false;
    let mut show_preview = false;
    let mut show_chat_preview = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--gallery" => show_gallery = true,
            "--design-gallery" => show_design_gallery = true,
            "--new-app" => show_new_app = true,
            "--preview" => show_preview = true,
            "--chat-preview" => show_chat_preview = true,
            _ => {}
        }
    }
    application()
        .with_assets(frontend::FrontendAssets)
        .run(move |cx: &mut App| {
            let fonts = vec![
                Cow::Borrowed(
                    include_bytes!("../assets/fonts/geist/Geist-Variable.ttf").as_slice(),
                ),
                Cow::Borrowed(
                    include_bytes!("../assets/fonts/geist/Geist-Italic[wght].ttf").as_slice(),
                ),
            ];
            if let Err(error) = cx.text_system().add_fonts(fonts) {
                eprintln!("Could not load UI fonts: {error}");
                return;
            }
            if let Err(error) = frontend::register_fonts(cx) {
                eprintln!("Could not load frontend fonts: {error}");
                return;
            }
            let bounds = Bounds::centered(None, size(px(1240.0), px(860.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    appears_transparent: cfg!(windows) && !show_gallery,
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
            } else if show_preview {
                cx.open_window(options, |window, cx| {
                    window.set_window_title("Open Codex · Frontend Preview");
                    #[cfg(windows)]
                    ui::titlebar::install(window, cx);
                    quit_on_close(window, cx);
                    cx.new(|cx| frontend::shell::AppShell::new_preview(window, cx))
                })
                .detach_and_log_err(cx);
            } else if show_new_app {
                cx.open_window(options, |window, cx| {
                    window.set_window_title("Open Codex");
                    #[cfg(windows)]
                    ui::titlebar::install(window, cx);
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
            } else if show_chat_preview {
                cx.open_window(options, |window, cx| {
                    window.set_window_title("OpenCodex · Chat design preview");
                    #[cfg(windows)]
                    ui::titlebar::install(window, cx);
                    quit_on_close(window, cx);
                    cx.new(ui::preview::ChatPreview::new)
                })
                .detach_and_log_err(cx);
            } else if show_gallery {
                cx.open_window(options, |window, cx| {
                    window.set_window_title("OpenCodex component gallery");
                    cx.new(|_| ui::gallery::Gallery::default())
                })
                .detach_and_log_err(cx);
            } else {
                cx.open_window(options, |window, cx| {
                    window.set_window_title("OpenCodex");
                    #[cfg(windows)]
                    ui::titlebar::install(window, cx);
                    #[cfg(windows)]
                    if let Err(error) = tray::install(window) {
                        eprintln!("Could not register OpenCodex in the notification area: {error}");
                    }
                    quit_on_close(window, cx);
                    cx.new(|cx| ui::app::AppPreview::new(window, cx))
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
