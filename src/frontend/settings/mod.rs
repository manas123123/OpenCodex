//! Settings screen (`ShellRoute::Settings`) ported from T3 Code's settings layout.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/settings/SettingsSidebarNav.tsx`
//! - `apps/web/src/components/settings/SettingsGroup.tsx`
//! - `apps/web/src/components/settings/SettingsItemRow.tsx`

use gpui::{AnyElement, Context, Div, div, prelude::*, px, rgba};

use crate::frontend::{
    composer::{
        model::{ACCESS_DESCRIPTORS, effort_label},
        pickers::{access_icon, effort_glyph},
    },
    icons::{Icon, icon},
    motion::{animated_swap, spring_bg_layer, step_in_block},
    panels::RIGHT_PANEL_DEFAULT_WIDTH,
    primitives::{
        BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, SwitchSize, SwitchState, badge, button,
        icon_button, switch,
    },
    shell::AppShell,
    state::{
        ConnectionState, SIDEBAR_DEFAULT_WIDTH, ThemePreference, UI_SCALE_DEFAULT, UI_SCALE_MAX,
        UI_SCALE_MIN, UI_SCALE_STEP, project_display_name, project_key,
    },
    theme::{FONT_MONO, Palette, Radius, T3_REFERENCE_COMMIT, TypeScale, rem, with_alpha},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SettingsSection {
    #[default]
    Appearance,
    Composer,
    Workspace,
    About,
}

impl SettingsSection {
    pub(crate) const ALL: [Self; 4] = [
        Self::Appearance,
        Self::Composer,
        Self::Workspace,
        Self::About,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Composer => "Composer",
            Self::Workspace => "Workspace",
            Self::About => "About",
        }
    }

    pub(crate) const fn icon(self) -> Icon {
        match self {
            Self::Appearance => Icon::Sun,
            Self::Composer => Icon::SquarePen,
            Self::Workspace => Icon::Folder,
            Self::About => Icon::Info,
        }
    }
}

/// Full Settings layout with left section rail (`208px`) and divided `SettingsGroup` cards.
pub(crate) fn settings_view(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let mut nav = div()
        .w(rem(208.0))
        .h_full()
        .flex_shrink_0()
        .border_r_1()
        .border_color(rgba(p.border))
        .bg(rgba(if p.is_dark {
            with_alpha(p.sidebar, 0x99)
        } else {
            p.sidebar
        }))
        .p(rem(12.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .px(rem(8.0))
                .pb(rem(8.0))
                .text_size(TypeScale::XS2)
                .font_weight(TypeScale::WEIGHT_MEDIUM)
                .text_color(rgba(p.muted_foreground))
                .child("Settings"),
        );

    let rm = shell.state.prefs.reduced_motion;
    for (idx, sec) in SettingsSection::ALL.into_iter().enumerate() {
        let active = shell.settings_section == sec;
        let hover_bg = p.sidebar_row_hover;
        let fg = if active {
            p.foreground
        } else {
            p.muted_foreground
        };
        let focus_ring = p.focus_ring_inset();
        nav = nav.child(
            div()
                .id(("settings-nav", idx))
                .role(gpui::Role::Button)
                .aria_label(sec.label())
                .relative()
                .h(rem(30.0))
                .px(rem(8.0))
                .rounded(Radius::MD)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .flex()
                .items_center()
                .gap(rem(8.0))
                .text_size(TypeScale::XS)
                .font_weight(if active {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(fg))
                .child(spring_bg_layer(
                    ("settings-nav-bg", idx),
                    Radius::MD,
                    active,
                    0x0000_0000,
                    p.sidebar_row_selected,
                    rm,
                ))
                .when(!active, |el| el.hover(move |s| s.bg(rgba(hover_bg))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_section = sec;
                    cx.notify();
                }))
                .child(icon(sec.icon(), rem(14.0), fg))
                .child(sec.label()),
        );
    }

    let sec_tag: usize = match shell.settings_section {
        SettingsSection::Appearance => 0,
        SettingsSection::Composer => 1,
        SettingsSection::Workspace => 2,
        SettingsSection::About => 3,
    };
    let content: AnyElement = match shell.settings_section {
        SettingsSection::Appearance => appearance_section(shell, cx, p).into_any_element(),
        SettingsSection::Composer => composer_section(shell, cx, p).into_any_element(),
        SettingsSection::Workspace => workspace_section(shell, cx, p).into_any_element(),
        SettingsSection::About => about_section(shell, cx, p).into_any_element(),
    };
    let animated_content = step_in_block(("settings-tab-body", sec_tag), content, 4.0, rm);

    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_row()
        .bg(rgba(p.background))
        .child(nav)
        .child(
            div()
                .id("settings-content-scroll")
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .px(rem(28.0))
                .py(rem(24.0))
                .child(
                    div()
                        .mx_auto()
                        .w_full()
                        .max_w(rem(680.0))
                        .flex()
                        .flex_col()
                        .gap(rem(20.0))
                        .child(animated_content),
                ),
        )
}

fn section_heading(p: &Palette, title: &'static str, subtitle: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(rem(3.0))
        .child(
            div()
                .text_size(TypeScale::XL)
                .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                .text_color(rgba(p.foreground))
                .child(title),
        )
        .child(
            div()
                .text_size(TypeScale::XS)
                .text_color(rgba(p.muted_foreground))
                .child(subtitle),
        )
}

/// Divided card matching `SettingsGroup.tsx` (`rounded-xl border border-border/60 bg-card/40`).
fn settings_group(p: &Palette, rows: Vec<Div>) -> Div {
    let mut group = div()
        .w_full()
        .rounded(Radius::XL)
        .border_1()
        .border_color(rgba(p.border))
        .bg(rgba(if p.is_dark {
            with_alpha(p.card, 0xCC)
        } else {
            p.card
        }))
        .overflow_hidden()
        .flex()
        .flex_col();

    for (idx, row) in rows.into_iter().enumerate() {
        if idx > 0 {
            group = group.child(div().w_full().h(px(1.0)).bg(rgba(p.border)));
        }
        group = group.child(row);
    }
    group
}

fn setting_row(
    p: &Palette,
    title: impl Into<String>,
    description: impl Into<String>,
    control: impl IntoElement,
) -> Div {
    div()
        .w_full()
        .px(rem(16.0))
        .py(rem(13.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(rem(16.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(TypeScale::SM)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(p.foreground))
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.muted_foreground))
                        .child(description.into()),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

fn appearance_section(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let theme_pref = shell.state.prefs.theme;
    let track = with_alpha(p.input, if p.is_dark { 0x2E } else { 0x66 });
    let active_bg = if p.is_dark {
        with_alpha(p.foreground, 0x1A)
    } else {
        p.card
    };

    let mut theme_seg = div()
        .p(px(2.0))
        .rounded(Radius::LG)
        .bg(rgba(track))
        .flex()
        .items_center()
        .gap(px(2.0));

    let rm = shell.state.prefs.reduced_motion;
    for (idx, pref, label, ic) in [
        (0usize, ThemePreference::Dark, "Dark", Icon::Moon),
        (1, ThemePreference::Light, "Light", Icon::Sun),
        (2, ThemePreference::System, "System", Icon::Monitor),
    ] {
        let selected = theme_pref == pref;
        let focus_ring = p.focus_ring_inset();
        theme_seg = theme_seg.child(
            div()
                .id(("set-theme", idx))
                .role(gpui::Role::Button)
                .aria_label(label)
                .relative()
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .h(rem(24.0))
                .px(rem(9.0))
                .rounded(Radius::MD)
                .flex()
                .items_center()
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
                    ("set-theme-bg", idx),
                    Radius::MD,
                    selected,
                    0x0000_0000,
                    active_bg,
                    rm,
                ))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_theme_preference(pref, window, cx);
                }))
                .child(icon(
                    ic,
                    rem(12.0),
                    if selected {
                        p.foreground
                    } else {
                        p.muted_foreground
                    },
                ))
                .child(label),
        );
    }

    let scale = shell.state.prefs.ui_scale_percent;
    let layout_modified = shell.state.prefs.left_width != SIDEBAR_DEFAULT_WIDTH
        || shell.right_panel.width != RIGHT_PANEL_DEFAULT_WIDTH;

    let scale_controls = div()
        .flex()
        .items_center()
        .gap(rem(6.0))
        .child(
            icon_button(
                "set-zoom-out",
                p,
                ButtonVariant::Outline,
                ButtonSize::IconXs,
                Icon::ZoomOut,
                "Zoom out (Ctrl+-)",
                scale <= UI_SCALE_MIN,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.adjust_ui_scale(-UI_SCALE_STEP, window, cx);
            })),
        )
        .child(animated_swap(
            ("set-zoom-val", usize::from(scale)),
            div()
                .min_w(rem(44.0))
                .flex()
                .justify_center()
                .font_family(FONT_MONO)
                .text_size(TypeScale::XS)
                .text_color(rgba(p.foreground))
                .child(format!("{scale}%")),
            rm,
        ))
        .child(
            icon_button(
                "set-zoom-in",
                p,
                ButtonVariant::Outline,
                ButtonSize::IconXs,
                Icon::ZoomIn,
                "Zoom in (Ctrl+=)",
                scale >= UI_SCALE_MAX,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.adjust_ui_scale(UI_SCALE_STEP, window, cx);
            })),
        )
        .child(
            button(
                "set-zoom-reset",
                p,
                ButtonVariant::Ghost,
                ButtonSize::Xs,
                Some("Reset"),
                None,
                scale == UI_SCALE_DEFAULT,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.reset_ui_scale(window, cx);
            })),
        );

    div()
        .flex()
        .flex_col()
        .gap(rem(16.0))
        .child(section_heading(
            p,
            "Appearance",
            "Theme palette, motion preferences, and panel geometry.",
        ))
        .child(settings_group(
            p,
            vec![
                setting_row(
                    p,
                    "Color theme",
                    "Matches T3 Code's true-black dark canvas and zinc light theme.",
                    theme_seg,
                ),
                setting_row(
                    p,
                    "Reduced motion",
                    "Disable slide, fade, and pulse transitions across overlays and switches.",
                    switch(
                        "set-reduced-motion",
                        p,
                        SwitchSize::Default,
                        if rm {
                            SwitchState::On
                        } else {
                            SwitchState::Off
                        },
                        "Toggle reduced motion",
                        false,
                        rm,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_reduced_motion(cx);
                    })),
                ),
                setting_row(
                    p,
                    "Interface scale",
                    "Scales typography, spacing, and controls via root rem size (80%–150%).",
                    scale_controls,
                ),
                setting_row(
                    p,
                    "Reset panel widths",
                    format!(
                        "Sidebar {}px · Right panel {}px (defaults {}px / {}px).",
                        shell.state.prefs.left_width,
                        shell.right_panel.width,
                        SIDEBAR_DEFAULT_WIDTH,
                        RIGHT_PANEL_DEFAULT_WIDTH
                    ),
                    button(
                        "set-reset-layout",
                        p,
                        ButtonVariant::Outline,
                        ButtonSize::Xs,
                        Some("Reset"),
                        None,
                        !layout_modified,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reset_panel_layout(cx);
                    })),
                ),
            ],
        ))
}

fn composer_section(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let rm = shell.state.prefs.reduced_motion;
    let enter_sends = shell.composer.enter_sends;
    let active_model = shell.composer.active_model();
    let efforts = active_model.map(|m| m.efforts.clone()).unwrap_or_default();
    let active_effort = shell.composer.selected_effort.clone();
    let active_access = shell.composer.access;

    let mut model_chips = div().flex().flex_wrap().justify_end().gap(rem(4.0));
    for (idx, entry) in shell.composer.catalog.iter().enumerate() {
        let selected = entry.id == shell.composer.selected_model;
        let model_id = entry.id.clone();
        model_chips = model_chips.child(
            button(
                ("set-model", idx),
                p,
                if selected {
                    ButtonVariant::Default
                } else {
                    ButtonVariant::Outline
                },
                ButtonSize::Xs,
                Some(&entry.short_name),
                None,
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.composer.select_model(&model_id);
                cx.notify();
            })),
        );
    }

    let mut effort_chips = div().flex().flex_wrap().justify_end().gap(rem(4.0));
    for (idx, effort) in efforts.iter().enumerate() {
        let selected = effort == &active_effort;
        let effort_owned = effort.clone();
        let focus_ring = p.focus_ring_inset();
        effort_chips = effort_chips.child(
            div()
                .id(("set-effort", idx))
                .role(gpui::Role::Button)
                .aria_label(effort_label(effort))
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .relative()
                .h(rem(26.0))
                .px(rem(8.0))
                .rounded(Radius::LG)
                .border_1()
                .border_color(rgba(if selected { p.primary } else { p.border }))
                .flex()
                .items_center()
                .gap(rem(5.0))
                .text_size(TypeScale::XS2)
                .font_weight(if selected {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(p.foreground))
                .child(spring_bg_layer(
                    ("set-effort-bg", idx),
                    Radius::LG,
                    selected,
                    0x0000_0000,
                    with_alpha(p.primary, if p.is_dark { 0x24 } else { 0x14 }),
                    rm,
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.composer.select_effort(&effort_owned);
                    cx.notify();
                }))
                .child(effort_glyph(
                    &format!("set-eff-{effort}"),
                    &efforts,
                    effort,
                    p,
                    shell.state.prefs.reduced_motion,
                ))
                .child(effort_label(effort)),
        );
    }

    let mut access_chips = div().flex().flex_wrap().justify_end().gap(rem(4.0));
    for (idx, desc) in ACCESS_DESCRIPTORS.iter().enumerate() {
        let mode = desc.mode;
        let selected = mode == active_access;
        access_chips = access_chips.child(
            button(
                ("set-access", idx),
                p,
                if selected {
                    ButtonVariant::Default
                } else {
                    ButtonVariant::Outline
                },
                ButtonSize::Xs,
                Some(desc.short_label),
                Some(access_icon(mode)),
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.composer.access = mode;
                cx.notify();
            })),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(rem(16.0))
        .child(section_heading(
            p,
            "Composer",
            "Prompt submission behavior, default model, reasoning effort, and permissions.",
        ))
        .child(settings_group(
            p,
            vec![
                setting_row(
                    p,
                    "Enter sends message",
                    "When off, use Ctrl+Enter to send and Enter to insert a newline.",
                    switch(
                        "set-enter-sends",
                        p,
                        SwitchSize::Default,
                        if enter_sends {
                            SwitchState::On
                        } else {
                            SwitchState::Off
                        },
                        "Toggle Enter sends message",
                        false,
                        rm,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.composer.enter_sends = !this.composer.enter_sends;
                        let val = this.composer.enter_sends;
                        this.composer_editor
                            .update(cx, |e, _| e.set_enter_sends(val));
                        cx.notify();
                    })),
                ),
                setting_row(
                    p,
                    "Default model",
                    "Used for new threads and when no per-thread override exists.",
                    model_chips,
                ),
                setting_row(
                    p,
                    "Reasoning effort",
                    "Controls how deeply supported models reason before responding.",
                    effort_chips,
                ),
                setting_row(
                    p,
                    "Default permissions",
                    "Sandbox and approval policy requested for new Codex turns.",
                    access_chips,
                ),
            ],
        ))
}

fn workspace_section(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let mut rows: Vec<Div> = Vec::new();

    if shell.state.prefs.projects.is_empty() {
        rows.push(setting_row(
            p,
            "No tracked folders",
            "Add a project folder to group conversations in the sidebar.",
            button(
                "set-add-first-project",
                p,
                ButtonVariant::Outline,
                ButtonSize::Xs,
                Some("Add folder"),
                Some(Icon::Plus),
                false,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.prompt_add_project(window, cx);
            })),
        ));
    } else {
        for (idx, path) in shell.state.prefs.projects.iter().enumerate() {
            let key = project_key(path);
            let name = project_display_name(path);
            let full = path.to_string_lossy().into_owned();
            rows.push(setting_row(
                p,
                name,
                full,
                icon_button(
                    ("set-rm-proj", idx),
                    p,
                    ButtonVariant::GhostDestructive,
                    ButtonSize::IconXs,
                    Icon::Trash,
                    "Remove folder",
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.prefs.projects.retain(|p| project_key(p) != key);
                    if this.state.scoped_project_key.as_deref() == Some(key.as_str()) {
                        this.state.scoped_project_key = None;
                    }
                    this.save_prefs(cx);
                })),
            ));
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(rem(16.0))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(rem(12.0))
                .child(section_heading(
                    p,
                    "Workspace",
                    "Project folders shown in the Open Codex sidebar.",
                ))
                .child(
                    button(
                        "set-add-project",
                        p,
                        ButtonVariant::Outline,
                        ButtonSize::Xs,
                        Some("Add folder"),
                        Some(Icon::Plus),
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.prompt_add_project(window, cx);
                    })),
                ),
        )
        .child(settings_group(p, rows))
}

fn about_section(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let (conn_variant, conn_label) = match &shell.state.connection {
        ConnectionState::Connected => (BadgeVariant::Success, "Connected"),
        ConnectionState::Connecting => (BadgeVariant::Warning, "Connecting"),
        ConnectionState::Disconnected(_) => (BadgeVariant::Error, "Disconnected"),
    };
    let short_commit = &T3_REFERENCE_COMMIT[..12];

    div()
        .flex()
        .flex_col()
        .gap(rem(16.0))
        .child(section_heading(
            p,
            "About & Diagnostics",
            "Client version, protocol target, and third-party license notices.",
        ))
        .child(settings_group(
            p,
            vec![
                setting_row(
                    p,
                    "Open Codex",
                    "Native Rust + GPUI 0.3.0 desktop client for OpenAI Codex CLI.",
                    badge(p, conn_variant, BadgeSize::Default, conn_label, None),
                ),
                setting_row(
                    p,
                    "Codex CLI protocol target",
                    "Structured JSON-RPC stdio app-server integration (Phase 2).",
                    div()
                        .font_family(FONT_MONO)
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.foreground))
                        .child("codex-cli 0.172.0"),
                ),
                setting_row(
                    p,
                    "Design reference commit",
                    "pingdotgg/t3code (MIT License) pinned for consistent UI porting.",
                    div()
                        .font_family(FONT_MONO)
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.muted_foreground))
                        .child(short_commit.to_owned()),
                ),
                setting_row(
                    p,
                    "Keyboard shortcuts",
                    "View navigation, panel, zoom, and composer shortcuts.",
                    button(
                        "about-open-shortcuts",
                        p,
                        ButtonVariant::Outline,
                        ButtonSize::Xs,
                        Some("View shortcuts"),
                        Some(Icon::Code),
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shortcuts_open = true;
                        cx.notify();
                    })),
                ),
                setting_row(
                    p,
                    "Third-party attributions",
                    "See THIRD_PARTY_NOTICES.md in the repository root.",
                    div()
                        .flex()
                        .items_center()
                        .gap(rem(6.0))
                        .child(badge(
                            p,
                            BadgeVariant::Outline,
                            BadgeSize::Sm,
                            "Lucide ISC",
                            None,
                        ))
                        .child(badge(
                            p,
                            BadgeVariant::Outline,
                            BadgeSize::Sm,
                            "Inter & Geist OFL",
                            None,
                        )),
                ),
            ],
        ))
}
