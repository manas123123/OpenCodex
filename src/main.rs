mod ui;

use gpui::{App, AppContext, Bounds, TaskExt, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;
use std::borrow::Cow;

fn main() {
    let show_gallery = std::env::args().any(|arg| arg == "--gallery");
    application().run(move |cx: &mut App| {
        let fonts = vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/inter/Inter.ttf").as_slice()),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/ioskeley/IoskeleyMono-Regular.ttf").as_slice(),
            ),
        ];
        if let Err(error) = cx.text_system().add_fonts(fonts) {
            eprintln!("Could not load UI fonts: {error}");
            return;
        }
        let bounds = Bounds::centered(None, size(px(1240.0), px(860.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        if show_gallery {
            cx.open_window(options, |window, cx| {
                window.set_window_title("OpenCodex component gallery");
                cx.new(|_| ui::gallery::Gallery::default())
            })
            .detach_and_log_err(cx);
        } else {
            cx.open_window(options, |window, cx| {
                window.set_window_title("OpenCodex UI preview");
                cx.new(|_| ui::app::AppPreview::default())
            })
            .detach_and_log_err(cx);
        }
        cx.activate(true);
    });
}
