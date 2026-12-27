//! Rebuilt original Open Codex in-chat overlay scrollbar and magnetic turn rail,
//! styled with the new frontend's `Palette`, `rem(...)` zoom scaling, and
//! `reduced_motion` support.
//!
//! Original source:
//! - `src/ui/app/navigation.rs`
//! - `src/ui/app/navigation/rail.rs`

use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    AnimationExt, Bounds, Context, Div, FollowMode, ListOffset, ListState, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, SharedString, Window, canvas, div, fill, point,
    prelude::*, px, rgba, size,
};

use crate::frontend::{
    motion::{Springs, spring_bool, step_in},
    primitives::popover_surface,
    shell::AppShell,
    theme::{FONT_MONO, FONT_SANS, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::model::{ThreadTranscript, TranscriptItem};

const JUMP_TIME: Duration = Duration::from_millis(330);
const RAIL_TRANSITION: Duration = Duration::from_millis(110);
const MAX_MARKERS: usize = 64;
const TICK_STEP: f32 = 10.0;
const BASE_REM_PX: f32 = 16.0;

#[derive(Clone, Copy, Default)]
struct RailSample {
    y: Pixels,
    strength: f32,
}

#[derive(Clone, Copy)]
struct RailTransition {
    from: RailSample,
    to: RailSample,
    start: Instant,
}

impl RailTransition {
    fn sample(self, now: Instant) -> (RailSample, bool) {
        let t = (now.saturating_duration_since(self.start).as_secs_f32()
            / RAIL_TRANSITION.as_secs_f32())
        .min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        (
            RailSample {
                y: self.from.y + (self.to.y - self.from.y) * eased,
                strength: self.from.strength + (self.to.strength - self.from.strength) * eased,
            },
            t < 1.0,
        )
    }
}

/// Owns only the pointer interpolation so hover moves repaint the rail canvas
/// without rebuilding the conversation transcript.
#[derive(Clone, Default)]
pub(crate) struct RailMotion(Rc<Cell<Option<RailTransition>>>);

impl RailMotion {
    fn aim(&self, y: Option<Pixels>, reduced_motion: bool) {
        let now = Instant::now();
        let old = self.0.get();
        let to = RailSample {
            y: y.or_else(|| old.map(|m| m.to.y)).unwrap_or_default(),
            strength: if y.is_some() { 1.0 } else { 0.0 },
        };
        if reduced_motion {
            self.0.set(Some(RailTransition {
                from: to,
                to,
                start: now - RAIL_TRANSITION,
            }));
            return;
        }
        let from = old.map(|m| m.sample(now).0).unwrap_or(RailSample {
            y: to.y,
            strength: 0.0,
        });
        self.0.set(Some(RailTransition {
            from,
            to,
            start: now,
        }));
    }

    fn view(
        &self,
        count: usize,
        active: usize,
        p: &Palette,
        reduced_motion: bool,
    ) -> gpui::Stateful<Div> {
        let draw = self.clone();
        let hovered = self.clone();
        let moved = self.clone();
        let active_color = p.foreground;
        let idle_base = p.muted_foreground;

        div()
            .id("turn-rail")
            .relative()
            .w_full()
            .h(rem(TICK_STEP * count as f32))
            .max_h_full()
            .flex()
            .flex_col()
            .on_mouse_move(move |event, window, _| {
                moved.aim(Some(event.position.y), reduced_motion);
                window.refresh();
            })
            .on_hover(move |inside, window, _| {
                if !inside {
                    hovered.aim(None, reduced_motion);
                    window.refresh();
                }
            })
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |bounds, _, window, _| {
                        let (hover, animating) = draw
                            .0
                            .get()
                            .map(|motion| motion.sample(Instant::now()))
                            .unwrap_or_default();
                        if animating {
                            window.request_animation_frame();
                        }
                        let scale = window.rem_size() / px(BASE_REM_PX);
                        let spacing = bounds.size.height / count as f32;
                        for slot in 0..count {
                            let y = bounds.top() + spacing * (slot as f32 + 0.5);
                            let distance = (y - hover.y).abs() / (px(28.0) * scale);
                            let nearby = (1.0 - distance).max(0.0).powi(2) * hover.strength;
                            let base = if slot == active { 14.0 } else { 6.0 };
                            let width = px((base + (24.0 - base) * nearby) * scale);
                            let height = px(1.5 * scale);
                            let color = if slot == active {
                                rgba(active_color)
                            } else {
                                let alpha =
                                    (105.0 + 150.0 * nearby).round().clamp(0.0, 255.0) as u8;
                                rgba(with_alpha(idle_base, alpha))
                            };
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(bounds.left(), y - height / 2.0),
                                        size(width, height),
                                    ),
                                    color,
                                )
                                .corner_radii(height / 2.0),
                            );
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}

struct Jump {
    started: Instant,
    origin: ListOffset,
    pixel_origin: Pixels,
    target: Option<usize>,
}

/// Per-shell navigation state for the in-chat scrollbar, animated jumps, and turn rail.
#[derive(Default)]
pub(crate) struct TranscriptNavigation {
    jump: Option<Jump>,
    pub(crate) rail: RailMotion,
    pub(crate) thumb_grab: Option<Pixels>,
    pub(crate) scrollbar_hovered: bool,
    pub(crate) hovered_slot: Option<usize>,
    pub(crate) prompts: Vec<(usize, SharedString)>,
}

impl TranscriptNavigation {
    pub(crate) fn cancel_jump(&mut self) {
        self.jump = None;
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.thumb_grab.is_some()
    }
}

/// Computes `(thumb_top, thumb_height)` in viewport-local pixels.
pub(crate) fn thumb_geometry(
    viewport: Bounds<Pixels>,
    scroll: &ListState,
) -> Option<(Pixels, Pixels)> {
    let max = scroll.max_offset_for_scrollbar().y;
    let height = viewport.size.height;
    if max <= px(1.0) || height <= px(0.0) {
        return None;
    }
    let thumb_height =
        (height * (height / (height + max))).clamp(px(0.0).max(height.min(px(24.0))), height);
    let position = ((-scroll.scroll_px_offset_for_scrollbar().y) / max).clamp(0.0, 1.0);
    Some(((height - thumb_height) * position, thumb_height))
}

/// Indexes every `UserMessage` into `(list_slot_index, preview_hint)`.
pub(crate) fn build_prompt_index(transcript: &ThreadTranscript) -> Vec<(usize, SharedString)> {
    let slot_offset = usize::from(transcript.has_older || transcript.loading_older);
    transcript
        .items
        .iter()
        .enumerate()
        .filter_map(|(item_ix, item)| match item {
            TranscriptItem::UserMessage { text, .. } => {
                Some((item_ix + slot_offset, prompt_hint(text)))
            }
            _ => None,
        })
        .collect()
}

fn prompt_hint(text: &str) -> SharedString {
    let mut chars = text.chars();
    let mut hint: String = chars
        .by_ref()
        .take(140)
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    if chars.next().is_some() {
        hint.push('…');
    }
    hint.into()
}

/// Right-edge draggable overlay scrollbar styled with `p.scrollbar_thumb` /
/// `p.scrollbar_thumb_hover`, smoothly fading opacity and widening on hover/drag.
pub(crate) fn transcript_scrollbar(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> impl IntoElement {
    let scroll = shell.transcript_list.clone();
    let rm = shell.state.prefs.reduced_motion;
    let active = shell.transcript_nav.scrollbar_hovered || shell.transcript_nav.is_dragging();
    let thumb_color = if active {
        p.scrollbar_thumb_hover
    } else {
        p.scrollbar_thumb
    };
    let thumb_phase = Rc::new(Cell::new(if active { 1.0_f32 } else { 0.0_f32 }));
    let thumb_phase_paint = Rc::clone(&thumb_phase);

    div()
        .id("transcript-scrollbar")
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(rem(12.0))
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            this.transcript_nav.scrollbar_hovered = *hovered;
            cx.notify();
        }))
        .child(
            canvas(
                |bounds, _, _| bounds,
                move |bounds, _, window, _| {
                    if let Some((top, height)) = thumb_geometry(bounds, &scroll) {
                        let thumb_width = px(5.0 + thumb_phase_paint.get().clamp(0.0, 1.0));
                        window.paint_quad(
                            fill(
                                Bounds::new(
                                    point(
                                        bounds.right() - thumb_width - px(2.0),
                                        bounds.top() + top,
                                    ),
                                    size(thumb_width, height),
                                ),
                                rgba(thumb_color),
                            )
                            .corner_radii(thumb_width / 2.0),
                        );
                    }
                },
            )
            .size_full(),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                let bounds = this.transcript_list.viewport_bounds();
                if let Some((top, height)) = thumb_geometry(bounds, &this.transcript_list) {
                    let y = event.position.y - bounds.top();
                    this.transcript_nav.cancel_jump();
                    this.transcript_nav.thumb_grab = Some(if (top..=top + height).contains(&y) {
                        y - top
                    } else {
                        height / 2.0
                    });
                    this.transcript_list.scrollbar_drag_started();
                    this.move_transcript_scrollbar(event.position.y, cx);
                }
            }),
        )
        .with_spring(
            "transcript-sb-vis",
            spring_bool(Springs::SNAPPY, active, rm),
            move |el, phase| {
                thumb_phase.set(phase.0);
                el.opacity(phase.interpolate_clamped(0.42, 1.0))
            },
        )
}

/// Left-edge magnetic turn-navigation rail matching original Open Codex `turn_map`.
pub(crate) fn turn_rail(shell: &AppShell, p: &Palette, cx: &mut Context<AppShell>) -> Div {
    let prompts = &shell.transcript_nav.prompts;
    let dock = div()
        .absolute()
        .top(rem(16.0))
        .bottom(rem(16.0))
        .left(rem(12.0))
        .w(rem(28.0))
        .flex()
        .flex_col()
        .justify_center();

    let shown = prompts.len().min(MAX_MARKERS);
    if shown < 2 {
        return dock;
    }

    let total_slots = shell.transcript_list.item_count();
    let top = if shell.transcript_list.is_following_tail() {
        total_slots
    } else {
        shell.transcript_list.logical_scroll_top().item_ix
    };
    let current = prompts
        .partition_point(|(slot_ix, _)| *slot_ix <= top)
        .saturating_sub(1);

    let sample = |slot| slot * (prompts.len() - 1) / (shown - 1);
    let active = (0..shown)
        .rfind(|slot| sample(*slot) <= current)
        .unwrap_or(0);
    let rm = shell.state.prefs.reduced_motion;
    let hovered_slot = shell.transcript_nav.hovered_slot.filter(|s| *s < shown);

    let rail_el = shell
        .transcript_nav
        .rail
        .view(shown, active, p, rm)
        .children((0..shown).map(|slot| {
            let (slot_ix, detail) = &prompts[sample(slot)];
            let (slot_ix, detail) = (*slot_ix, detail.clone());
            div()
                .id(("turn-marker", slot_ix))
                .role(gpui::Role::Button)
                .aria_label(detail)
                .w_full()
                .flex_1()
                .min_h_0()
                .cursor_pointer()
                .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                    if *inside {
                        if this.transcript_nav.hovered_slot != Some(slot) {
                            this.transcript_nav.hovered_slot = Some(slot);
                            cx.notify();
                        }
                    } else if this.transcript_nav.hovered_slot == Some(slot) {
                        this.transcript_nav.hovered_slot = None;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.jump_transcript_to(Some(slot_ix), window, cx);
                }))
        }));

    // Separate hover-guard wrapper (GPUI panics if `on_hover` is registered twice on one element).
    // The preview card stays a sibling outside this wrapper so hovering it cannot extend the hitbox.
    let rail_guard = div()
        .id("turn-rail-hover-guard")
        .w_full()
        .on_hover(cx.listener(|this, inside: &bool, _, cx| {
            if !*inside && this.transcript_nav.hovered_slot.take().is_some() {
                cx.notify();
            }
        }))
        .child(rail_el);

    let mut container = div()
        .relative()
        .w_full()
        .flex()
        .flex_col()
        .child(rail_guard);

    if let Some(slot) = hovered_slot {
        let turn_idx = sample(slot);
        let detail = prompts[turn_idx].1.clone();
        let turn_num = turn_idx + 1;
        let total_turns = prompts.len();
        let is_current = slot == active;
        let anchor_bottom = shown > 6 && slot + 3 >= shown;

        let card = popover_surface(p)
            .id("turn-hint-popover")
            .w(rem(280.0))
            .px(rem(12.0))
            .py(rem(9.0))
            .gap(rem(4.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(rem(8.0))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS3)
                            .text_color(rgba(p.muted_foreground))
                            .child(format!("Turn {turn_num} of {total_turns}")),
                    )
                    .when(is_current, |row| {
                        row.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(4.0))
                                .text_size(TypeScale::XS3)
                                .text_color(rgba(p.primary))
                                .child(
                                    div()
                                        .size(rem(5.0))
                                        .rounded(Radius::FULL)
                                        .bg(rgba(p.primary)),
                                )
                                .child("Current"),
                        )
                    }),
            )
            .child(
                div()
                    .w_full()
                    .font_family(FONT_SANS)
                    .text_size(TypeScale::XS)
                    .line_height(rem(17.0))
                    .text_color(rgba(p.popover_foreground))
                    .child(detail),
            );

        let positioned = div()
            .absolute()
            .left(rem(36.0))
            .when(anchor_bottom, |d| d.bottom_0())
            .when(!anchor_bottom, |d| {
                d.top(rem((slot as f32 * TICK_STEP - 12.0).max(0.0)))
            })
            .child(step_in("turn-hint-card", card, 4.0, rm));

        container = container.child(positioned);
    }

    dock.child(container)
}

impl AppShell {
    pub(crate) fn rebuild_transcript_prompts(&mut self) {
        self.transcript_nav.hovered_slot = None;
        self.transcript_nav.prompts = self
            .active_transcript()
            .map(build_prompt_index)
            .unwrap_or_default();
    }

    pub(crate) fn jump_transcript_to(
        &mut self,
        target: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.prefs.reduced_motion {
            self.transcript_nav.cancel_jump();
            if let Some(index) = target {
                self.transcript_list.scroll_to(ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.0),
                });
            } else {
                self.transcript_list.set_follow_mode(FollowMode::Tail);
            }
            cx.notify();
            return;
        }
        let already_animating = self.transcript_nav.jump.is_some();
        self.transcript_nav.jump = Some(Jump {
            started: Instant::now(),
            origin: self.transcript_list.logical_scroll_top(),
            pixel_origin: -self.transcript_list.scroll_px_offset_for_scrollbar().y,
            target,
        });
        if !already_animating {
            self.animate_transcript_jump(window, cx);
        }
    }

    fn animate_transcript_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Jump {
            started,
            origin,
            pixel_origin,
            target,
        }) = self.transcript_nav.jump
        else {
            return;
        };
        let progress = started.elapsed().as_secs_f32() / JUMP_TIME.as_secs_f32();
        if progress >= 1.0 {
            self.transcript_nav.jump = None;
            if let Some(index) = target {
                self.transcript_list.scroll_to(ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.0),
                });
            } else {
                self.transcript_list.set_follow_mode(FollowMode::Tail);
            }
        } else {
            self.transcript_list.pause_following_tail();
            let eased = progress * progress * (3.0 - 2.0 * progress);
            let last =
                target.unwrap_or_else(|| self.transcript_list.item_count().saturating_sub(1));
            let scroll = &self.transcript_list;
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
                        px(0.0)
                    },
                });
            }
            cx.on_next_frame(window, Self::animate_transcript_jump);
        }
        cx.notify();
        window.refresh();
    }

    pub(crate) fn drag_transcript_scrollbar(
        &mut self,
        event: &MouseMoveEvent,
        cx: &mut Context<Self>,
    ) {
        self.move_transcript_scrollbar(event.position.y, cx);
    }

    fn move_transcript_scrollbar(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let bounds = self.transcript_list.viewport_bounds();
        let (Some(grab), Some((_, height))) = (
            self.transcript_nav.thumb_grab,
            thumb_geometry(bounds, &self.transcript_list),
        ) else {
            return;
        };
        let travel = (bounds.size.height - height).max(px(1.0));
        let position = ((y - bounds.top() - grab) / travel).clamp(0.0, 1.0);
        let max = self.transcript_list.max_offset_for_scrollbar().y;
        let offset = if position >= 1.0 {
            max + px(200.0)
        } else {
            max * position
        };
        self.transcript_list
            .set_offset_from_scrollbar(point(px(0.0), -offset));
        cx.notify();
    }

    pub(crate) fn finish_transcript_scrollbar(&mut self, cx: &mut Context<Self>) {
        if self.transcript_nav.thumb_grab.take().is_some() {
            self.transcript_list.scrollbar_drag_ended();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_pointer_transition_reaches_target_and_stops_requesting_frames() {
        let now = Instant::now();
        let animation = RailTransition {
            from: RailSample {
                y: px(20.0),
                strength: 0.0,
            },
            to: RailSample {
                y: px(60.0),
                strength: 1.0,
            },
            start: now,
        };
        let (middle, animating) = animation.sample(now + RAIL_TRANSITION / 2);
        assert!(animating && middle.y > px(20.0) && middle.y < px(60.0));
        let (end, animating) = animation.sample(now + RAIL_TRANSITION);
        assert!(!animating);
        assert_eq!(end.y, px(60.0));
        assert_eq!(end.strength, 1.0);
    }

    #[test]
    fn prompt_index_accounts_for_older_turns_slot_and_truncates_hints() {
        let long = "a".repeat(160);
        let transcript = ThreadTranscript {
            has_older: true,
            loading_older: false,
            items: vec![
                TranscriptItem::UserMessage {
                    id: "u1".into(),
                    text: "First\nline".into(),
                    timestamp: None,
                    attachments: Vec::new(),
                },
                TranscriptItem::AssistantMessage {
                    id: "a1".into(),
                    text: "Reply".into(),
                    timestamp: None,
                    streaming: false,
                    interrupted: false,
                },
                TranscriptItem::UserMessage {
                    id: "u2".into(),
                    text: long,
                    timestamp: None,
                    attachments: Vec::new(),
                },
            ],
        };

        let index = build_prompt_index(&transcript);
        assert_eq!(index.len(), 2);
        assert_eq!(index[0].0, 1); // shifted by Load older slot
        assert_eq!(index[0].1.as_ref(), "First line");
        assert_eq!(index[1].0, 3);
        assert!(index[1].1.ends_with('…'));
        assert_eq!(index[1].1.chars().count(), 141);
    }
}
