//! Owns draft attachments and keeps submitted snapshots alive through the turn.

use std::collections::HashMap;

use gpui::{Context, Div, PathPromptOptions, div, prelude::*, rgb};

use super::AppPreview;
use crate::{
    codex::{ImageAttachment, MAX_IMAGE_BYTES},
    ui::{
        components::button,
        composer_controls::ComposerIcon,
        composer_input::PastedImages,
        design::{Colors, ui_size},
    },
};

const MAX_PER_DRAFT: usize = 4;
const MAX_STAGED_BYTES: usize = 4 * MAX_IMAGE_BYTES;

#[derive(Default)]
pub(in crate::ui::app) struct Attachments {
    drafts: HashMap<Option<String>, Vec<ImageAttachment>>,
    submitted: Vec<ImageAttachment>,
    pub loading: bool,
}

impl Attachments {
    pub fn draft(&self, chat: &Option<String>) -> &[ImageAttachment] {
        self.drafts.get(chat).map_or(&[], Vec::as_slice)
    }

    pub fn accepted(&mut self, chat: &Option<String>) -> bool {
        self.submitted = self.drafts.remove(chat).unwrap_or_default();
        !self.submitted.is_empty()
    }

    pub fn finished(&mut self) {
        self.submitted.clear();
    }

    fn budget(&self, chat: &Option<String>) -> (usize, usize) {
        let count = MAX_PER_DRAFT - self.draft(chat).len();
        let bytes = self
            .drafts
            .values()
            .flatten()
            .chain(&self.submitted)
            .map(ImageAttachment::len)
            .sum::<usize>();
        (count, MAX_STAGED_BYTES.saturating_sub(bytes))
    }
}

impl AppPreview {
    pub(in crate::ui::app) fn paste_images(
        &mut self,
        images: PastedImages,
        cx: &mut Context<Self>,
    ) {
        if let Some((chat, budget)) = self.begin_attach(cx) {
            let job = cx
                .background_executor()
                .spawn(async move { stage(images, budget) });
            cx.spawn(async move |this, cx| {
                let result = job.await;
                let _ = this.update(cx, |this, cx| this.finish_attach(chat, result, cx));
            })
            .detach();
        }
    }

    fn pick_images(&mut self, cx: &mut Context<Self>) {
        let Some((chat, budget)) = self.begin_attach(cx) else {
            return;
        };
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Choose images".into()),
        });
        let background = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => {
                    background
                        .spawn(async move { stage(PastedImages::Files(paths), budget) })
                        .await
                }
                Ok(Ok(None)) => Ok(Vec::new()),
                Ok(Err(error)) => Err(format!("Could not open image picker: {error}")),
                Err(_) => Err("Image picker closed".into()),
            };
            let _ = this.update(cx, |this, cx| this.finish_attach(chat, result, cx));
        })
        .detach();
    }

    fn begin_attach(&mut self, cx: &mut Context<Self>) -> Option<(Option<String>, (usize, usize))> {
        if self.turn.is_busy() || self.attachments.loading {
            return None;
        }
        let chat = self.selected_thread.clone();
        let budget = self.attachments.budget(&chat);
        if budget.0 == 0 || budget.1 == 0 {
            self.status = "Image attachment limit reached".into();
            cx.notify();
            return None;
        }
        self.attachments.loading = true;
        cx.notify();
        Some((chat, budget))
    }

    fn finish_attach(
        &mut self,
        chat: Option<String>,
        result: Result<Vec<ImageAttachment>, String>,
        cx: &mut Context<Self>,
    ) {
        self.attachments.loading = false;
        match result {
            Ok(images) if !images.is_empty() => self
                .attachments
                .drafts
                .entry(chat)
                .or_default()
                .extend(images),
            Ok(_) => {}
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    pub(super) fn attach_button(
        &self,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let enabled = !self.turn.is_busy() && !self.attachments.loading;
        ComposerIcon::Attach
            .button(colors, enabled)
            .when(enabled, |button| {
                button.on_click(cx.listener(|this, _, _, cx| this.pick_images(cx)))
            })
    }

    pub(super) fn attachment_chips(&self, colors: Colors, cx: &mut Context<Self>) -> Div {
        div().flex().flex_wrap().gap_2().children(
            self.attachments
                .draft(&self.selected_thread)
                .iter()
                .enumerate()
                .map(|(index, image)| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .rounded_md()
                        .bg(rgb(colors.chat_bubble))
                        .max_w(ui_size(220.))
                        .text_size(ui_size(12.))
                        .child(div().truncate().child(image.name().to_owned()))
                        .when(!self.turn.is_busy(), |chip| {
                            chip.child(
                                button(("remove-image", index), "×", colors, false)
                                    .size(ui_size(23.))
                                    .px_0()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.turn.is_busy()
                                            && let Some(images) = this
                                                .attachments
                                                .drafts
                                                .get_mut(&this.selected_thread)
                                            && index < images.len()
                                        {
                                            images.remove(index);
                                            if images.is_empty() {
                                                this.attachments
                                                    .drafts
                                                    .remove(&this.selected_thread);
                                            }
                                            cx.notify();
                                        }
                                    })),
                            )
                        })
                }),
        )
    }
}

fn stage(
    images: PastedImages,
    (count, mut budget): (usize, usize),
) -> Result<Vec<ImageAttachment>, String> {
    match images {
        PastedImages::Bitmap(image) => {
            ImageAttachment::from_bytes("Pasted image", &image.bytes, budget)
                .map(|image| vec![image])
        }
        PastedImages::Files(paths) => {
            if paths.len() > count {
                return Err("A draft can contain up to four images".into());
            }
            paths
                .into_iter()
                .map(|path| {
                    let attachment = ImageAttachment::from_file(&path, budget)?;
                    budget -= attachment.len();
                    Ok(attachment)
                })
                .collect()
        }
    }
}
