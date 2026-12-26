//! T3 Code Model + Effort trigger/popover, `EffortGlyph`, and Permissions
//! horizontal segmented selector.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/EffortGlyph.tsx`
//! - `apps/web/src/components/chat/ComposerModelEffort.tsx`
//! - `apps/web/src/components/chat/ComposerFooterControls.tsx` (`ComposerPermissionsSection`)
//! - `apps/web/src/components/chat/ComposerControl.tsx`

use gpui::{
    AnimationExt, AnyElement, Context, Div, SharedString, Stateful, div, prelude::*, px, rgba,
};

use crate::{
    codex::Access,
    frontend::{
        icons::{Icon, icon},
        motion::{
            Springs, animated_flip_chevron, animated_swap, spring_bg_layer, spring_bool, spring_f32,
        },
        primitives::{
            BadgeSize, BadgeVariant, Orientation, animated_overlay, badge, popover_surface,
            separator,
        },
        shell::AppShell,
        theme::{Palette, Radius, TypeScale, rem, with_alpha},
    },
};

use super::model::{
    ACCESS_DESCRIPTORS, ComposerPopover, access_descriptor, effort_bars, effort_label,
};

/// Rising whole-pixel bar glyph matching T3 Code `EffortGlyph.tsx:16-80`.
/// Smoothly animates bar heights and fills via `Springs::METER` under stable prefix IDs.
pub(crate) fn effort_glyph(
    id_prefix: &str,
    efforts: &[String],
    active: &str,
    p: &Palette,
    reduced_motion: bool,
) -> Div {
    let bars = effort_bars(efforts, active);
    let filled_color = rgba(p.foreground);
    let empty_color = rgba(with_alpha(
        p.foreground,
        if p.is_dark { 0x38 } else { 0x2E },
    ));

    let mut row = div()
        .flex()
        .flex_row()
        .items_end()
        .h(px(12.0))
        .gap(px(1.5))
        .flex_shrink_0();

    for (idx, bar) in bars.into_iter().enumerate() {
        let h_id = SharedString::from(format!("{id_prefix}-h-{idx}"));
        let c_id = SharedString::from(format!("{id_prefix}-c-{idx}"));
        row = row.child(
            div()
                .w(px(2.0))
                .child(div().size_full().rounded(px(1.0)).with_spring(
                    c_id,
                    spring_bool(Springs::METER, bar.filled, reduced_motion),
                    move |el, phase| el.bg(phase.interpolate_clamped(empty_color, filled_color)),
                ))
                .with_spring(
                    h_id,
                    spring_f32(Springs::METER, bar.height_px, reduced_motion),
                    |el, h| el.h(px(h.max(1.0))),
                ),
        );
    }

    row
}

/// Maps Codex `Access` modes to crisp Lucide icons matching `runtimeModeConfig.ts`.
pub(crate) const fn access_icon(mode: Access) -> Icon {
    match mode {
        Access::ReadOnly => Icon::Lock,
        Access::Ask => Icon::Shield,
        Access::Workspace => Icon::ShieldAlert,
    }
}

/// Compact composer footer control chip matching `ComposerControl.tsx` (`size="xs"`).
pub(crate) fn composer_control_chip(
    id: &'static str,
    p: &Palette,
    pressed: bool,
    disabled: bool,
    aria_label: &'static str,
    reduced_motion: bool,
) -> Stateful<Div> {
    let focus_ring = p.focus_ring_inset();
    let mut el = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(aria_label)
        .relative()
        .h(rem(26.0))
        .px(rem(8.0))
        .rounded(Radius::LG)
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(6.0))
        .text_size(TypeScale::XS)
        .font_weight(TypeScale::WEIGHT_MEDIUM)
        .text_color(rgba(if pressed {
            p.foreground
        } else {
            p.muted_foreground
        }))
        .child(spring_bg_layer(
            SharedString::from(format!("{id}-bg")),
            Radius::LG,
            pressed,
            0x0000_0000,
            p.accent,
            reduced_motion,
        ));

    if disabled {
        el = el.opacity(0.5);
    } else {
        let hover_bg = p.accent;
        let hover_fg = p.foreground;
        el = el
            .cursor_pointer()
            .focus_visible(move |s| s.shadow(focus_ring.clone()))
            .hover(move |s| s.bg(rgba(hover_bg)).text_color(rgba(hover_fg)));
    }
    el
}

/// Unified Model + Reasoning Effort footer trigger (`ComposerModelEffort.tsx`).
pub(crate) fn model_effort_trigger(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let open = shell.composer.active_popover == Some(ComposerPopover::ModelEffort);
    let model = shell.composer.active_model();
    let label = model
        .map_or("GPT-5.4", |m| m.short_name.as_str())
        .to_owned();
    let efforts: Vec<String> = model.map(|m| m.efforts.clone()).unwrap_or_default();
    let active_effort = shell.composer.selected_effort.clone();

    let rm = shell.state.prefs.reduced_motion;
    composer_control_chip(
        "composer-model-trigger",
        p,
        open,
        false,
        "Select model and reasoning effort",
        rm,
    )
    .child(
        div()
            .max_w(rem(148.0))
            .truncate()
            .text_color(rgba(p.foreground))
            .child(label),
    )
    .when(!efforts.is_empty(), |chip| {
        chip.child(effort_glyph("trigger-eff", &efforts, &active_effort, p, rm))
    })
    .child(animated_flip_chevron(
        "model-trigger-chev",
        icon(Icon::ChevronDown, rem(12.0), p.muted_foreground),
        open,
        rm,
    ))
    .on_click(cx.listener(|this, _, _, cx| {
        this.toggle_composer_popover(ComposerPopover::ModelEffort, cx);
    }))
    .into_any_element()
}

/// Permissions / Sandbox chip (`ComposerFooterModeControls`).
pub(crate) fn permissions_trigger(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let open = shell.composer.active_popover == Some(ComposerPopover::Permissions);
    let mode = shell.composer.access;
    let desc = access_descriptor(mode);
    let emphasized = mode != Access::ReadOnly;

    composer_control_chip(
        "composer-permissions-trigger",
        p,
        open,
        false,
        "Select permissions mode",
        shell.state.prefs.reduced_motion,
    )
    .child(icon(
        access_icon(mode),
        rem(13.0),
        if emphasized {
            p.foreground
        } else {
            p.muted_foreground
        },
    ))
    .child(div().child(desc.short_label))
    .on_click(cx.listener(|this, _, _, cx| {
        this.toggle_composer_popover(ComposerPopover::Permissions, cx);
    }))
    .into_any_element()
}

/// Floating Model & Reasoning Effort popover anchored above the composer.
pub(crate) fn model_effort_popover(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    if shell.composer.active_popover != Some(ComposerPopover::ModelEffort) {
        return None;
    }
    let rm = shell.state.prefs.reduced_motion;
    let selected_id = shell.composer.selected_model.as_str();
    let active_effort = shell.composer.selected_effort.as_str();
    let active_efforts = shell
        .composer
        .active_model()
        .map(|m| m.efforts.clone())
        .unwrap_or_default();

    let mut models_col = div().flex().flex_col().gap(px(2.0));
    for (idx, entry) in shell.composer.catalog.iter().enumerate() {
        let is_selected = entry.id == selected_id;
        let model_id = entry.id.clone();
        let hover_bg = p.accent;
        let focus_ring = p.focus_ring_inset();
        models_col = models_col.child(
            div()
                .id(("model-opt", idx))
                .role(gpui::Role::Button)
                .aria_label(entry.name.clone())
                .relative()
                .w_full()
                .px(rem(8.0))
                .py(rem(6.0))
                .rounded(Radius::MD)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(spring_bg_layer(
                    ("model-opt-bg", idx),
                    Radius::MD,
                    is_selected,
                    0x0000_0000,
                    p.accent,
                    rm,
                ))
                .hover(move |s| s.bg(rgba(hover_bg)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.composer.select_model(&model_id);
                    cx.notify();
                }))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(6.0))
                                .text_size(TypeScale::XS)
                                .font_weight(TypeScale::WEIGHT_MEDIUM)
                                .text_color(rgba(p.foreground))
                                .child(entry.name.clone())
                                .when_some(entry.badge.clone(), |r, b| {
                                    r.child(badge(
                                        p,
                                        BadgeVariant::Secondary,
                                        BadgeSize::Sm,
                                        b,
                                        None,
                                    ))
                                }),
                        )
                        .when(is_selected, |r| {
                            r.child(icon(Icon::Check, rem(13.0), p.primary))
                        }),
                )
                .child(
                    div()
                        .text_size(TypeScale::XS2)
                        .text_color(rgba(p.muted_foreground))
                        .child(entry.description.clone()),
                ),
        );
    }

    // Reasoning Effort segmented strip matching T3 Code's horizontal picker style.
    let seg_track_bg = with_alpha(p.input, if p.is_dark { 0x2E } else { 0x66 });
    let mut effort_row = div()
        .w_full()
        .p(px(2.0))
        .rounded(Radius::LG)
        .bg(rgba(seg_track_bg))
        .flex()
        .flex_row()
        .gap(px(2.0));

    for (idx, effort) in active_efforts.iter().enumerate() {
        let selected = effort == active_effort;
        let effort_clone = effort.clone();
        let hover_bg = p.accent;
        let selected_bg = if p.is_dark {
            with_alpha(p.foreground, 0x1A)
        } else {
            p.card
        };
        let focus_ring = p.focus_ring_inset();
        effort_row = effort_row.child(
            div()
                .id(("effort-opt", idx))
                .role(gpui::Role::Button)
                .aria_label(effort_label(effort))
                .relative()
                .flex_1()
                .h(rem(26.0))
                .px(rem(6.0))
                .rounded(Radius::MD)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .flex()
                .items_center()
                .justify_center()
                .gap(rem(5.0))
                .text_size(TypeScale::XS2)
                .font_weight(if selected {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(if selected {
                    p.foreground
                } else {
                    p.muted_foreground
                }))
                .child(spring_bg_layer(
                    ("effort-opt-bg", idx),
                    Radius::MD,
                    selected,
                    0x0000_0000,
                    selected_bg,
                    rm,
                ))
                .when(!selected, |d| d.hover(move |s| s.bg(rgba(hover_bg))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.composer.select_effort(&effort_clone);
                    cx.notify();
                }))
                .child(effort_glyph(
                    &format!("pop-eff-{effort}"),
                    &active_efforts,
                    effort,
                    p,
                    shell.state.prefs.reduced_motion,
                ))
                .child(effort_label(effort)),
        );
    }

    let surface = popover_surface(p)
        .id("composer-model-effort-popover")
        .occlude()
        .w(rem(336.0))
        .p(rem(8.0))
        .gap(rem(8.0))
        .child(
            div()
                .px(rem(4.0))
                .text_size(TypeScale::XS2)
                .font_weight(TypeScale::WEIGHT_MEDIUM)
                .text_color(rgba(p.muted_foreground))
                .child("Model"),
        )
        .child(models_col)
        .when(!active_efforts.is_empty(), |box_el| {
            box_el
                .child(separator(p, Orientation::Horizontal))
                .child(
                    div()
                        .px(rem(4.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(TypeScale::XS2)
                                .font_weight(TypeScale::WEIGHT_MEDIUM)
                                .text_color(rgba(p.muted_foreground))
                                .child("Reasoning effort"),
                        )
                        .child(animated_swap(
                            SharedString::from(format!("effort-label-{active_effort}")),
                            div()
                                .text_size(TypeScale::XS2)
                                .text_color(rgba(p.foreground))
                                .child(effort_label(active_effort)),
                            rm,
                        )),
                )
                .child(effort_row)
        });

    Some(animated_overlay("anim-model-popover", surface, rm))
}

/// Floating Permissions popover matching T3 Code `ComposerPermissionsSection`
/// (`w-72` = `288px`, horizontal 3-segment toggle + non-shifting 2-line preview).
pub(crate) fn permissions_popover(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    if shell.composer.active_popover != Some(ComposerPopover::Permissions) {
        return None;
    }
    let rm = shell.state.prefs.reduced_motion;
    let active_mode = shell.composer.access;
    let shown_mode = shell.composer.preview_access_hover.unwrap_or(active_mode);
    let shown = access_descriptor(shown_mode);

    let track_bg = with_alpha(p.input, if p.is_dark { 0x2E } else { 0x66 });
    let selected_bg = if p.is_dark {
        with_alpha(p.foreground, 0x1E)
    } else {
        p.card
    };

    let mut seg_row = div()
        .w_full()
        .p(px(2.0))
        .rounded(Radius::LG)
        .bg(rgba(track_bg))
        .flex()
        .flex_row()
        .gap(px(2.0));

    for (idx, desc) in ACCESS_DESCRIPTORS.iter().enumerate() {
        let mode = desc.mode;
        let selected = mode == active_mode;
        let hover_bg = p.accent;
        let focus_ring = p.focus_ring_inset();
        seg_row = seg_row.child(
            div()
                .id(("perm-seg", idx))
                .role(gpui::Role::Button)
                .aria_label(desc.label)
                .relative()
                .flex_1()
                .h(rem(26.0))
                .rounded(Radius::MD)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .flex()
                .items_center()
                .justify_center()
                .child(spring_bg_layer(
                    ("perm-seg-bg", idx),
                    Radius::MD,
                    selected,
                    0x0000_0000,
                    selected_bg,
                    rm,
                ))
                .when(!selected, |d| d.hover(move |s| s.bg(rgba(hover_bg))))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.composer.preview_access_hover = Some(mode);
                    } else if this.composer.preview_access_hover == Some(mode) {
                        this.composer.preview_access_hover = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.composer.access = mode;
                    this.composer.preview_access_hover = None;
                    this.composer.active_popover = None;
                    cx.notify();
                }))
                .child(icon(
                    access_icon(mode),
                    rem(14.0),
                    if selected {
                        p.foreground
                    } else {
                        p.muted_foreground
                    },
                )),
        );
    }

    let surface = popover_surface(p)
        .id("composer-permissions-popover")
        .occlude()
        .w(rem(288.0))
        .p(rem(10.0))
        .gap(rem(8.0))
        .child(
            div()
                .text_size(TypeScale::XS)
                .font_weight(TypeScale::WEIGHT_MEDIUM)
                .text_color(rgba(p.muted_foreground))
                .child("Permissions"),
        )
        .child(seg_row)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(animated_swap(
                    ("perm-title", shown_mode as usize),
                    div()
                        .text_size(TypeScale::SM)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(if shown_mode == active_mode {
                            p.foreground
                        } else {
                            p.muted_foreground
                        }))
                        .child(shown.label),
                    rm,
                ))
                .child(animated_swap(
                    ("perm-desc", shown_mode as usize),
                    div()
                        .min_h(rem(32.0))
                        .text_size(TypeScale::XS)
                        .line_height(rem(16.0))
                        .text_color(rgba(p.muted_foreground))
                        .child(shown.description),
                    rm,
                )),
        );

    Some(animated_overlay("anim-permissions-popover", surface, rm))
}
