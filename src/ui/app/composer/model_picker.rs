use std::{collections::HashMap, time::Duration};

use gpui::{
    Animation, AnimationExt, Context, Div, FontWeight, MouseButton, SharedString, Stateful,
    deferred, div, ease_out_quint, prelude::*, rgb,
};

use super::AppPreview;
use crate::{
    codex::{Model, ModelSettings},
    ui::{
        components::on_activate,
        design::{Colors, ui_size},
    },
};

mod effort;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Effort,
    Models,
}

#[derive(Default)]
pub(in crate::ui::app) struct ModelPicker {
    pub catalog: Option<Result<Vec<Model>, String>>,
    pub workspace: Option<ModelSettings>,
    pub resolved: HashMap<String, ModelSettings>,
    pub choice: ModelSettings,
    page: Option<Page>,
    transition: usize,
    track: effort::Track,
}

impl ModelPicker {
    pub fn dismiss(&mut self) -> bool {
        self.track.reset();
        self.page.take().is_some()
    }

    fn show(&mut self, page: Page) {
        self.track.reset();
        self.page = Some(page);
        self.transition = self.transition.wrapping_add(1);
    }

    fn toggle(&mut self, was_open: bool, entry: Page) {
        if was_open {
            self.dismiss();
        } else {
            self.show(entry);
        }
    }

    pub fn view(
        &self,
        thread: Option<&str>,
        enabled: bool,
        colors: Colors,
        cx: &mut Context<AppPreview>,
    ) -> Div {
        let models = self
            .catalog
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .map_or(&[][..], Vec::as_slice);
        let inherited = match thread {
            Some(id) => self.resolved.get(id),
            None => self.workspace.as_ref(),
        };
        let workspace_default = if thread.is_none() && inherited.is_some() {
            models.iter().find(|model| model.is_default)
        } else {
            None
        };
        let model_id = self
            .choice
            .model
            .as_deref()
            .or_else(|| inherited.and_then(|settings| settings.model.as_deref()))
            .or_else(|| workspace_default.map(|model| model.id.as_str()));
        let current = model_id.and_then(|id| models.iter().find(|model| model.id == id));
        let effort = if self.choice.model.is_some() {
            self.choice.effort.as_deref()
        } else {
            inherited
                .and_then(|settings| settings.effort.as_deref())
                .or_else(|| {
                    thread
                        .is_none()
                        .then_some(current)
                        .flatten()
                        .map(|model| model.default_effort.as_str())
                })
        };
        let label = current
            .map(|model| model.name.as_str())
            .or(model_id)
            .unwrap_or("Model & effort");
        let page = self.page.filter(|_| enabled);
        let entry = if model_id.is_some() {
            Page::Effort
        } else {
            Page::Models
        };
        let picker = cx.weak_entity();
        div()
            .relative()
            .min_w_0()
            .child(
                div()
                    .id("model-and-effort")
                    .role(gpui::Role::Button)
                    .aria_label("Model and effort")
                    .aria_description(match effort {
                        Some(effort) => format!("{label}, {}", effort_label(effort)),
                        None => label.to_owned(),
                    })
                    .aria_toggled(if page.is_some() {
                        gpui::accesskit::Toggled::True
                    } else {
                        gpui::accesskit::Toggled::False
                    })
                    .h(ui_size(27.))
                    .px_3()
                    .min_w_0()
                    .gap_1()
                    .flex()
                    .items_center()
                    .rounded(ui_size(6.))
                    .text_size(ui_size(12.))
                    .when(enabled, |control| {
                        control
                            .focusable()
                            .tab_stop(true)
                            .cursor_pointer()
                            .hover(move |style| style.bg(rgb(colors.hover)))
                            .focus_visible(move |style| style.bg(rgb(colors.hover)))
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                let _ = picker.update(cx, |this, cx| {
                                    this.model_picker.toggle(page.is_some(), entry);
                                    cx.notify();
                                });
                            })
                            .on_key_down(cx.listener(
                                move |this, event: &gpui::KeyDownEvent, _, cx| {
                                    if matches!(event.keystroke.key.as_str(), "enter" | "space")
                                        && !event.keystroke.modifiers.modified()
                                        && !event.is_held
                                    {
                                        this.model_picker.toggle(page.is_some(), entry);
                                        cx.stop_propagation();
                                        cx.notify();
                                    }
                                },
                            ))
                    })
                    .when(page.is_some(), |control| control.bg(rgb(colors.hover)))
                    .child(div().truncate().child(label.to_owned()))
                    .when_some(effort, |control, effort| {
                        control.child(
                            div()
                                .flex_shrink_0()
                                .text_color(rgb(colors.secondary_text))
                                .child(effort_label(effort)),
                        )
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if enabled {
                                this.model_picker.toggle(page.is_some(), entry);
                                cx.notify();
                            }
                        }),
                    ),
            )
            .when_some(page, |root, page| {
                let panel = match page {
                    Page::Effort => self.effort_panel(label, current, effort, colors, cx),
                    Page::Models => self.model_panel(models, current, colors, cx),
                };
                root.child(deferred(
                    panel
                        .id("model-picker")
                        .role(gpui::Role::Group)
                        .aria_label(match page {
                            Page::Effort => "Reasoning effort",
                            Page::Models => "Select model",
                        })
                        .absolute()
                        .bottom_full()
                        .right_0()
                        .w(ui_size(278.))
                        .rounded(ui_size(9.))
                        .occlude()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(rgb(colors.chat_bubble))
                        .text_size(ui_size(13.))
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            if this.model_picker.dismiss() {
                                cx.notify();
                            }
                        }))
                        .with_animation(
                            ("model-picker-page", self.transition),
                            transition(),
                            |panel, progress| panel.mb(ui_size(4. + 5. * progress)),
                        ),
                ))
            })
    }

    fn effort_panel(
        &self,
        label: &str,
        model: Option<&Model>,
        effort: Option<&str>,
        colors: Colors,
        cx: &mut Context<AppPreview>,
    ) -> Div {
        div()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_color(rgb(colors.secondary_text))
                            .child("Reasoning effort"),
                    )
                    .children(effort.map(|effort| {
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors.focus))
                            .child(effort_label(effort))
                    })),
            )
            .child(on_activate(
                row(
                    "picker-model",
                    SharedString::from(label.to_owned()),
                    "›",
                    colors,
                )
                .aria_label("Select model"),
                cx.listener(|this, _, _, cx| {
                    this.model_picker.show(Page::Models);
                    cx.notify();
                }),
            ))
            .when_some(
                model.filter(|model| !model.efforts.is_empty()),
                |panel, model| panel.child(self.track.view(model, effort, colors, cx)),
            )
    }

    fn model_panel(
        &self,
        models: &[Model],
        current: Option<&Model>,
        colors: Colors,
        cx: &mut Context<AppPreview>,
    ) -> Div {
        let use_settings = self.choice.model.is_none();
        div()
            .p_1()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(on_activate(
                        row("picker-back", "‹".into(), "", colors),
                        cx.listener(|this, _, _, cx| {
                            this.model_picker.show(Page::Effort);
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .text_color(rgb(colors.secondary_text))
                            .child("Select model"),
                    ),
            )
            .child(
                div()
                    .id("model-options")
                    .max_h(ui_size(260.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .child(on_activate(
                        row(
                            "inherit-model",
                            "Use chat settings".into(),
                            if use_settings { "✓" } else { "" },
                            colors,
                        ),
                        cx.listener(|this, _, _, cx| {
                            this.model_picker.choice = Default::default();
                            this.model_picker.show(Page::Effort);
                            cx.notify();
                        }),
                    ))
                    .when(models.is_empty(), |list| {
                        let label = match &self.catalog {
                            None => "Loading models…",
                            Some(Err(_)) => "Models unavailable",
                            Some(Ok(_)) => "No models available",
                        };
                        list.child(
                            div()
                                .p_2()
                                .text_color(rgb(colors.secondary_text))
                                .child(label),
                        )
                    })
                    .children(models.iter().enumerate().map(|(index, model)| {
                        let selected = current.is_some_and(|active| active.id == model.id);
                        let choice = ModelSettings {
                            model: Some(model.id.clone()),
                            effort: model
                                .efforts
                                .contains(&model.default_effort)
                                .then(|| model.default_effort.clone()),
                        };
                        on_activate(
                            row(
                                ("choose-model", index),
                                model.name.clone().into(),
                                if selected && !use_settings { "✓" } else { "" },
                                colors,
                            ),
                            cx.listener(move |this, _, _, cx| {
                                if !selected || use_settings {
                                    this.model_picker.choice = choice.clone();
                                }
                                this.model_picker.show(Page::Effort);
                                cx.notify();
                            }),
                        )
                    })),
            )
    }
}

fn row(
    id: impl Into<gpui::ElementId>,
    text: SharedString,
    trailing: &'static str,
    colors: Colors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(if text == "‹" {
            "Back to reasoning effort".into()
        } else {
            text.clone()
        })
        .when(trailing == "✓", |row| row.aria_description("Selected"))
        .focusable()
        .tab_stop(true)
        .focus_visible(move |style| style.bg(rgb(colors.hover)).text_color(rgb(colors.focus)))
        .flex_shrink_0()
        .min_h(ui_size(30.))
        .px_2()
        .gap_2()
        .flex()
        .items_center()
        .justify_between()
        .rounded_md()
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(colors.hover)))
        .active(move |style| style.bg(rgb(colors.selected)))
        .child(div().truncate().child(text))
        .child(
            div()
                .flex_shrink_0()
                .text_color(rgb(colors.focus))
                .child(trailing),
        )
}

fn transition() -> Animation {
    Animation::new(Duration::from_millis(145)).with_easing(ease_out_quint())
}

fn effort_label(effort: &str) -> String {
    match effort {
        "xhigh" => "Extra high".into(),
        other => {
            let mut chars = other.chars();
            chars
                .next()
                .into_iter()
                .flat_map(char::to_uppercase)
                .chain(chars)
                .collect()
        }
    }
}
