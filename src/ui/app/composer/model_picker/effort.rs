//! Discrete reasoning levels and their pointer interaction.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnimationExt, Context, MouseButton, MouseMoveEvent, Render, SharedString, SpringAnimation,
    SpringConfig, Window, div, prelude::*, relative, rgb,
};

use super::{AppPreview, effort_label};
use crate::{
    codex::Model,
    ui::design::{Colors, ui_size},
};

#[derive(Clone, Default)]
pub(super) struct Track(Rc<Cell<bool>>);

impl Track {
    pub(super) fn reset(&self) {
        self.0.set(false);
    }

    pub(super) fn view(
        &self,
        model: &Model,
        effort: Option<&str>,
        colors: Colors,
        cx: &mut Context<AppPreview>,
    ) -> impl IntoElement {
        let count = model.efforts.len();
        let target = model
            .efforts
            .iter()
            .position(|option| Some(option.as_str()) == effort)
            .map(|index| stop(index, count));
        let release = self.clone();
        let release_outside = self.clone();
        div()
            .id("effort-track")
            .relative()
            .h(ui_size(28.))
            .flex()
            .items_center()
            .on_mouse_up(MouseButton::Left, move |_, _, _| release.reset())
            .on_mouse_up_out(MouseButton::Left, move |_, _, _| release_outside.reset())
            .child(bar(colors.border).w_full())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .children((0..count).map(|_| {
                        div().flex_1().flex().justify_center().child(
                            div()
                                .size(ui_size(3.))
                                .rounded_full()
                                .bg(rgb(colors.secondary_text)),
                        )
                    })),
            )
            .when_some(target, |track, target| {
                track.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .h_full()
                        .child(bar(colors.focus).w_full())
                        .child(
                            div()
                                .absolute()
                                .right_0()
                                .top(ui_size(6.))
                                .mr(ui_size(-8.))
                                .size(ui_size(16.))
                                .rounded_full()
                                .bg(rgb(colors.action)),
                        )
                        .with_spring(
                            "reasoning-slider-thumb",
                            SpringAnimation::new(SpringConfig::new(1850., 86., 1.)).to(target),
                            |thumb, position| thumb.w(relative(position.clamp(0., 1.))),
                        ),
                )
            })
            .children(model.efforts.iter().enumerate().map(|(index, option)| {
                let selected = Some(option.as_str()) == effort;
                let model = model.id.clone();
                let effort = option.clone();
                let start = self.0.clone();
                let drag = start.clone();
                let name: SharedString = effort_label(option).into();
                let apply = move |this: &mut AppPreview, cx: &mut Context<AppPreview>| {
                    let choice = &mut this.model_picker.choice;
                    if choice.model.as_deref() != Some(&model)
                        || choice.effort.as_deref() != Some(&effort)
                    {
                        choice.model = Some(model.clone());
                        choice.effort = Some(effort.clone());
                        cx.notify();
                    }
                };
                let apply_drag = apply.clone();
                let apply_click = apply.clone();
                crate::ui::components::on_activate(
                    div()
                        .id(("effort-stop", index))
                        .role(gpui::Role::Button)
                        .aria_label(name.clone())
                        .when(selected, |stop| stop.aria_description("Selected"))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |style| style.bg(rgb(colors.hover)))
                        .flex_1()
                        .h_full()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                start.set(true);
                                apply(this, cx);
                            }),
                        )
                        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                            if drag.get() && event.pressed_button == Some(MouseButton::Left) {
                                apply_drag(this, cx);
                            }
                        }))
                        .tooltip(move |_, cx| {
                            cx.new(|_| Hint {
                                name: name.clone(),
                                colors,
                            })
                            .into()
                        }),
                    cx.listener(move |this, _, _, cx| apply_click(this, cx)),
                )
            }))
    }
}

fn bar(color: u32) -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .top(ui_size(11.))
        .h(ui_size(6.))
        .rounded_full()
        .bg(rgb(color))
}

fn stop(index: usize, count: usize) -> f32 {
    (index as f32 + 0.5) / count as f32
}

struct Hint {
    name: SharedString,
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
            .child(self.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effort_stops_are_centered_in_their_click_targets() {
        assert_eq!(stop(0, 1), 0.5);
        assert_eq!(stop(0, 4), 0.125);
        assert_eq!(stop(3, 4), 0.875);
    }
}
