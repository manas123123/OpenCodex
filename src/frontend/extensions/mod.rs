//! Skills, Plugins & MCP Extensions Manager (`ShellRoute::Extensions`).
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/settings/SettingsGroup.tsx`
//! - `apps/web/src/components/settings/SettingsItemRow.tsx`

pub(crate) mod model;

use gpui::{AnyElement, Context, Div, SharedString, Stateful, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{animated_chevron, animated_swap, spring_bg_layer, step_in_block},
    primitives::{
        BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, EmptySize, InputSize, InputState,
        SwitchSize, SwitchState, badge, button, collapsible_content, empty_state, input_frame,
        switch,
    },
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use model::ExtensionsTab;

/// Renders the Skills, Plugins & MCP manager screen.
pub(crate) fn extensions_view(
    shell: &AppShell,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Stateful<Div> {
    let counts = [
        shell.extensions.skills.len(),
        shell.extensions.plugins.len(),
        shell.extensions.mcp_servers.len(),
    ];

    let track = with_alpha(p.input, if p.is_dark { 0x2E } else { 0x66 });
    let active_bg = if p.is_dark {
        with_alpha(p.foreground, 0x1A)
    } else {
        p.card
    };

    let mut tabs = div()
        .p(px(2.0))
        .rounded(Radius::LG)
        .bg(rgba(track))
        .flex()
        .items_center()
        .gap(px(2.0));

    let rm = shell.state.prefs.reduced_motion;
    for (idx, tab) in ExtensionsTab::ALL.into_iter().enumerate() {
        let active = shell.extensions.active_tab == tab;
        let focus_ring = p.focus_ring_inset();
        tabs = tabs.child(
            div()
                .id(("ext-tab", idx))
                .role(gpui::Role::Button)
                .aria_label(tab.label())
                .relative()
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .h(rem(26.0))
                .px(rem(10.0))
                .rounded(Radius::MD)
                .flex()
                .items_center()
                .gap(rem(6.0))
                .text_size(TypeScale::XS)
                .font_weight(if active {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(if active {
                    p.foreground
                } else {
                    p.muted_foreground
                }))
                .child(spring_bg_layer(
                    ("ext-tab-bg", idx),
                    Radius::MD,
                    active,
                    0x0000_0000,
                    active_bg,
                    rm,
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.extensions.active_tab = tab;
                    cx.notify();
                }))
                .child(tab.label())
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(TypeScale::XS3)
                        .text_color(rgba(p.muted_foreground))
                        .child(format!("{}", counts[idx])),
                ),
        );
    }

    let tab_tag: usize = match shell.extensions.active_tab {
        ExtensionsTab::Skills => 0,
        ExtensionsTab::Plugins => 1,
        ExtensionsTab::Mcp => 2,
    };
    let list_body: AnyElement = match shell.extensions.active_tab {
        ExtensionsTab::Skills => skills_list(shell, cx, p),
        ExtensionsTab::Plugins => plugins_list(shell, cx, p),
        ExtensionsTab::Mcp => mcp_list(shell, cx, p),
    };
    let animated_list = step_in_block(("ext-tab-body", tab_tag), list_body, 4.0, rm);

    div()
        .id("extensions-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .bg(rgba(p.background))
        .px(rem(24.0))
        .py(rem(24.0))
        .child(
            div()
                .mx_auto()
                .w_full()
                .max_w(rem(760.0))
                .flex()
                .flex_col()
                .gap(rem(18.0))
                // Header row
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(rem(3.0))
                                .child(
                                    div()
                                        .text_size(TypeScale::XL)
                                        .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                                        .text_color(rgba(p.foreground))
                                        .child("Skills, Plugins & MCP"),
                                )
                                .child(
                                    div()
                                        .text_size(TypeScale::XS)
                                        .text_color(rgba(p.muted_foreground))
                                        .child("Manage workspace skills, installed plugins, and MCP tool servers."),
                                ),
                        )
                        .child(
                            button(
                                "ext-refresh-btn",
                                p,
                                ButtonVariant::Outline,
                                ButtonSize::Xs,
                                Some("Refresh"),
                                Some(Icon::RefreshCw),
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_extensions_view(cx);
                            })),
                        ),
                )
                // Tabs + Search bar
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(rem(12.0))
                        .child(tabs)
                        .child(
                            div().w(rem(240.0)).child(
                                input_frame(p, InputSize::Compact, InputState::Idle)
                                    .child(icon(Icon::Search, rem(13.0), p.muted_foreground))
                                    .child(shell.extensions_search_input.clone()),
                            ),
                        ),
                )
                .child(animated_list),
        )
}

fn grouped_rows(p: &Palette, rows: Vec<Div>) -> Div {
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

fn skills_list(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> AnyElement {
    let rm = shell.state.prefs.reduced_motion;
    let skills = shell.extensions.filtered_skills();
    if skills.is_empty() {
        return empty_state(
            p,
            EmptySize::Compact,
            Some(Icon::Sparkles),
            "No matching skills",
            "Try clearing your search or refreshing workspace skills.",
            None,
        )
        .into_any_element();
    }

    let mut rows = Vec::with_capacity(skills.len());
    for (idx, skill) in skills.into_iter().enumerate() {
        let id = skill.id.clone();
        rows.push(
            div()
                .w_full()
                .px(rem(16.0))
                .py(rem(12.0))
                .flex()
                .items_center()
                .gap(rem(12.0))
                .child(icon(Icon::Sparkles, rem(16.0), p.muted_foreground))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(6.0))
                                .child(
                                    div()
                                        .text_size(TypeScale::SM)
                                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                                        .text_color(rgba(p.foreground))
                                        .child(skill.name.clone()),
                                )
                                .child(animated_swap(
                                    SharedString::from(format!(
                                        "skill-badge-{idx}-{}",
                                        skill.enabled
                                    )),
                                    badge(
                                        p,
                                        if skill.enabled {
                                            BadgeVariant::Success
                                        } else {
                                            BadgeVariant::Outline
                                        },
                                        BadgeSize::Sm,
                                        if skill.enabled { "Enabled" } else { "Disabled" },
                                        None,
                                    ),
                                    rm,
                                )),
                        )
                        .child(
                            div()
                                .text_size(TypeScale::XS)
                                .text_color(rgba(p.muted_foreground))
                                .child(skill.description.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .font_family(FONT_MONO)
                                .text_size(TypeScale::XS3)
                                .text_color(rgba(p.muted_foreground))
                                .child(skill.path.clone()),
                        ),
                )
                .child(
                    switch(
                        ("ext-skill-sw", idx),
                        p,
                        SwitchSize::Default,
                        if skill.enabled {
                            SwitchState::On
                        } else {
                            SwitchState::Off
                        },
                        "Toggle skill",
                        false,
                        rm,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_skill_entry(&id, cx);
                    })),
                ),
        );
    }

    grouped_rows(p, rows).into_any_element()
}

fn plugins_list(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> AnyElement {
    let plugins = shell.extensions.filtered_plugins();
    if plugins.is_empty() {
        return empty_state(
            p,
            EmptySize::Compact,
            Some(Icon::Plug),
            "No matching plugins",
            "Try clearing your search or refreshing plugin marketplaces.",
            None,
        )
        .into_any_element();
    }

    let mut rows = Vec::with_capacity(plugins.len());
    for (idx, plugin) in plugins.into_iter().enumerate() {
        let id = plugin.id.clone();
        let (st_var, st_label) = if plugin.enabled {
            (BadgeVariant::Success, "Enabled")
        } else if plugin.installed {
            (BadgeVariant::Info, "Installed")
        } else if plugin.requires_auth {
            (BadgeVariant::Warning, "Auth required")
        } else {
            (BadgeVariant::Outline, "Available")
        };

        let action_el: AnyElement = if plugin.installed {
            button(
                ("ext-plugin-rm", idx),
                p,
                ButtonVariant::DestructiveOutline,
                ButtonSize::Xs,
                Some("Uninstall"),
                None,
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.request_uninstall_plugin(&id, cx);
            }))
            .into_any_element()
        } else if plugin.requires_auth {
            button(
                ("ext-plugin-auth", idx),
                p,
                ButtonVariant::Outline,
                ButtonSize::Xs,
                Some("Sign in required"),
                Some(Icon::Lock),
                true,
            )
            .into_any_element()
        } else {
            button(
                ("ext-plugin-add", idx),
                p,
                ButtonVariant::Default,
                ButtonSize::Xs,
                Some("Install"),
                Some(Icon::Plus),
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.install_plugin_entry(&id, cx);
            }))
            .into_any_element()
        };

        rows.push(
            div()
                .w_full()
                .px(rem(16.0))
                .py(rem(12.0))
                .flex()
                .items_center()
                .gap(rem(12.0))
                .child(icon(Icon::Plug, rem(16.0), p.muted_foreground))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(6.0))
                                .child(
                                    div()
                                        .text_size(TypeScale::SM)
                                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                                        .text_color(rgba(p.foreground))
                                        .child(plugin.name.clone()),
                                )
                                .child(animated_swap(
                                    SharedString::from(format!("plugin-badge-{idx}-{st_label}")),
                                    badge(p, st_var, BadgeSize::Sm, st_label, None),
                                    shell.state.prefs.reduced_motion,
                                ))
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(TypeScale::XS3)
                                        .text_color(rgba(p.muted_foreground))
                                        .child(plugin.marketplace.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(TypeScale::XS)
                                .text_color(rgba(p.muted_foreground))
                                .child(plugin.description.clone()),
                        ),
                )
                .child(action_el),
        );
    }

    grouped_rows(p, rows).into_any_element()
}

fn mcp_list(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> AnyElement {
    let servers = shell.extensions.filtered_mcp();
    if servers.is_empty() {
        return empty_state(
            p,
            EmptySize::Compact,
            Some(Icon::Wrench),
            "No matching MCP servers",
            "Try clearing your search or check your Codex CLI MCP config.",
            None,
        )
        .into_any_element();
    }

    let rm = shell.state.prefs.reduced_motion;
    let mut rows = Vec::with_capacity(servers.len());
    for (idx, server) in servers.into_iter().enumerate() {
        let id = server.id.clone();
        let expanded = shell.extensions.expanded_mcp_id.as_deref() == Some(server.id.as_str());
        let ok = server.auth_status.eq_ignore_ascii_case("connected")
            || server.auth_status.eq_ignore_ascii_case("ready");
        let tool_count = server.tools.len();

        let focus_ring = p.focus_ring_inset();
        let row_label = format!("Toggle tools for {}", server.name);
        let mut row = div().w_full().flex().flex_col().child(
            div()
                .id(("ext-mcp-row", idx))
                .role(gpui::Role::Button)
                .aria_label(row_label)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .w_full()
                .px(rem(16.0))
                .py(rem(12.0))
                .flex()
                .items_center()
                .gap(rem(12.0))
                .hover(|s| s.bg(rgba(p.sidebar_row_hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.extensions.toggle_mcp_expanded(&id);
                    cx.notify();
                }))
                .child(icon(Icon::Wrench, rem(16.0), p.muted_foreground))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(6.0))
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(TypeScale::SM)
                                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                                        .text_color(rgba(p.foreground))
                                        .child(server.name.clone()),
                                )
                                .child(badge(
                                    p,
                                    if ok {
                                        BadgeVariant::Success
                                    } else {
                                        BadgeVariant::Warning
                                    },
                                    BadgeSize::Sm,
                                    server.auth_status.clone(),
                                    None,
                                )),
                        )
                        .child(
                            div()
                                .text_size(TypeScale::XS)
                                .text_color(rgba(p.muted_foreground))
                                .child(server.description.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(rem(6.0))
                        .text_size(TypeScale::XS2)
                        .text_color(rgba(p.muted_foreground))
                        .child(format!(
                            "{tool_count} tool{}",
                            if tool_count == 1 { "" } else { "s" }
                        ))
                        .child(animated_chevron(
                            SharedString::from(format!("ext-mcp-chev:{idx}")),
                            icon(Icon::ChevronDown, rem(13.0), p.muted_foreground),
                            expanded,
                            rm,
                        )),
                ),
        );

        if expanded && !server.tools.is_empty() {
            let mut chips = div()
                .px(rem(44.0))
                .pb(rem(12.0))
                .flex()
                .flex_wrap()
                .gap(rem(6.0));
            for tool in &server.tools {
                chips = chips.child(
                    div()
                        .px(rem(8.0))
                        .py(rem(3.0))
                        .rounded(Radius::MD)
                        .border_1()
                        .border_color(rgba(p.border))
                        .bg(rgba(p.code_background))
                        .font_family(FONT_MONO)
                        .text_size(TypeScale::XS2)
                        .text_color(rgba(p.code_foreground))
                        .child(tool.clone()),
                );
            }
            row = row.child(collapsible_content(
                SharedString::from(format!("ext-mcp-body:{idx}")),
                chips,
                rm,
            ));
        }

        rows.push(row);
    }

    grouped_rows(p, rows).into_any_element()
}
