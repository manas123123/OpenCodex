use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    Bounds, Div, Pixels, Stateful, canvas, div, fill, point, prelude::*, px, rgb, rgba, size,
};

use crate::ui::design::{BASE_REM, Colors, ui_size};

const TRANSITION: Duration = Duration::from_millis(110);
pub(super) const TICK_STEP: f32 = 10.;

#[derive(Clone, Copy, Default)]
struct Sample {
    y: Pixels,
    strength: f32,
}

#[derive(Clone, Copy)]
struct Transition {
    from: Sample,
    to: Sample,
    start: Instant,
}

impl Transition {
    fn sample(self, now: Instant) -> (Sample, bool) {
        let t = (now.saturating_duration_since(self.start).as_secs_f32()
            / TRANSITION.as_secs_f32())
        .min(1.);
        let eased = 1. - (1. - t).powi(3);
        (
            Sample {
                y: self.from.y + (self.to.y - self.from.y) * eased,
                strength: self.from.strength + (self.to.strength - self.from.strength) * eased,
            },
            t < 1.,
        )
    }
}

/// Owns only the pointer interpolation, so mouse moves don't rebuild the chat.
#[derive(Clone, Default)]
pub(super) struct Motion(Rc<Cell<Option<Transition>>>);

impl Motion {
    fn aim(&self, y: Option<Pixels>) {
        let now = Instant::now();
        let old = self.0.get();
        let to = Sample {
            y: y.or_else(|| old.map(|motion| motion.to.y))
                .unwrap_or_default(),
            strength: if y.is_some() { 1. } else { 0. },
        };
        let from = old.map(|motion| motion.sample(now).0).unwrap_or(Sample {
            y: to.y,
            strength: 0.,
        });
        self.0.set(Some(Transition {
            from,
            to,
            start: now,
        }));
    }

    pub fn view(&self, count: usize, active: usize, colors: Colors) -> Stateful<Div> {
        let draw = self.clone();
        let hovered = self.clone();
        let moved = self.clone();
        div()
            .id("turn-rail")
            .relative()
            .w_full()
            .h(ui_size(TICK_STEP * count as f32))
            .max_h_full()
            .flex()
            .flex_col()
            .on_mouse_move(move |event, window, _| {
                moved.aim(Some(event.position.y));
                window.refresh();
            })
            .on_hover(move |inside, window, _| {
                if !inside {
                    hovered.aim(None);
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
                        let scale = window.rem_size() / px(BASE_REM);
                        let spacing = bounds.size.height / count as f32;
                        for slot in 0..count {
                            let y = bounds.top() + spacing * (slot as f32 + 0.5);
                            let distance = (y - hover.y).abs() / (px(28.) * scale);
                            let nearby = (1. - distance).max(0.).powi(2) * hover.strength;
                            let base = if slot == active { 14. } else { 6. };
                            let width = px((base + (24. - base) * nearby) * scale);
                            let height = px(1.5 * scale);
                            let color = if slot == active {
                                rgb(colors.text)
                            } else {
                                rgba((colors.secondary_text << 8) | (105. + 150. * nearby) as u32)
                            };
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(bounds.left(), y - height / 2.),
                                        size(width, height),
                                    ),
                                    color,
                                )
                                .corner_radii(height / 2.),
                            );
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pointer_transition_reaches_its_target_and_stops_requesting_frames() {
        let now = Instant::now();
        let animation = Transition {
            from: Sample {
                y: px(20.),
                strength: 0.,
            },
            to: Sample {
                y: px(60.),
                strength: 1.,
            },
            start: now,
        };
        let (middle, animating) = animation.sample(now + TRANSITION / 2);
        assert!(animating && middle.y > px(20.) && middle.y < px(60.));
        let (end, animating) = animation.sample(now + TRANSITION);
        assert!(!animating);
        assert_eq!(end.y, px(60.));
        assert_eq!(end.strength, 1.);
    }
}
