//! Owns draft attachments and keeps submitted snapshots alive through the turn.

use std::collections::HashMap;

use gpui::{Context, Div, PathPromptOptions, div, prelude::*, rgb};

use super::AppPreview;
use crate::ui::app::DraftTarget;
use crate::{
    codex::{ImageAttachment, MAX_IMAGE_BYTES},
    ui::{
        components::{button, on_activate},
        composer_controls::ComposerIcon,
        composer_input::PastedImages,
        design::{Colors, ui_size},
    },
};

const MAX_PER_DRAFT: usize = 4;
const MAX_STAGED_BYTES: usize = 4 * MAX_IMAGE_BYTES;

#[derive(Default)]
pub(in crate::ui::app) struct Attachments {
    drafts: HashMap<DraftTarget, Vec<ImageAttachment>>,
    submitted: Vec<ImageAttachment>,
    pub loading: bool,
}

impl Attachments {
    pub fn draft(&self, chat: &DraftTarget) -> &[ImageAttachment] {
        self.drafts.get(chat).map_or(&[], Vec::as_slice)
    }

    pub fn accepted(&mut self, chat: &DraftTarget) -> bool {
        self.submitted = self.drafts.remove(chat).unwrap_or_default();
        !self.submitted.is_empty()
    }

    pub fn finished(&mut self) {
        self.submitted.clear();
    }

    fn budget(&self, chat: &DraftTarget) -> (usize, usize) {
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

    fn begin_attach(&mut self, cx: &mut Context<Self>) -> Option<(DraftTarget, (usize, usize))> {
        if self.turn.is_busy() || self.attachments.loading {
            return None;
        }
        let chat = self.draft_target();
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
        chat: DraftTarget,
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
                on_activate(button, cx.listener(|this, _, _, cx| this.pick_images(cx)))
            })
    }

    pub(super) fn attachment_chips(&self, colors: Colors, cx: &mut Context<Self>) -> Div {
        div().flex().flex_wrap().gap_2().children(
            self.attachments
                .draft(&self.draft_target())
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
                        .child(on_activate(
                            button(("preview-image", index), "", colors, false)
                                .h(ui_size(24.))
                                .px_1()
                                .border_color(gpui::transparent_black())
                                .aria_label(format!("Preview {}", image.name()))
                                .child(div().truncate().child(image.name().to_owned())),
                            {
                                let image = image.clone();
                                cx.listener(move |this, _, _, cx| {
                                    this.show_attachment(image.clone(), cx)
                                })
                            },
                        ))
                        .when(!self.turn.is_busy(), |chip| {
                            chip.child(on_activate(
                                button(("remove-image", index), "×", colors, false)
                                    .aria_label(format!(
                                        "Remove image {}: {}",
                                        index + 1,
                                        image.name()
                                    ))
                                    .size(ui_size(23.))
                                    .px_0(),
                                cx.listener(move |this, _, _, cx| {
                                    let draft_target = this.draft_target();
                                    if !this.turn.is_busy()
                                        && let Some(images) =
                                            this.attachments.drafts.get_mut(&draft_target)
                                        && index < images.len()
                                    {
                                        images.remove(index);
                                        if images.is_empty() {
                                            this.attachments.drafts.remove(&draft_target);
                                        }
                                        cx.notify();
                                    }
                                }),
                            ))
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

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ClipboardItem, Focusable, Image, ImageFormat, TestAppContext};

    #[gpui::test]
    #[ignore = "run through the disposable provider in scripts/test-desktop-live.py"]
    fn mixed_prompt_reaches_loopback(cx: &mut TestAppContext) {
        // This fixture intentionally wakes GPUI from the real App Server worker.
        cx.background_executor.allow_parking();
        use gpui::EntityInputHandler;
        use std::{
            env, fs,
            path::PathBuf,
            time::{Duration, Instant},
        };

        let port: u16 = env::var("OPENCODEX_LOCAL_IMAGE_FIXTURE")
            .unwrap()
            .parse()
            .unwrap();
        let home = PathBuf::from(env::var_os("CODEX_HOME").unwrap());
        assert_eq!(
            home,
            PathBuf::from(env::var_os("OPENCODEX_WORKSPACE").unwrap())
        );
        let config = fs::read_to_string(home.join("config.toml")).unwrap();
        assert!(config.contains("model_provider = \"parity_loopback\""));
        assert!(config.contains(&format!("base_url = \"http://127.0.0.1:{port}/v1\"")));
        let image = fs::read(home.join("mixed-image.png")).unwrap();
        let window = cx.add_window(|window, cx| AppPreview::new(window, cx));
        let wait = |cx: &mut TestAppContext, condition: fn(&AppPreview) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(6);
            loop {
                cx.run_until_parked();
                if window.read_with(cx, |app, _| condition(app)).unwrap() {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "Loopback composer check timed out"
                );
                std::thread::sleep(Duration::from_millis(15));
            }
        };
        wait(cx, |app| app.connected);
        window
            .update(cx, |app, window, cx| {
                app.draft.update(cx, |input, cx| {
                    window.focus(&input.focus_handle(cx), cx);
                    input.replace_text_in_range(
                        None,
                        "OpenCodex fixture text plus image",
                        window,
                        cx,
                    );
                });
            })
            .unwrap();
        cx.run_until_parked();
        cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
            ImageFormat::Png,
            image,
        )));
        cx.simulate_keystrokes(window.into(), "ctrl-v");
        wait(cx, |app| {
            !app.attachments.loading
                && app
                    .attachments
                    .draft(&DraftTarget::New(app.project()))
                    .len()
                    == 1
        });
        cx.simulate_keystrokes(window.into(), "enter");
        wait(cx, |app| {
            app.selected_thread.is_some() && !app.turn.is_busy()
        });
        window
            .read_with(cx, |app, cx| {
                assert!(app.draft.read(cx).text.is_empty());
                assert!(app.attachments.draft(&app.draft_target()).is_empty());
            })
            .unwrap();
    }

    #[gpui::test]
    fn picker_and_paste_stage_images_for_the_current_draft(cx: &mut TestAppContext) {
        // Image snapshots are checked by signature. Decoding happens in the App Server.
        let png = b"\x89PNG\r\n\x1a\n";
        let fixture = tempfile::tempdir().unwrap();
        let file = fixture.path().join("fixture.png");
        std::fs::write(&file, png).unwrap();
        let window = cx.add_window(|window, cx| {
            AppPreview::with_client(window, crate::codex::Client::disconnected(), cx)
        });

        window.update(cx, |app, _, cx| app.pick_images(cx)).unwrap();
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|options| {
            assert!(options.files && options.multiple && !options.directories);
            None
        });
        cx.run_until_parked();
        window
            .read_with(cx, |app, _| {
                assert!(!app.attachments.loading);
                assert!(
                    app.attachments
                        .draft(&DraftTarget::New(app.project()))
                        .is_empty()
                );
            })
            .unwrap();

        window.update(cx, |app, _, cx| app.pick_images(cx)).unwrap();
        cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
        cx.run_until_parked();
        window
            .update(cx, |app, window, cx| {
                let draft = app.draft.read(cx);
                let focus = draft.focus_handle(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        cx.run_until_parked();
        cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
            ImageFormat::Png,
            png.to_vec(),
        )));
        cx.simulate_keystrokes(window.into(), "ctrl-v");
        window
            .read_with(cx, |app, cx| {
                let names: Vec<_> = app
                    .attachments
                    .draft(&DraftTarget::New(app.project()))
                    .iter()
                    .map(ImageAttachment::name)
                    .collect();
                assert_eq!(names, ["fixture.png", "Pasted image"]);
                assert!(!app.attachments.loading);
                assert!(app.draft.read(cx).text.is_empty());
            })
            .unwrap();

        window.update(cx, |app, _, cx| app.pick_images(cx)).unwrap();
        cx.simulate_path_prompt_response(|_| Some(vec![file; 3]));
        cx.run_until_parked();
        window
            .update(cx, |app, window, cx| {
                assert_eq!(
                    app.attachments
                        .draft(&DraftTarget::New(app.project()))
                        .len(),
                    2
                );
                assert!(app.status.contains("up to four images"));
                app.turn.begin(String::new());
                app.on_event(
                    crate::codex::Event::SendRejected("Fixture rejection".into()),
                    window,
                    cx,
                );
                assert!(!app.turn.is_busy());
                assert_eq!(
                    app.attachments
                        .draft(&DraftTarget::New(app.project()))
                        .len(),
                    2
                );
                assert!(app.status.contains("Fixture rejection"));
            })
            .unwrap();
    }
}
