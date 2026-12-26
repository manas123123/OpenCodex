//! Motion tokens and GPUI animation builders derived from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/index.css` (`--ease-drawer`, `@keyframes skeleton`, `@keyframes status-pulse`)
//! - `apps/web/src/components/ui/popover.tsx`, `dialog-styles.ts`, `collapsible.tsx`, `switch.tsx`
//! - `apps/web/src/components/Sidebar.motion.ts` (`150ms ease-out`)
//!
//! Animations are stepped where T3 Code specifies stepped keyframes so idle
//! indicators update a few discrete frames per cycle rather than every vsync,
//! and all helpers honor `reduced_motion`.

use std::{
    f32::consts::{FRAC_PI_2, PI},
    time::Duration,
};

use gpui::{
    AbsoluteLength, Animation, AnimationExt, AnyElement, ElementId, IntoElement, Rems,
    SpringAnimation, SpringConfig, SpringPlayback, Svg, Transformation, div, prelude::*, radians,
    rgba,
};

use super::theme::rem;

/// Critically-damped (`ζ ≈ 1.0`, zero bounce) spring presets for velocity-preserving
/// native GPUI transitions. Interrupted interactions smoothly reverse mid-flight
/// and stop requesting frames automatically once settled.
pub(crate) struct Springs;
#[allow(dead_code)]
impl Springs {
    /// Snappy micro-interactions: switches, chevrons, focus rings, opacity (~150ms settle).
    pub(crate) const SNAPPY: SpringConfig = SpringConfig::new(420.0, 41.0, 1.0);
    /// Structural drawers and panels: sidebar, right panel, terminal drawer (~200ms settle).
    pub(crate) const DRAWER: SpringConfig = SpringConfig::new(300.0, 34.6, 1.0);
    /// Smooth gauges and meters: context bar, rate-limit bars, effort bars (~240ms settle).
    pub(crate) const METER: SpringConfig = SpringConfig::new(220.0, 29.6, 1.0);
}

/// Returns `Completed` when `reduced_motion` is true so springs snap instantly.
pub(crate) const fn spring_playback(reduced_motion: bool) -> SpringPlayback {
    if reduced_motion {
        SpringPlayback::Completed
    } else {
        SpringPlayback::Running
    }
}

/// Returns a spring targeting a boolean phase (`0.0` ↔ `1.0`), honoring `reduced_motion`.
pub(crate) fn spring_bool(
    config: SpringConfig,
    target: bool,
    reduced_motion: bool,
) -> SpringAnimation<bool> {
    SpringAnimation::new(config)
        .to(target)
        .with_epsilon(0.005)
        .playback(spring_playback(reduced_motion))
}

/// Returns a spring targeting a `Rems` length (panel widths/heights), honoring `reduced_motion`.
pub(crate) fn spring_rem(
    config: SpringConfig,
    target: Rems,
    reduced_motion: bool,
) -> SpringAnimation<Rems> {
    SpringAnimation::new(config)
        .to(target)
        .with_epsilon(0.02)
        .playback(spring_playback(reduced_motion))
}

/// Returns a spring targeting a scalar `f32` (progress ratios, opacity), honoring `reduced_motion`.
pub(crate) fn spring_f32(
    config: SpringConfig,
    target: f32,
    reduced_motion: bool,
) -> SpringAnimation<f32> {
    SpringAnimation::new(config)
        .to(target)
        .with_epsilon(0.004)
        .playback(spring_playback(reduced_motion))
}

/// Standard interactive transition timings (matching T3 Code CSS durations).
#[allow(dead_code)]
pub(crate) struct Durations;
#[allow(dead_code)]
impl Durations {
    /// Switch thumb slide, popup entrance, sidebar row motion, chevron rotation.
    pub(crate) const FAST: Duration = Duration::from_millis(150);
    /// Collapsible height, switch track color, dialog open/close, drawer fade.
    pub(crate) const NORMAL: Duration = Duration::from_millis(200);
    /// Continuous loader rotation period.
    pub(crate) const SPINNER: Duration = Duration::from_millis(900);
    /// Stepped skeleton breath (`--animate-skeleton: skeleton 2.4s infinite`).
    pub(crate) const SKELETON: Duration = Duration::from_millis(2400);
    /// Stepped status indicator pulse (`--animate-status-pulse: status-pulse 2s infinite`).
    pub(crate) const STATUS_PULSE: Duration = Duration::from_millis(2000);
}

/// Evaluates CSS `cubic-bezier(x1, y1, x2, y2)` at normalized time `t` in `[0, 1]`.
pub(crate) fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;

    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;

    let sample_x = |u: f32| ((ax * u + bx) * u + cx) * u;
    let sample_dx = |u: f32| (3.0 * ax * u + 2.0 * bx) * u + cx;
    let sample_y = |u: f32| ((ay * u + by) * u + cy) * u;

    let mut u = t;
    for _ in 0..8 {
        let err = sample_x(u) - t;
        if err.abs() < 1e-5 {
            break;
        }
        let dx = sample_dx(u);
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - err / dx).clamp(0.0, 1.0);
    }
    sample_y(u)
}

/// T3 Code `--ease-drawer: cubic-bezier(0.32, 0.72, 0, 1)`.
pub(crate) fn ease_drawer(t: f32) -> f32 {
    cubic_bezier(0.32, 0.72, 0.0, 1.0, t)
}

/// Standard CSS `ease-out: cubic-bezier(0, 0, 0.58, 1)` used across popovers,
/// sidebar row transitions (`Sidebar.motion.ts`), and collapsible chevrons.
pub(crate) fn ease_out(t: f32) -> f32 {
    cubic_bezier(0.0, 0.0, 0.58, 1.0, t)
}

/// Duty-cycled opacity curve matching T3 Code `@keyframes skeleton`:
/// holds `1.0` for 0..42%, fades to `0.55` for 50..92%, returns to `1.0`.
pub(crate) fn skeleton_opacity(delta: f32) -> f32 {
    let t = delta.clamp(0.0, 1.0);
    if t <= 0.42 || t >= 1.0 {
        1.0
    } else if t < 0.50 {
        let local = (t - 0.42) / 0.08;
        1.0 - 0.45 * local
    } else if t <= 0.92 {
        0.55
    } else {
        let local = (t - 0.92) / 0.08;
        0.55 + 0.45 * local
    }
}

/// Duty-cycled opacity curve matching T3 Code `@keyframes status-pulse`:
/// holds `1.0` for 0..40%, dips to `0.5` for 50..90%, returns to `1.0`.
pub(crate) fn status_pulse_opacity(delta: f32) -> f32 {
    let t = delta.clamp(0.0, 1.0);
    if t <= 0.40 || t >= 1.0 {
        1.0
    } else if t < 0.50 {
        let local = (t - 0.40) / 0.10;
        1.0 - 0.5 * local
    } else if t <= 0.90 {
        0.5
    } else {
        let local = (t - 0.90) / 0.10;
        0.5 + 0.5 * local
    }
}

/// Shared stepped skeleton animation (`2.4s`, low frame budget, synced).
pub(crate) fn skeleton_animation() -> Animation {
    Animation::new(Durations::SKELETON)
        .repeat_synced()
        .with_steps(12)
        .with_max_fps(12.0)
}

/// Shared stepped status indicator pulse (`2.0s`, synced, low frame budget).
pub(crate) fn status_pulse_animation() -> Animation {
    Animation::new(Durations::STATUS_PULSE)
        .repeat_synced()
        .with_steps(12)
        .with_max_fps(12.0)
}

/// Spinner rotation animation (`900ms`, capped at 60 FPS).
pub(crate) fn spinner_animation() -> Animation {
    Animation::new(Durations::SPINNER)
        .repeat_synced()
        .with_max_fps(60.0)
}

/// Fast (`150ms ease-out`) one-shot micro-interaction animation.
pub(crate) fn fast_animation() -> Animation {
    Animation::new(Durations::FAST).with_easing(ease_out)
}

/// Normal (`200ms`) drawer/panel entrance animation using T3 Code's `--ease-drawer`.
pub(crate) fn drawer_animation(reduced_motion: bool) -> Option<Animation> {
    if reduced_motion {
        None
    } else {
        Some(Animation::new(Durations::NORMAL).with_easing(ease_drawer))
    }
}

/// One-shot `step-in` entrance animation (`150ms ease-out`, opacity `0 -> 1`,
/// subtle vertical settle matching T3 Code `@keyframes step-in`).
/// Use for inline / shrink-wrapped items (chips, badges).
pub(crate) fn step_in(
    id: impl Into<ElementId>,
    element: impl IntoElement + 'static,
    travel_px: f32,
    reduced_motion: bool,
) -> AnyElement {
    if reduced_motion {
        element.into_any_element()
    } else {
        div()
            .child(element)
            .with_animation(id, fast_animation(), move |el, delta| {
                el.opacity(delta)
                    .mt(reveal_step_offset(delta, rem(travel_px)))
            })
            .into_any_element()
    }
}

/// Full-width block `step-in` entrance animation (`150ms ease-out`, opacity `0 -> 1`).
/// Use for transcript rows, banners, and toast items.
pub(crate) fn step_in_block(
    id: impl Into<ElementId>,
    element: impl IntoElement + 'static,
    travel_px: f32,
    reduced_motion: bool,
) -> AnyElement {
    let wrapper = div().w_full().child(element);
    if reduced_motion {
        wrapper.into_any_element()
    } else {
        wrapper
            .with_animation(id, fast_animation(), move |el, delta| {
                el.opacity(delta)
                    .mt(reveal_step_offset(delta, rem(travel_px)))
            })
            .into_any_element()
    }
}

/// Flex-filling `step-in` entrance animation (`150ms ease-out`, opacity `0 -> 1`).
/// Preserves `flex_1().min_h_0().w_full()` in both animated and reduced-motion branches
/// so scrollable panes and virtualized lists never collapse height.
pub(crate) fn step_in_fill(
    id: impl Into<ElementId>,
    element: impl IntoElement + 'static,
    travel_px: f32,
    reduced_motion: bool,
) -> AnyElement {
    let wrapper = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .child(element);
    if reduced_motion {
        wrapper.into_any_element()
    } else {
        wrapper
            .with_animation(id, fast_animation(), move |el, delta| {
                el.opacity(delta)
                    .mt(reveal_step_offset(delta, rem(travel_px)))
            })
            .into_any_element()
    }
}

/// Smooth backdrop fade (`200ms --ease-drawer`, opacity `0 -> 1`).
pub(crate) fn fade_backdrop(
    id: impl Into<ElementId>,
    backdrop: gpui::Stateful<gpui::Div>,
    reduced_motion: bool,
) -> AnyElement {
    if let Some(anim) = drawer_animation(reduced_motion) {
        backdrop
            .with_animation(id, anim, |el, delta| el.opacity(delta))
            .into_any_element()
    } else {
        backdrop.into_any_element()
    }
}

/// Interpolated rotation angle (in radians) for a `ChevronDown` rotating to `-90deg`
/// when collapsed, matching `SidebarProjectFolderHeader.tsx:196` and
/// `collapsible-section-header.tsx:46`.
#[allow(dead_code)]
pub(crate) fn chevron_radians(expanded: bool, progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    if expanded {
        -FRAC_PI_2 * (1.0 - p)
    } else {
        -FRAC_PI_2 * p
    }
}

/// Animates a `ChevronDown` SVG smoothly between `0deg` (expanded) and `-90deg`
/// (collapsed) using a **velocity-preserving spring** under a stable `ElementId`.
/// Rapidly toggling reverses smoothly mid-flight and respects `reduced_motion`.
pub(crate) fn animated_chevron(
    id: impl Into<ElementId>,
    chevron_down: Svg,
    expanded: bool,
    reduced_motion: bool,
) -> AnyElement {
    chevron_down
        .with_spring(
            id,
            spring_bool(Springs::SNAPPY, expanded, reduced_motion),
            move |svg, phase| {
                let angle = -FRAC_PI_2 * (1.0 - phase.0.clamp(0.0, 1.0));
                svg.with_transformation(Transformation::rotate(radians(angle)))
            },
        )
        .into_any_element()
}

/// Smooth 180-degree flip angle for dropdown/menu chevrons (`0deg` closed ↔ `180deg` open).
pub(crate) fn flip_chevron_radians(phase: f32) -> f32 {
    PI * phase.clamp(0.0, 1.0)
}

/// Animates a `ChevronDown` SVG smoothly between `0deg` (closed) and `180deg` (open)
/// using a velocity-preserving spring under a stable `ElementId`.
#[allow(dead_code)]
pub(crate) fn animated_flip_chevron(
    id: impl Into<ElementId>,
    chevron_down: Svg,
    flipped: bool,
    reduced_motion: bool,
) -> AnyElement {
    chevron_down
        .with_spring(
            id,
            spring_bool(Springs::SNAPPY, flipped, reduced_motion),
            move |svg, phase| {
                svg.with_transformation(Transformation::rotate(radians(flip_chevron_radians(
                    phase.0,
                ))))
            },
        )
        .into_any_element()
}

/// Crisp `120ms ease-out` fade swap (`opacity: 0.35 -> 1.0`, zero layout shift) for
/// icon/badge/label state transitions (`Copy <-> Check`, `Diagram <-> Source`, descriptions).
pub(crate) fn animated_swap(
    id: impl Into<ElementId>,
    element: impl IntoElement + 'static,
    reduced_motion: bool,
) -> AnyElement {
    if reduced_motion {
        element.into_any_element()
    } else {
        let anim = Animation::new(Duration::from_millis(120)).with_easing(ease_out);
        div()
            .child(element)
            .with_animation(id, anim, |el, delta| el.opacity(0.35 + 0.65 * delta))
            .into_any_element()
    }
}

/// Absolute full-bleed spring background layer placed as the FIRST child inside a
/// `.relative()` tab, pill, nav row, or segmented control so callers retain full
/// `Stateful<Div>` chaining (`.on_click`, `.on_hover`, `.hover`, `.child`).
#[allow(dead_code)]
pub(crate) fn spring_bg_layer(
    id: impl Into<ElementId>,
    radius: impl Into<AbsoluteLength> + Clone,
    active: bool,
    rest_bg: u32,
    active_bg: u32,
    reduced_motion: bool,
) -> AnyElement {
    let rest = rgba(rest_bg);
    let act = rgba(active_bg);
    div()
        .absolute()
        .inset_0()
        .rounded(radius)
        .with_spring(
            id,
            spring_bool(Springs::SNAPPY, active, reduced_motion),
            move |el, phase| el.bg(phase.interpolate_clamped(rest, act)),
        )
        .into_any_element()
}

/// Interpolates a collapsible reveal progress (`opacity` + small vertical settle)
/// matching `collapsible.tsx` / `Sidebar.motion.ts` (`150ms ease-out`).
pub(crate) fn reveal_step_offset(delta: f32, travel: Rems) -> Rems {
    let remaining = 1.0 - delta.clamp(0.0, 1.0);
    Rems(travel.0 * remaining)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawer_and_ease_out_preserve_endpoints_and_decelerate() {
        assert_eq!(ease_drawer(0.0), 0.0);
        assert_eq!(ease_drawer(1.0), 1.0);
        assert!(ease_drawer(0.5) > 0.75);
        assert!(ease_drawer(0.25) < ease_drawer(0.5));
        assert!(ease_drawer(0.5) < ease_drawer(0.75));

        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert!(ease_out(0.5) > 0.6);
    }

    #[test]
    fn chevron_radians_interpolates_between_zero_and_minus_ninety_degrees() {
        assert!((chevron_radians(true, 0.0) - (-FRAC_PI_2)).abs() < 1e-5);
        assert!((chevron_radians(true, 1.0) - 0.0).abs() < 1e-5);
        assert!((chevron_radians(false, 0.0) - 0.0).abs() < 1e-5);
        assert!((chevron_radians(false, 1.0) - (-FRAC_PI_2)).abs() < 1e-5);
        assert!((flip_chevron_radians(0.0) - 0.0).abs() < 1e-5);
        assert!((flip_chevron_radians(0.5) - FRAC_PI_2).abs() < 1e-5);
        assert!((flip_chevron_radians(1.0) - PI).abs() < 1e-5);
    }

    #[test]
    fn skeleton_and_status_pulse_match_duty_cycle_bounds() {
        assert_eq!(skeleton_opacity(0.0), 1.0);
        assert_eq!(skeleton_opacity(0.42), 1.0);
        assert!((skeleton_opacity(0.46) - 0.775).abs() < 1e-4);
        assert_eq!(skeleton_opacity(0.70), 0.55);
        assert_eq!(skeleton_opacity(1.0), 1.0);

        assert_eq!(status_pulse_opacity(0.0), 1.0);
        assert_eq!(status_pulse_opacity(0.40), 1.0);
        assert_eq!(status_pulse_opacity(0.70), 0.5);
        assert_eq!(status_pulse_opacity(1.0), 1.0);
    }

    #[test]
    fn reduced_motion_suppresses_drawer_animation() {
        assert!(drawer_animation(true).is_none());
        assert!(drawer_animation(false).is_some());
        assert_eq!(spring_playback(true), SpringPlayback::Completed);
        assert_eq!(spring_playback(false), SpringPlayback::Running);
    }

    #[test]
    fn spring_presets_are_critically_damped_and_settle_quickly() {
        for (name, cfg) in [
            ("SNAPPY", Springs::SNAPPY),
            ("DRAWER", Springs::DRAWER),
            ("METER", Springs::METER),
        ] {
            let (_omega, zeta) = cfg.canonical();
            assert!(
                (0.95..=1.05).contains(&zeta),
                "{name} damping ratio {zeta} should be near-critical"
            );
            let settle = cfg.settle_time(
                gpui::SpringState {
                    position: 0.0,
                    velocity: 0.0,
                },
                1.0,
                0.005,
            );
            assert!(
                settle <= Duration::from_millis(600),
                "{name} settle time {settle:?} too slow"
            );
        }
    }
}
