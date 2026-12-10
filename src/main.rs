mod design;
mod gallery;

use gpui::{App, AppContext, Bounds, TaskExt, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;
use std::borrow::Cow;

fn main() {
    application().run(|cx: &mut App| {
        let fonts = vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/inter/Inter.ttf").as_slice()),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/ioskeley/IoskeleyMono-Regular.ttf").as_slice(),
            ),
        ];
        if let Err(error) = cx.text_system().add_fonts(fonts) {
            eprintln!("Could not load gallery fonts: {error}");
            return;
        }
        let bounds = Bounds::centered(None, size(px(1120.0), px(860.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| gallery::Gallery::default()),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
