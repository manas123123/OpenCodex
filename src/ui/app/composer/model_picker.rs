use std::collections::HashMap;

use gpui::{Context, Div, MouseButton, div, prelude::*, rgb};

use super::AppPreview;
use crate::{
    codex::{Model, ModelSettings},
    ui::{
        components::button,
        design::{Colors, ui_size},
    },
};

#[derive(Default)]
pub(in crate::ui::app) struct ModelPicker {
    pub catalog: Option<Result<Vec<Model>, String>>,
    pub workspace: Option<ModelSettings>,
    pub resolved: HashMap<String, ModelSettings>,
    pub choice: ModelSettings,
    pub open: bool,
}

impl ModelPicker {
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
        let model_id = self
            .choice
            .model
            .as_deref()
            .or_else(|| inherited.and_then(|settings| settings.model.as_deref()))
            .or_else(|| {
                (thread.is_none() && inherited.is_some())
                    .then(|| {
                        models
                            .iter()
                            .find(|model| model.is_default)
                            .map(|model| model.id.as_str())
                    })
                    .flatten()
            });
        let current = model_id.and_then(|id| models.iter().find(|model| model.id == id));
        let effort = self
            .choice
            .effort
            .as_deref()
            .or_else(|| inherited.and_then(|settings| settings.effort.as_deref()))
            .or_else(|| {
                (thread.is_none())
                    .then(|| current.map(|model| model.default_effort.as_str()))
                    .flatten()
            });
        let label = current
            .map(|model| model.name.as_str())
            .or(model_id)
            .unwrap_or("Model & effort");
        div()
            .relative()
            .min_w_0()
            .child(
                button("model-and-effort", "", colors, false)
                    .rounded_full()
                    .min_w_0()
                    .gap_2()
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
                        cx.listener({
                            let open = self.open;
                            move |this, _, _, cx| {
                                if enabled {
                                    this.model_picker.open = !open;
                                    cx.notify();
                                }
                            }
                        }),
                    ),
            )
            .when(self.open && enabled, |root| {
                root.child(self.panel(models, current, effort, colors, cx))
            })
    }

    fn panel(
        &self,
        models: &[Model],
        current: Option<&Model>,
        effort: Option<&str>,
        colors: Colors,
        cx: &mut Context<AppPreview>,
    ) -> impl IntoElement {
        div()
            .id("model-picker")
            .absolute()
            .bottom_full()
            .right_0()
            .mb_2()
            .w(ui_size(300.))
            .rounded_lg()
            .occlude()
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.raised))
            .p_2()
            .gap_2()
            .flex()
            .flex_col()
            .text_size(ui_size(12.))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.model_picker.open = false;
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().px_2().child("Model"))
                    .when(self.choice.model.is_some(), |header| {
                        header.child(
                            button("inherit-model", "Use chat settings", colors, false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.model_picker.choice = Default::default();
                                    cx.notify();
                                }),
                            ),
                        )
                    }),
            )
            .child(
                div()
                    .id("model-options")
                    .max_h(ui_size(200.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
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
                        let choice = ModelSettings {
                            model: Some(model.id.clone()),
                            effort: model
                                .efforts
                                .contains(&model.default_effort)
                                .then(|| model.default_effort.clone()),
                        };
                        let selected = current.is_some_and(|active| active.id == model.id);
                        button(("choose-model", index), "", colors, selected)
                            .justify_start()
                            .child(model.name.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.model_picker.choice = choice.clone();
                                cx.notify();
                            }))
                    })),
            )
            .when_some(
                current.filter(|model| !model.efforts.is_empty()),
                |panel, model| {
                    panel.child(div().px_2().child("Reasoning effort")).child(
                        div().flex().flex_wrap().gap_1().children(
                            model.efforts.iter().enumerate().map(|(index, option)| {
                                let choice = ModelSettings {
                                    model: Some(model.id.clone()),
                                    effort: Some(option.clone()),
                                };
                                button(("choose-effort", index), "", colors, effort == Some(option))
                                    .px_2()
                                    .rounded_full()
                                    .child(effort_label(option))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.model_picker.choice = choice.clone();
                                        this.model_picker.open = false;
                                        cx.notify();
                                    }))
                            }),
                        ),
                    )
                },
            )
    }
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
