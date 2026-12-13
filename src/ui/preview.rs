//! Local review surface for the proposed chat layout.

use crate::ui::design::ui_size;

use gpui::{Context, Div, Entity, FontWeight, KeyDownEvent, Render, Window, div, prelude::*, rgb};

use super::{
    chat_shell, chat_sidebar, components::on_activate, composer_controls::ComposerIcon,
    composer_input::ComposerInput, design::DARK,
};

const SAMPLE_TITLE: &str = "Review the v1 chat layout";

#[derive(Clone, Copy)]
enum TurnPreview {
    Ready,
    Running,
    Stopped,
}

pub(crate) struct ChatPreview {
    sample_selected: bool,
    sidebar_visible: bool,
    draft: Entity<ComposerInput>,
    submitted: Option<String>,
    turn: TurnPreview,
    scroll: gpui::ScrollHandle,
}

impl ChatPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            sample_selected: true,
            sidebar_visible: true,
            draft: cx.new(|cx| ComposerInput::new(DARK, cx)),
            submitted: None,
            turn: TurnPreview::Ready,
            scroll: gpui::ScrollHandle::new(),
        }
    }

    fn show_chat(&mut self, sample: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.sample_selected = sample;
        self.submitted = None;
        self.turn = TurnPreview::Ready;
        self.draft.update(cx, |draft, cx| draft.clear(window, cx));
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.turn, TurnPreview::Running) {
            return;
        }
        let draft = self.draft.read(cx).text.trim();
        if draft.is_empty() {
            return;
        }
        self.submitted = Some(draft.to_owned());
        self.turn = TurnPreview::Running;
        self.draft.update(cx, |draft, cx| draft.clear(window, cx));
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        chat_sidebar::frame(DARK)
            .child(on_activate(
                chat_sidebar::row(
                    "preview-new-chat",
                    "+  New chat",
                    !self.sample_selected,
                    true,
                    DARK,
                ),
                cx.listener(|this, _, window, cx| this.show_chat(false, window, cx)),
            ))
            .child(chat_sidebar::heading(DARK))
            .child(on_activate(
                chat_sidebar::row(
                    "preview-sample",
                    SAMPLE_TITLE,
                    self.sample_selected,
                    true,
                    DARK,
                ),
                cx.listener(|this, _, window, cx| this.show_chat(true, window, cx)),
            ))
    }

    fn transcript(&self) -> Div {
        let empty = !self.sample_selected && self.submitted.is_none();
        chat_shell::column().pt_8().pb_8()
            .font_weight(FontWeight::NORMAL)
            .flex().flex_col().gap_6().text_size(ui_size(14.)).line_height(ui_size(23.))
            .when(empty, |view| view.pt_12().child(
                div().id("preview-start-chat").role(gpui::Role::Heading).aria_label("Start a chat")
                    .text_center().text_size(ui_size(21.)).font_weight(FontWeight::SEMIBOLD).child("Start a chat"),
            ))
            .when(self.sample_selected, |view| view
                .child(Self::user_message("What should we verify in the first working version?"))
                .child(div().flex().flex_col().gap_3()
                    .child("Start with one complete chat. Open it, send a message, and watch the reply arrive. Then interrupt a second reply and check that the text already received stays visible.")
                    .child("Use the same long chat before and after the interface changes to compare scrolling and memory.")))
            .when_some(self.submitted.as_ref(), |view, text| view.child(Self::user_message(text.clone())))
            .when(!matches!(self.turn, TurnPreview::Ready), |view| view.child(
                {
                    let status = if matches!(self.turn, TurnPreview::Running) { "Working · simulated" } else { "Stopped" };
                    div().id("preview-turn-status").role(gpui::Role::Status).aria_label(status)
                        .mt_1().text_size(ui_size(12.)).text_color(rgb(DARK.secondary_text)).child(status)
                },
            ))
    }

    fn user_message(text: impl Into<gpui::SharedString>) -> Div {
        chat_shell::user_bubble(DARK).child(text.into())
    }

    fn composer(&self, cx: &mut Context<Self>) -> Div {
        let running = matches!(self.turn, TurnPreview::Running);
        chat_shell::composer_inset().child(
            chat_shell::composer_surface(DARK)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter"
                        && !event.keystroke.modifiers.shift
                        && this.draft.read(cx).can_submit_from(window)
                    {
                        this.send(window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(self.draft.clone())
                .child(
                    div().flex().justify_end().child(on_activate(
                        (if running {
                            ComposerIcon::Stop
                        } else {
                            ComposerIcon::Send
                        })
                        .button(DARK, true),
                        cx.listener(move |this, _, window, cx| {
                            if running {
                                this.turn = TurnPreview::Stopped;
                                cx.notify();
                            } else {
                                this.send(window, cx);
                            }
                        }),
                    )),
                ),
        )
    }
}

impl Render for ChatPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.weak_entity();
        div()
            .size_full()
            .flex()
            .flex_col()
            .font_family("Geist")
            .font_weight(super::design::CHROME_WEIGHT)
            .on_key_down(super::handle_tab)
            .text_color(rgb(DARK.text))
            .bg(rgb(DARK.chrome))
            .when(cfg!(windows), |view| {
                view.child(super::titlebar::bar(window, DARK))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(gpui::px(0.))
                    .when(self.sidebar_visible, |body| body.child(self.sidebar(cx)))
                    .child(
                        chat_shell::panel(DARK)
                            .child(chat_shell::header(
                                if self.sample_selected {
                                    SAMPLE_TITLE
                                } else {
                                    "New chat"
                                },
                                "Design preview",
                                chat_shell::sidebar_toggle(
                                    self.sidebar_visible,
                                    DARK,
                                    move |visible, _, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            this.sidebar_visible = visible;
                                            cx.notify();
                                        });
                                    },
                                ),
                                DARK,
                            ))
                            .child(
                                div()
                                    .id("preview-transcript")
                                    .flex_1()
                                    .min_h(ui_size(0.))
                                    .overflow_y_scroll()
                                    .track_scroll(&self.scroll)
                                    .px_6()
                                    .child(self.transcript()),
                            )
                            .child(self.composer(cx)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{EntityInputHandler, Focusable, TestAppContext};

    #[gpui::test]
    fn enter_does_not_submit_while_an_ime_composition_is_marked(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, cx| ChatPreview::new(cx));
        window
            .update(cx, |preview, window, cx| {
                preview.draft.update(cx, |input, cx| {
                    window.focus(&input.focus_handle(cx), cx);
                    input.replace_and_mark_text_in_range(None, "日本", Some(2..2), window, cx);
                });
            })
            .unwrap();
        cx.run_until_parked();
        cx.simulate_keystrokes(window.into(), "enter shift-enter");
        window
            .read_with(cx, |preview, cx| {
                assert!(preview.submitted.is_none());
                assert_eq!(preview.draft.read(cx).text, "日本");
            })
            .unwrap();
        window
            .update(cx, |preview, window, cx| {
                preview.draft.update(cx, |input, cx| {
                    input.replace_text_in_range(None, "日本語", window, cx);
                });
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "enter");
        window
            .read_with(cx, |preview, _| {
                assert_eq!(preview.submitted.as_deref(), Some("日本語"));
            })
            .unwrap();
    }
}
