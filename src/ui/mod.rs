pub(crate) mod app;
mod chat_shell;
mod chat_sidebar;
pub(crate) mod components;
mod composer_controls;
mod composer_input;
pub(crate) mod design;
pub(crate) mod gallery;
pub(crate) mod preview;
pub(crate) mod titlebar;

fn handle_tab(event: &gpui::KeyDownEvent, window: &mut gpui::Window, cx: &mut gpui::App) {
    let modifiers = event.keystroke.modifiers;
    if event.keystroke.key == "tab" && !modifiers.control && !modifiers.platform && !modifiers.alt {
        if modifiers.shift {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
        cx.stop_propagation();
    }
}
