mod rail;

use std::time::{Duration, Instant};

use gpui::{
    Bounds, Context, Div, FollowMode, ListOffset, ListState, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Render, Stateful, Window, canvas, div, fill, point, prelude::*, px,
    rgb, size,
};

use super::AppPreview;
use crate::ui::design::{Colors, ui_size};

const JUMP_TIME: Duration = Duration::from_millis(330);
const MAX_MARKERS: usize = 64;

struct Jump {
    started: Instant,
    origin: ListOffset,
    pixel_origin: Pixels,
    target: Option<usize>,
}

#[derive(Default)]
pub(super) struct Navigation {
    jump: Option<Jump>,
    rail: rail::Motion,
    thumb_grab: Option<Pixels>,
    prompts: Vec<(usize, gpui::SharedString)>,
}

impl Navigation {
    pub fn cancel_jump(&mut self) {
        self.jump = None;
    }
}

fn thumb(viewport: Bounds<Pixels>, scroll: &ListState) -> Option<(Pixels, Pixels)> {
    let max = scroll.max_offset_for_scrollbar().y;
    let height = viewport.size.height;
    if max <= px(1.) || height <= px(0.) {
        return None;
    }
    let thumb_height =
        (height * (height / (height + max))).clamp(px(0.).max(height.min(px(24.))), height);
    let position = ((-scroll.scroll_px_offset_for_scrollbar().y) / max).clamp(0., 1.);
    Some(((height - thumb_height) * position, thumb_height))
}

impl AppPreview {
    pub(super) fn reset_navigation(&mut self) {
        self.navigation = Navigation::default();
    }

    pub(super) fn record_prompt(&mut self, index: usize) {
        if let Some(message) = self.messages.get(index) {
            self.navigation
                .prompts
                .push((index, prompt_hint(&message.text)));
        }
    }

    pub(super) fn rebuild_prompt_index(&mut self) {
        self.navigation.prompts = self
            .messages
            .iter()
            .enumerate()
            .filter(|(_, message)| message.is_user())
            .map(|(index, message)| (index, prompt_hint(&message.text)))
            .collect();
    }

    pub(super) fn jump_to_latest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.jump_to(None, window, cx);
    }

    fn jump_to(&mut self, target: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.preferences.reduced_motion {
            self.navigation.cancel_jump();
            if let Some(index) = target {
                self.transcript.scroll_to(ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.),
                });
                if index == 0 {
                    self.load_older(cx);
                }
            } else {
                self.transcript.set_follow_mode(FollowMode::Tail);
            }
            cx.notify();
            return;
        }
        let already_animating = self.navigation.jump.is_some();
        self.navigation.jump = Some(Jump {
            started: Instant::now(),
            origin: self.transcript.logical_scroll_top(),
            pixel_origin: -self.transcript.scroll_px_offset_for_scrollbar().y,
            target,
        });
        if !already_animating {
            self.animate_jump(window, cx);
        }
    }

    fn animate_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Jump {
            started,
            origin,
            pixel_origin,
            target,
        }) = self.navigation.jump
        else {
            return;
        };
        let progress = started.elapsed().as_secs_f32() / JUMP_TIME.as_secs_f32();
        if progress >= 1. {
            self.navigation.jump = None;
            if let Some(index) = target {
                self.transcript.scroll_to(ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.),
                });
                if index == 0 {
                    self.load_older(cx);
                }
            } else {
                self.transcript.set_follow_mode(FollowMode::Tail);
            }
        } else {
            self.transcript.pause_following_tail();
            let eased = progress * progress * (3. - 2. * progress);
            let last = target.unwrap_or_else(|| self.transcript.item_count().saturating_sub(1));
            let scroll = &self.transcript;
            let pixel_end = if let Some(index) = target {
                scroll.bounds_for_item(index).map(|bounds| {
                    bounds.top()
                        - scroll.viewport_bounds().top()
                        - scroll.scroll_px_offset_for_scrollbar().y
                })
            } else if last.abs_diff(origin.item_ix) <= 2 || scroll.is_scrolled_to_end().is_some() {
                Some(scroll.max_offset_for_scrollbar().y)
            } else {
                None
            };
            if let Some(end) = pixel_end {
                let delta = pixel_origin
                    + (end - pixel_origin) * eased
                    + scroll.scroll_px_offset_for_scrollbar().y;
                scroll.scroll_by(delta);
            } else {
                let item = (origin.item_ix as f32 + (last as f32 - origin.item_ix as f32) * eased)
                    as usize;
                scroll.scroll_to(ListOffset {
                    item_ix: item,
                    offset_in_item: if item == origin.item_ix {
                        origin.offset_in_item
                    } else {
                        px(0.)
                    },
                });
            }
            cx.on_next_frame(window, Self::animate_jump);
        }
        cx.notify();
        window.refresh();
    }

    pub(super) fn transcript_scrollbar(
        &self,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let scroll = self.transcript.clone();
        div()
            .id("transcript-scrollbar")
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(ui_size(12.))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |bounds, _, window, _| {
                        if let Some((top, height)) = thumb(bounds, &scroll) {
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(bounds.right() - px(7.), bounds.top() + top),
                                        size(px(5.), height),
                                    ),
                                    rgb(colors.border),
                                )
                                .corner_radii(px(3.)),
                            );
                        }
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    let bounds = this.transcript.viewport_bounds();
                    if let Some((top, height)) = thumb(bounds, &this.transcript) {
                        let y = event.position.y - bounds.top();
                        this.navigation.cancel_jump();
                        this.navigation.thumb_grab = Some(if (top..=top + height).contains(&y) {
                            y - top
                        } else {
                            height / 2.
                        });
                        this.transcript.scrollbar_drag_started();
                        this.move_scrollbar(event.position.y, cx);
                    }
                }),
            )
    }

    pub(super) fn drag_scrollbar(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.move_scrollbar(event.position.y, cx);
    }

    fn move_scrollbar(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let bounds = self.transcript.viewport_bounds();
        let (Some(grab), Some((_, height))) =
            (self.navigation.thumb_grab, thumb(bounds, &self.transcript))
        else {
            return;
        };
        let travel = (bounds.size.height - height).max(px(1.));
        let position = ((y - bounds.top() - grab) / travel).clamp(0., 1.);
        let max = self.transcript.max_offset_for_scrollbar().y;
        let offset = if position >= 1. {
            max + px(200.)
        } else {
            max * position
        };
        self.transcript
            .set_offset_from_scrollbar(point(px(0.), -offset));
        cx.notify();
    }

    pub(super) fn finish_scrollbar(&mut self, cx: &mut Context<Self>) {
        if self.navigation.thumb_grab.take().is_some() {
            self.transcript.scrollbar_drag_ended();
            let top = self.transcript.logical_scroll_top();
            if top.item_ix == 0 && top.offset_in_item <= px(2.) {
                self.load_older(cx);
            }
            cx.notify();
        }
    }

    pub(super) fn turn_map(&self, colors: Colors, cx: &mut Context<Self>) -> Div {
        let top = if self.transcript.is_following_tail() {
            self.messages.len()
        } else {
            self.transcript.logical_scroll_top().item_ix
        };
        let prompts = &self.navigation.prompts;
        let current = prompts
            .partition_point(|(index, _)| *index <= top)
            .saturating_sub(1);
        let shown = prompts.len().min(MAX_MARKERS);
        let dock = div()
            .absolute()
            .top_4()
            .bottom_4()
            .left(ui_size(12.))
            .w(ui_size(27.))
            .flex()
            .flex_col()
            .justify_center();
        if shown < 2 {
            return dock;
        }

        let sample = |slot| slot * (prompts.len() - 1) / (shown - 1);
        let active = (0..shown)
            .rfind(|slot| sample(*slot) <= current)
            .unwrap_or(0);
        dock.child(
            self.navigation
                .rail
                .view(shown, active, colors)
                .children((0..shown).map(|slot| {
                    let (index, detail) = &prompts[sample(slot)];
                    let (index, detail) = (*index, detail.clone());
                    div()
                        .id(("turn-marker", index))
                        .w_full()
                        .flex_1()
                        .min_h_0()
                        .cursor_pointer()
                        .tooltip(move |_, cx| {
                            cx.new(|_| TurnHint {
                                text: detail.clone(),
                                colors,
                            })
                            .into()
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.jump_to(Some(index), window, cx)
                        }))
                })),
        )
    }
}

fn prompt_hint(text: &str) -> gpui::SharedString {
    let mut chars = text.chars();
    let mut hint = chars
        .by_ref()
        .take(140)
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect::<String>();
    if chars.next().is_some() {
        hint.push('…');
    }
    hint.into()
}

struct TurnHint {
    text: gpui::SharedString,
    colors: Colors,
}

impl Render for TurnHint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(ui_size(300.))
            .p_3()
            .rounded_lg()
            .bg(rgb(self.colors.raised))
            .border_1()
            .border_color(rgb(self.colors.border))
            .text_color(rgb(self.colors.text))
            .text_size(ui_size(12.))
            .child(self.text.clone())
    }
}
