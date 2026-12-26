//! Interactive native gallery for verifying M1 design tokens and primitives.
//!
//! Launch with: `cargo run -- --design-gallery`

use gpui::{Context, Div, IntoElement, Render, Window, div, prelude::*, rgba};

use super::{
    icons::{Icon, brand_mark, icon},
    primitives::{
        AlertVariant, BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, CheckState, EmptySize,
        InlineButtonTone, InputSize, InputState, KbdVariant, Orientation, SectionTone,
        SkeletonShape, SpinnerSize, SwitchSize, SwitchState, alert, badge, button, card, checkbox,
        collapsible_content, collapsible_section_header, dialog_surface, empty_state, icon_button,
        inline_button, input_frame, kbd, kbd_group, panel_tab_close_button, popover_surface,
        separator, skeleton, spinner, status_dot, switch, tooltip_surface,
    },
    theme::{FONT_MONO, FONT_SANS, Palette, Radius, ThemeMode, TypeScale, rem},
};

pub(crate) struct DesignGallery {
    theme: ThemeMode,
    reduced_motion: bool,
    window_visible: bool,
    _visibility_sub: Option<gpui::Subscription>,
    switch_on: bool,
    switch_sm: SwitchState,
    check_state: CheckState,
    section_open: bool,
    tab_hovered: bool,
    clicks: u32,
}

impl Default for DesignGallery {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            reduced_motion: false,
            window_visible: true,
            _visibility_sub: None,
            switch_on: true,
            switch_sm: SwitchState::Mixed,
            check_state: CheckState::Indeterminate,
            section_open: true,
            tab_hovered: false,
            clicks: 0,
        }
    }
}

impl DesignGallery {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let weak = cx.weak_entity();
        let sub = window.observe_window_visibility(move |visibility, _window, cx| {
            let _ = weak.update(cx, |this, cx| {
                let next = visibility.is_visible();
                if this.window_visible != next {
                    this.window_visible = next;
                    cx.notify();
                }
            });
        });
        Self {
            window_visible: window.is_visible(),
            _visibility_sub: Some(sub),
            ..Self::default()
        }
    }
}

impl DesignGallery {
    fn section(p: &Palette, title: &str, body: impl IntoElement) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(rem(12.0))
            .child(
                div()
                    .text_size(TypeScale::XS)
                    .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                    .text_color(rgba(p.muted_foreground))
                    .child(title.to_uppercase()),
            )
            .child(body)
    }

    fn swatch(p: &Palette, label: &str, color: u32) -> Div {
        div()
            .flex()
            .items_center()
            .gap(rem(8.0))
            .child(
                div()
                    .size(rem(24.0))
                    .flex_shrink_0()
                    .rounded(Radius::MD)
                    .border_1()
                    .border_color(rgba(p.border))
                    .bg(rgba(color)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(TypeScale::XS)
                            .text_color(rgba(p.foreground))
                            .child(label.to_owned()),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS3)
                            .text_color(rgba(p.muted_foreground))
                            .child(format!("#{color:08X}")),
                    ),
            )
    }
}

impl Render for DesignGallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.theme.palette();
        let rm = self.reduced_motion || !self.window_visible;

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(rem(52.0))
            .px(rem(20.0))
            .border_b_1()
            .border_color(rgba(p.border))
            .bg(rgba(p.sidebar))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(10.0))
                    .child(brand_mark(24.0, p))
                    .child(
                        div()
                            .text_size(TypeScale::SM)
                            .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                            .child("Open Codex · M1 Design System"),
                    )
                    .child(badge(
                        p,
                        BadgeVariant::Outline,
                        BadgeSize::Sm,
                        "T3 ref",
                        None,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .child(
                        button(
                            "toggle-motion",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Sm,
                            Some(if rm {
                                "Reduced motion: On"
                            } else {
                                "Reduced motion: Off"
                            }),
                            None,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reduced_motion = !this.reduced_motion;
                            cx.notify();
                        })),
                    )
                    .child(
                        button(
                            "toggle-theme",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Sm,
                            Some(if self.theme.is_dark() {
                                "Light"
                            } else {
                                "Dark"
                            }),
                            Some(if self.theme.is_dark() {
                                Icon::Sun
                            } else {
                                Icon::Moon
                            }),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.theme = this.theme.toggled();
                            cx.notify();
                        })),
                    ),
            );

        let palette_section = Self::section(
            p,
            "Color Tokens",
            card(p).p(rem(16.0)).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(rem(16.0))
                    .child(Self::swatch(p, "background", p.background))
                    .child(Self::swatch(p, "sidebar", p.sidebar))
                    .child(Self::swatch(p, "card", p.card))
                    .child(Self::swatch(p, "message", p.message_surface))
                    .child(Self::swatch(p, "primary", p.primary))
                    .child(Self::swatch(p, "muted", p.muted))
                    .child(Self::swatch(p, "accent", p.accent))
                    .child(Self::swatch(p, "border", p.border))
                    .child(Self::swatch(p, "error", p.error))
                    .child(Self::swatch(p, "warning", p.warning))
                    .child(Self::swatch(p, "success", p.success))
                    .child(Self::swatch(p, "info", p.info)),
            ),
        );

        let type_section =
            Self::section(
                p,
                "Typography (Inter Variable + Geist Mono)",
                card(p)
                    .p(rem(16.0))
                    .gap(rem(6.0))
                    .child(
                        div()
                            .text_size(TypeScale::X2L)
                            .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                            .child("Heading · Inter Variable SemiBold"),
                    )
                    .child(div().text_size(TypeScale::SM).child(
                        "Body UI copy · 14px Inter Variable Regular — crisp desktop density.",
                    ))
                    .child(
                        div()
                            .text_size(TypeScale::XS)
                            .text_color(rgba(p.muted_foreground))
                            .child("Metadata · 12px muted foreground"),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS)
                            .child("fn app_server() -> Result<(), String> // Geist Mono 12px"),
                    ),
            );

        let clicks = self.clicks;
        let buttons_section = Self::section(
            p,
            "Buttons & Sizes",
            card(p)
                .p(rem(16.0))
                .gap(rem(12.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(rem(8.0))
                        .child(
                            button(
                                "btn-default",
                                p,
                                ButtonVariant::Default,
                                ButtonSize::Default,
                                Some("Primary"),
                                Some(Icon::Plus),
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clicks += 1;
                                cx.notify();
                            })),
                        )
                        .child(button(
                            "btn-outline",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Default,
                            Some("Outline"),
                            None,
                            false,
                        ))
                        .child(button(
                            "btn-secondary",
                            p,
                            ButtonVariant::Secondary,
                            ButtonSize::Default,
                            Some("Secondary"),
                            None,
                            false,
                        ))
                        .child(button(
                            "btn-ghost",
                            p,
                            ButtonVariant::Ghost,
                            ButtonSize::Default,
                            Some("Ghost"),
                            None,
                            false,
                        ))
                        .child(button(
                            "btn-destructive",
                            p,
                            ButtonVariant::Destructive,
                            ButtonSize::Default,
                            Some("Delete"),
                            Some(Icon::Trash),
                            false,
                        ))
                        .child(button(
                            "btn-dest-outline",
                            p,
                            ButtonVariant::DestructiveOutline,
                            ButtonSize::Default,
                            Some("Decline"),
                            None,
                            false,
                        ))
                        .child(button(
                            "btn-warning",
                            p,
                            ButtonVariant::WarningOutline,
                            ButtonSize::Default,
                            Some("Retry"),
                            Some(Icon::RefreshCw),
                            false,
                        ))
                        .child(button(
                            "btn-disabled",
                            p,
                            ButtonVariant::Default,
                            ButtonSize::Default,
                            Some("Disabled"),
                            None,
                            true,
                        ))
                        .child(inline_button(
                            "btn-inline",
                            p,
                            InlineButtonTone::Muted,
                            format!("Clicks: {clicks}"),
                            false,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(rem(8.0))
                        .child(button(
                            "sz-lg",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Lg,
                            Some("Lg"),
                            None,
                            false,
                        ))
                        .child(button(
                            "sz-sm",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Sm,
                            Some("Sm"),
                            None,
                            false,
                        ))
                        .child(button(
                            "sz-compact",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Compact,
                            Some("Compact"),
                            None,
                            false,
                        ))
                        .child(button(
                            "sz-xs",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Xs,
                            Some("Xs"),
                            None,
                            false,
                        ))
                        .child(button(
                            "sz-micro",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Micro,
                            Some("Micro"),
                            None,
                            false,
                        ))
                        .child(icon_button(
                            "ic-default",
                            p,
                            ButtonVariant::Ghost,
                            ButtonSize::Icon,
                            Icon::Settings,
                            "Settings",
                            false,
                        ))
                        .child(icon_button(
                            "ic-sm",
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::IconSm,
                            Icon::PanelLeft,
                            "Toggle sidebar",
                            false,
                        ))
                        .child(icon_button(
                            "ic-xs-pill",
                            p,
                            ButtonVariant::Default,
                            ButtonSize::IconXsPill,
                            Icon::ArrowUp,
                            "Send",
                            false,
                        )),
                ),
        );

        let badges_kbd_section = Self::section(
            p,
            "Badges, Kbd, Controls & Loading",
            card(p)
                .p(rem(16.0))
                .gap(rem(14.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(rem(6.0))
                        .child(badge(
                            p,
                            BadgeVariant::Default,
                            BadgeSize::Default,
                            "Default",
                            None,
                        ))
                        .child(badge(
                            p,
                            BadgeVariant::Secondary,
                            BadgeSize::Default,
                            "Secondary",
                            None,
                        ))
                        .child(badge(
                            p,
                            BadgeVariant::Outline,
                            BadgeSize::Default,
                            "Outline",
                            None,
                        ))
                        .child(badge(
                            p,
                            BadgeVariant::Success,
                            BadgeSize::Default,
                            "Completed",
                            Some(Icon::CircleCheck),
                        ))
                        .child(badge(
                            p,
                            BadgeVariant::Info,
                            BadgeSize::Default,
                            "Info",
                            Some(Icon::Info),
                        ))
                        .child(badge(
                            p,
                            BadgeVariant::Warning,
                            BadgeSize::Default,
                            "Warning",
                            Some(Icon::TriangleAlert),
                        ))
                        .child(badge(
                            p,
                            BadgeVariant::Error,
                            BadgeSize::Default,
                            "Error",
                            Some(Icon::CircleAlert),
                        ))
                        .child(badge(
                            p,
                            BadgeVariant::Destructive,
                            BadgeSize::Sm,
                            "3",
                            None,
                        ))
                        .child(separator(p, Orientation::Vertical).h(rem(18.0)))
                        .child(kbd_group([
                            kbd(p, KbdVariant::Default, "Ctrl"),
                            kbd(p, KbdVariant::Default, "K"),
                        ]))
                        .child(kbd(p, KbdVariant::Outline, "Enter")),
                )
                .child(separator(p, Orientation::Horizontal))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(rem(16.0))
                        .child(
                            switch(
                                "sw-main",
                                p,
                                SwitchSize::Default,
                                if self.switch_on {
                                    SwitchState::On
                                } else {
                                    SwitchState::Off
                                },
                                "Toggle option",
                                false,
                                rm,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.switch_on = !this.switch_on;
                                cx.notify();
                            })),
                        )
                        .child(
                            switch(
                                "sw-sm",
                                p,
                                SwitchSize::Sm,
                                self.switch_sm,
                                "Small toggle",
                                false,
                                rm,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.switch_sm = match this.switch_sm {
                                    SwitchState::Off => SwitchState::Mixed,
                                    SwitchState::Mixed => SwitchState::On,
                                    SwitchState::On => SwitchState::Off,
                                };
                                cx.notify();
                            })),
                        )
                        .child(
                            checkbox("cb-main", p, self.check_state, "Select item", false, rm)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.check_state = match this.check_state {
                                        CheckState::Unchecked => CheckState::Checked,
                                        CheckState::Checked => CheckState::Indeterminate,
                                        CheckState::Indeterminate => CheckState::Unchecked,
                                    };
                                    cx.notify();
                                })),
                        )
                        .child(spinner("sp-md", SpinnerSize::Md, p.muted_foreground, rm))
                        .child(status_dot("dot-active", p.primary, 8.0, true, rm))
                        .child(skeleton(
                            "sk-1",
                            p,
                            SkeletonShape::Block,
                            rem(96.0),
                            rem(12.0),
                            rm,
                        ))
                        .child(skeleton(
                            "sk-2",
                            p,
                            SkeletonShape::Pill,
                            rem(48.0),
                            rem(16.0),
                            rm,
                        ))
                        .child(skeleton(
                            "sk-3",
                            p,
                            SkeletonShape::Card,
                            rem(64.0),
                            rem(24.0),
                            rm,
                        ))
                        .child(
                            panel_tab_close_button(
                                "tab-close",
                                p,
                                Icon::Terminal,
                                self.tab_hovered,
                                "Close tab",
                                rm,
                            )
                            .on_hover(cx.listener(
                                |this, hovered: &bool, _, cx| {
                                    this.tab_hovered = *hovered;
                                    cx.notify();
                                },
                            )),
                        ),
                ),
        );

        let feedback_section = Self::section(
            p,
            "Alerts, Inputs, Sections & Surfaces",
            div()
                .flex()
                .flex_col()
                .gap(rem(10.0))
                .child(
                    collapsible_section_header(
                        "sec-demo",
                        p,
                        SectionTone::Muted,
                        "Pinned threads",
                        Some(self.section_open),
                        None,
                        rm,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.section_open = !this.section_open;
                        cx.notify();
                    })),
                )
                .when(self.section_open, |d| {
                    d.child(collapsible_content(
                        "sec-demo-body",
                        div()
                            .flex()
                            .gap(rem(10.0))
                            .child(
                                input_frame(p, InputSize::Default, InputState::Idle)
                                    .child(icon(Icon::Search, rem(14.0), p.muted_foreground))
                                    .child(
                                        div().text_color(rgba(p.placeholder)).child("Idle input"),
                                    ),
                            )
                            .child(
                                input_frame(p, InputSize::Default, InputState::Focused)
                                    .child("Focused input"),
                            )
                            .child(
                                input_frame(p, InputSize::Default, InputState::Invalid)
                                    .child("Invalid input"),
                            ),
                        rm,
                    ))
                })
                .child(alert(
                    "gal-alert-info",
                    p,
                    AlertVariant::Info,
                    Some(Icon::Info),
                    "Connected to Codex App Server",
                    Some("Using version-matched stdio protocol 0.172.0.".into()),
                    None,
                ))
                .child(alert(
                    "gal-alert-warn",
                    p,
                    AlertVariant::Warning,
                    Some(Icon::TriangleAlert),
                    "Rate limits may be stale",
                    None,
                    None,
                ))
                .child(alert(
                    "gal-alert-err",
                    p,
                    AlertVariant::Error,
                    Some(Icon::CircleAlert),
                    "Turn interrupted",
                    Some("Partial streamed output was retained.".into()),
                    None,
                ))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(rem(12.0))
                        .child(
                            popover_surface(p)
                                .p(rem(12.0))
                                .child(div().text_size(TypeScale::XS).child("Popover surface")),
                        )
                        .child(
                            dialog_surface(p)
                                .p(rem(12.0))
                                .child(div().text_size(TypeScale::XS).child("Dialog surface")),
                        )
                        .child(tooltip_surface(p, "Tooltip surface"))
                        .child(card(p).flex_1().child(empty_state(
                            p,
                            EmptySize::Compact,
                            Some(Icon::MessageSquare),
                            "Ready for M2",
                            "Shell, titlebar, and sidebar build on these primitives.",
                            None,
                        ))),
                ),
        );

        let icons_section = Self::section(
            p,
            "Bundled Lucide Icons (52 SVGs, ISC)",
            card(p).p(rem(16.0)).child(
                div().flex().flex_wrap().gap(rem(10.0)).children(
                    Icon::ALL
                        .iter()
                        .map(|&ic| icon(ic, rem(16.0), p.muted_foreground)),
                ),
            ),
        );

        div()
            .id("design-gallery-root")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgba(p.background))
            .text_color(rgba(p.foreground))
            .font_family(FONT_SANS)
            .child(header)
            .child(
                div()
                    .id("design-gallery-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(rem(20.0))
                    .flex()
                    .flex_col()
                    .gap(rem(24.0))
                    .child(palette_section)
                    .child(type_section)
                    .child(buttons_section)
                    .child(badges_kbd_section)
                    .child(feedback_section)
                    .child(icons_section),
            )
    }
}
