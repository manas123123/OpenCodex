//! Local review surface for the proposed chat layout.

use gpui::{
    Context, Div, Entity, FontWeight, KeyDownEvent, Render, Window, div, prelude::*, px, rgb,
};

use super::{
    components::button,
    composer_input::ComposerInput,
    design::{Colors, DARK},
};

const PALETTE: Colors = Colors {
    chrome: 0x16191F,
    raised: 0x2C2D2F,
    border: 0x393A3E,
    hover: 0x212328,
    selected: 0x282A2F,
    ..DARK
};
const CHAT_WIDTH: f32 = 736.;
const PANEL_RADIUS: f32 = 12.;
const COMPOSER_RADIUS: f32 = 22.;
const SAMPLE_TITLE: &str = "Review the v1 chat layout";

#[derive(Clone, Copy)]
enum TurnPreview {
    Ready,
    Running,
    Stopped,
}

pub(crate) struct ChatPreview {
    sample_selected: bool,
    draft: Entity<ComposerInput>,
    submitted: Option<String>,
    turn: TurnPreview,
    scroll: gpui::ScrollHandle,
}

impl ChatPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            sample_selected: true,
            draft: cx.new(|cx| ComposerInput::new(PALETTE, cx)),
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
        div()
            .w(px(256.))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(PALETTE.chrome))
            .px_4()
            .pt_6()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .px_2()
                    .pb_2()
                    .text_size(px(19.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("OpenCodex"),
            )
            .child(
                div()
                    .id("preview-new-chat")
                    .px_2()
                    .py_2()
                    .rounded(px(9.))
                    .text_size(px(13.))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(PALETTE.hover)))
                    .child("+  New chat")
                    .on_click(cx.listener(|this, _, window, cx| this.show_chat(false, window, cx))),
            )
            .child(
                div()
                    .px_2()
                    .pt_4()
                    .text_size(px(11.))
                    .text_color(rgb(PALETTE.secondary_text))
                    .child("Chats"),
            )
            .child(
                div()
                    .id("preview-sample")
                    .px_2()
                    .py_2()
                    .rounded(px(9.))
                    .text_size(px(13.))
                    .when(self.sample_selected, |row| row.bg(rgb(PALETTE.selected)))
                    .hover(|style| style.bg(rgb(PALETTE.hover)))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.show_chat(true, window, cx)))
                    .child(SAMPLE_TITLE),
            )
    }

    fn transcript(&self) -> Div {
        let empty = !self.sample_selected && self.submitted.is_none();
        div().w_full().max_w(px(CHAT_WIDTH)).mx_auto().pt_8().pb_8()
            .flex().flex_col().gap_6().text_size(px(14.)).line_height(px(23.))
            .when(empty, |view| view.pt_12().child(
                div().text_center().text_size(px(21.)).font_weight(FontWeight::SEMIBOLD).child("Start a chat"),
            ))
            .when(self.sample_selected, |view| view
                .child(Self::user_message("What should we verify in the first working version?"))
                .child(div().flex().flex_col().gap_3()
                    .child("Start with one complete chat. Open it, send a message, and watch the reply arrive. Then interrupt a second reply and check that the text already received stays visible.")
                    .child("Use the same long chat before and after the interface changes to compare scrolling and memory.")))
            .when_some(self.submitted.as_ref(), |view, text| view.child(Self::user_message(text.clone())))
            .when(!matches!(self.turn, TurnPreview::Ready), |view| view.child(
                div().mt_1().text_size(px(12.)).text_color(rgb(PALETTE.secondary_text))
                    .child(if matches!(self.turn, TurnPreview::Running) { "Working · simulated" } else { "Stopped" }),
            ))
    }

    fn user_message(text: impl Into<gpui::SharedString>) -> Div {
        div()
            .ml_auto()
            .max_w(px(520.))
            .min_w_0()
            .rounded(px(18.))
            .px_4()
            .py_3()
            .bg(rgb(PALETTE.chat_bubble))
            .child(text.into())
    }

    fn composer(&self, cx: &mut Context<Self>) -> Div {
        let running = matches!(self.turn, TurnPreview::Running);
        div().flex_shrink_0().w_full().px_6().pb_4().pt_2().child(
            div()
                .w_full()
                .max_w(px(CHAT_WIDTH))
                .mx_auto()
                .rounded(px(COMPOSER_RADIUS))
                .min_h(px(94.))
                .border_1()
                .border_color(rgb(PALETTE.border))
                .bg(rgb(PALETTE.raised))
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .justify_between()
                .gap_3()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" && !event.keystroke.modifiers.shift {
                        this.send(window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(self.draft.clone())
                .child(
                    div().flex().justify_end().child(
                        button(
                            "preview-turn-control",
                            if running { "Stop" } else { "Send" },
                            PALETTE,
                            true,
                        )
                        .rounded_full()
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                if running {
                                    this.turn = TurnPreview::Stopped;
                                    cx.notify();
                                } else {
                                    this.send(window, cx);
                                }
                            },
                        )),
                    ),
                ),
        )
    }
}

impl Render for ChatPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .font_family("Inter")
            .text_color(rgb(PALETTE.text))
            .bg(rgb(PALETTE.chrome))
            .child(self.sidebar(cx))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .my_2()
                    .mr_2()
                    .rounded(px(PANEL_RADIUS))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(PALETTE.hover))
                    .flex()
                    .flex_col()
                    .bg(rgb(PALETTE.content))
                    .child(
                        div()
                            .flex_shrink_0()
                            .px_6()
                            .h(px(54.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(if self.sample_selected {
                                        SAMPLE_TITLE
                                    } else {
                                        "New chat"
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(PALETTE.secondary_text))
                                    .child("Design preview"),
                            ),
                    )
                    .child(
                        div()
                            .id("preview-transcript")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .px_6()
                            .child(self.transcript()),
                    )
                    .child(self.composer(cx)),
            )
    }
}
