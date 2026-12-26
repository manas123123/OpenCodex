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

use std::{f32::consts::FRAC_PI_2, time::Duration};

use gpui::{Animation, AnimationExt, ElementId, IntoElement, Rems, Svg, Transformation, radians};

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

/// Interpolated rotation angle (in radians) for a `ChevronDown` rotating to `-90deg`
/// when collapsed, matching `SidebarProjectFolderHeader.tsx:196` and
/// `collapsible-section-header.tsx:46`.
pub(crate) fn chevron_radians(expanded: bool, progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    if expanded {
        -FRAC_PI_2 * (1.0 - p)
    } else {
        -FRAC_PI_2 * p
    }
}

/// Animates a `ChevronDown` SVG smoothly between `0deg` (expanded) and `-90deg`
/// (collapsed). Key the `ElementId` with `expanded` so toggling triggers the
/// `150ms ease-out` rotation; falls back to static rotation when `reduced_motion`.
pub(crate) fn animated_chevron(
    id: impl Into<ElementId>,
    chevron_down: Svg,
    expanded: bool,
    reduced_motion: bool,
) -> gpui::AnyElement {
    if reduced_motion {
        chevron_down
            .with_transformation(Transformation::rotate(radians(chevron_radians(
                expanded, 1.0,
            ))))
            .into_any_element()
    } else {
        chevron_down
            .with_animation(id, fast_animation(), move |svg, delta| {
                svg.with_transformation(Transformation::rotate(radians(chevron_radians(
                    expanded, delta,
                ))))
            })
            .into_any_element()
    }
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
    }
}
