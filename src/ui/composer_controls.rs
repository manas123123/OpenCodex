//! Icon-only controls shared by the live and preview composers.

use gpui::{
    Bounds, Context, Div, PathBuilder, Render, Stateful, Window, canvas, div, fill, point,
    prelude::*, rgb, size,
};

use super::{
    components::{button, inactive_button},
    design::{Colors, ui_size},
};

#[derive(Clone, Copy)]
pub(super) enum ComposerIcon {
    Attach,
    Send,
    Stop,
}

impl ComposerIcon {
    pub(super) fn button(self, colors: Colors, enabled: bool) -> Stateful<Div> {
        let (id, label, primary, diameter) = match self {
            Self::Attach => ("attach-images", "Attach images", false, 27.),
            Self::Send => ("send", "Send", true, 29.),
            Self::Stop => (
                "stop",
                if enabled { "Stop" } else { "Stopping…" },
                true,
                29.,
            ),
        };
        let (control, ink) = if !enabled {
            (inactive_button("", colors).id(id), colors.secondary_text)
        } else {
            (
                button(id, "", colors, primary),
                if primary {
                    colors.action_text
                } else {
                    colors.text
                },
            )
        };
        control
            .role(gpui::Role::Button)
            .aria_label(label)
            .when(!enabled, |control| control.aria_description("Unavailable"))
            .size(ui_size(diameter))
            .px_0()
            .rounded(ui_size(7.))
            .child(self.glyph(ink))
            .tooltip(move |_, cx| cx.new(|_| Hint { label, colors }).into())
    }

    fn glyph(self, ink: u32) -> impl IntoElement {
        canvas(
            |bounds, _, _| bounds,
            move |bounds, _, window, _| {
                let center = bounds.center();
                let unit = bounds.size.width / 18.;
                if matches!(self, Self::Stop) {
                    let half = unit * 5.;
                    window.paint_quad(
                        fill(
                            Bounds::new(center - point(half, half), size(half * 2., half * 2.)),
                            rgb(ink),
                        )
                        .corner_radii(unit * 1.25),
                    );
                    return;
                }
                let at = |x, y| center + point(unit * x, unit * y);
                let mut path = PathBuilder::stroke(unit * 1.6);
                path.move_to(at(0., -6.));
                path.line_to(at(0., 6.));
                match self {
                    Self::Attach => {
                        path.move_to(at(-6., 0.));
                        path.line_to(at(6., 0.));
                    }
                    Self::Send => {
                        path.move_to(at(-5., -1.));
                        path.line_to(at(0., -6.));
                        path.line_to(at(5., -1.));
                    }
                    Self::Stop => unreachable!(),
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(ink));
                }
            },
        )
        .size(ui_size(18.))
    }
}

struct Hint {
    label: &'static str,
    colors: Colors,
}

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .text_size(ui_size(12.))
            .bg(rgb(self.colors.raised))
            .text_color(rgb(self.colors.text))
            .child(self.label)
    }
}
