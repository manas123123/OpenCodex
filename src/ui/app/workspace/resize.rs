use gpui::{
    Context, Div, KeyDownEvent, MouseButton, MouseMoveEvent, Pixels, Stateful, Window, div,
    prelude::*, rgb,
};

use crate::ui::design::{Colors, ui_size};

use super::AppPreview;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::ui::app) enum Edge {
    Navigation,
    Usage,
    Terminal,
}

pub(super) struct Resize {
    edge: Edge,
    start: gpui::Point<Pixels>,
    original: u16,
}

impl Edge {
    fn name(self) -> &'static str {
        match self {
            Self::Navigation => "Resize project sidebar",
            Self::Usage => "Resize usage sidebar",
            Self::Terminal => "Resize terminal",
        }
    }

    fn bounds(self) -> (u16, u16) {
        match self {
            Self::Navigation => (204, 332),
            Self::Usage => (228, 336),
            Self::Terminal => (206, 480),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Navigation => "resize-navigation",
            Self::Usage => "resize-usage",
            Self::Terminal => "resize-terminal",
        }
    }

    fn value(self, this: &mut AppPreview) -> &mut u16 {
        match self {
            Self::Navigation => &mut this.preferences.left_width,
            Self::Usage => &mut this.preferences.right_width,
            Self::Terminal => &mut this.preferences.panel_height,
        }
    }
}

impl AppPreview {
    pub(in crate::ui::app) fn splitter(
        &self,
        edge: Edge,
        cx: &mut Context<Self>,
        colors: Colors,
    ) -> Stateful<Div> {
        let vertical = edge == Edge::Terminal;
        div()
            .id(edge.id())
            .aria_label(edge.name())
            .tab_stop(true)
            .focusable()
            .bg(rgb(colors.chrome))
            .hover(move |style| style.bg(rgb(colors.focus)))
            .focus_visible(move |style| style.bg(rgb(colors.focus)))
            .flex_none()
            .when(vertical, |handle| {
                handle
                    .w_full()
                    .h(ui_size(4.))
                    .cursor(gpui::CursorStyle::ResizeUpDown)
            })
            .when(!vertical, |handle| {
                handle
                    .h_full()
                    .w(ui_size(4.))
                    .cursor(gpui::CursorStyle::ResizeLeftRight)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    let original = *edge.value(this);
                    this.workspace.resize = Some(Resize {
                        edge,
                        start: event.position,
                        original,
                    });
                    cx.stop_propagation();
                }),
            )
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let step = match (edge, event.keystroke.key.as_str()) {
                    (Edge::Navigation, "left")
                    | (Edge::Usage, "right")
                    | (Edge::Terminal, "down") => -10,
                    (Edge::Navigation, "right")
                    | (Edge::Usage, "left")
                    | (Edge::Terminal, "up") => 10,
                    _ => return,
                };
                let original = *edge.value(this);
                if this.resize_to(edge, original.saturating_add_signed(step), cx) {
                    this.save_preferences(cx);
                }
                cx.stop_propagation();
            }))
    }

    fn resize_to(&mut self, edge: Edge, value: u16, cx: &mut Context<Self>) -> bool {
        let (min, max) = edge.bounds();
        let value = value.clamp(min, max);
        let current = edge.value(self);
        if *current == value {
            return false;
        }
        *current = value;
        if edge != Edge::Terminal {
            self.transcript.remeasure();
        }
        cx.notify();
        true
    }

    pub(in crate::ui::app) fn drag_splitter(
        &mut self,
        event: &MouseMoveEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(resize) = &self.workspace.resize else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.finish_resize(cx);
            return;
        }
        let delta = event.position - resize.start;
        let movement = match resize.edge {
            Edge::Navigation => delta.x,
            Edge::Usage => -delta.x,
            Edge::Terminal => -delta.y,
        };
        let scale = window.rem_size() / gpui::px(crate::ui::design::BASE_REM);
        self.resize_to(
            resize.edge,
            resize
                .original
                .saturating_add_signed((f32::from(movement) / scale).round() as i16),
            cx,
        );
    }

    pub(in crate::ui::app) fn finish_resize(&mut self, cx: &mut Context<Self>) {
        if self.workspace.resize.take().is_some() {
            self.save_preferences(cx);
        }
    }
}
