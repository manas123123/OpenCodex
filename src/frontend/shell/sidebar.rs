//! Full-height T3 Code Sidebar (`SidebarChromeHeader`, `SidebarThreadHeader`,
//! `SidebarProjectFolderHeader`, `SidebarThreadRow`, `SidebarChromeFooter`).
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/sidebar/SidebarChrome.tsx`
//! - `apps/web/src/components/sidebar/SidebarThreadHeader.tsx`
//! - `apps/web/src/components/sidebar/SidebarProjectFolderHeader.tsx`
//! - `apps/web/src/components/sidebar/SidebarThreadRow.tsx`
//! - `apps/web/src/components/ui/sidebar.tsx`

use gpui::{
    AnimationExt, Context, Div, Focusable, SharedString, Window, WindowControlArea, div,
    linear_color_stop, linear_gradient, prelude::*, px, rgba,
};

use crate::{
    codex::ThreadSummary,
    frontend::{
        icons::{Icon, brand_mark, icon},
        motion::{Springs, animated_chevron, spring_bool, step_in, step_in_block},
        primitives::{
            AlertVariant, ButtonSize, ButtonVariant, EmptySize, SectionTone, SkeletonShape,
            SpinnerSize, alert, button, collapsible_content, collapsible_section_header,
            empty_state, icon_button, skeleton, spinner, status_dot,
        },
        state::{ConnectionState, FolderDot, ShellRoute, ThreadStatus},
        theme::{Layout, Palette, Radius, TypeScale, rem, with_alpha},
        usage::model::UsageTone,
    },
};

use super::{AppShell, ThreadMenuAnchor};

pub(super) fn sidebar(
    shell: &AppShell,
    window: &Window,
    cx: &mut Context<AppShell>,
    p: &Palette,
    visible: bool,
) -> Div {
    let width = rem(f32::from(shell.state.prefs.left_width));
    let rm = shell.state.prefs.reduced_motion;
    // Pause repeating indicators (spinner, status dot, skeleton) while docked sidebar is collapsed
    // or when the window itself is minimized/hidden/cloaked.
    let live_reduced = shell.effective_reduced_motion() || !visible;
    let model = shell.state.sidebar_model();
    let has_query = !shell.state.search_query.trim().is_empty();
    let search_focused = shell.search_input.focus_handle(cx).is_focused(window);

    // 1. SidebarChromeHeader (`h-[52px]`, brand mark + history back/forward + collapse toggle).
    let chrome_header = div()
        .h(Layout::TOPBAR_HEIGHT)
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(rem(6.0))
        .pl(rem(10.0))
        .pr(rem(10.0))
        .child(
            icon_button(
                "sidebar-collapse-btn",
                p,
                ButtonVariant::Ghost,
                ButtonSize::IconSm,
                Icon::PanelLeftClose,
                "Hide sidebar",
                false,
            )
            .on_click(cx.listener(|this, _, window, cx| this.toggle_sidebar(window, cx))),
        )
        .child(
            div()
                .id("sidebar-brand-home")
                .role(gpui::Role::Button)
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(rem(7.0))
                .px(rem(4.0))
                .py(rem(2.0))
                .rounded(Radius::MD)
                .cursor_pointer()
                .on_click(cx.listener(|this, _, window, cx| this.start_new_thread(window, cx)))
                .child(brand_mark(18.0, p))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(rem(3.0))
                        .text_size(TypeScale::SM)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .child(div().text_color(rgba(p.sidebar_foreground)).child("Open"))
                        .child(
                            div()
                                .text_color(rgba(p.sidebar_muted_foreground))
                                .child("Codex"),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(2.0))
                .child(
                    icon_button(
                        "nav-back",
                        p,
                        ButtonVariant::Ghost,
                        ButtonSize::IconXs,
                        Icon::ArrowLeft,
                        "Go back",
                        !shell.state.can_go_back(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
                )
                .child(
                    icon_button(
                        "nav-forward",
                        p,
                        ButtonVariant::Ghost,
                        ButtonSize::IconXs,
                        Icon::ArrowRight,
                        "Go forward",
                        !shell.state.can_go_forward(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.go_forward(cx))),
                ),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag),
        );

    // 2. SidebarThreadHeader (`p-2`, borderless subtle search beside filter + SquarePen).
    let search_rest_bg = rgba(0x0000_0000);
    let search_focus_bg = rgba(p.sidebar_row_hover);
    let search_ring = p.focus_ring_inset();
    let thread_header = div()
        .flex()
        .flex_col()
        .gap(rem(6.0))
        .px(Layout::SIDEBAR_CONTENT_INSET)
        .pb(rem(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(rem(4.0))
                .child(
                    div()
                        .id("sidebar-search-box")
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .h(rem(32.0))
                        .items_center()
                        .gap(rem(8.0))
                        .px(rem(8.0))
                        .rounded(Radius::MD)
                        .text_size(TypeScale::SM)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(p.sidebar_muted_foreground))
                        .when(search_focused, |d| d.shadow(search_ring.clone()))
                        .hover(|s| {
                            s.bg(rgba(p.sidebar_row_hover))
                                .text_color(rgba(p.sidebar_foreground))
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search_input.focus_handle(cx).focus(window, cx);
                        }))
                        .child(icon(Icon::Search, rem(15.0), p.sidebar_muted_foreground))
                        .child(shell.search_input.clone())
                        .when(has_query, |row| {
                            row.child(step_in(
                                "sidebar-search-clear-in",
                                icon_button(
                                    "sidebar-search-clear",
                                    p,
                                    ButtonVariant::GhostMuted,
                                    ButtonSize::IconMicro,
                                    Icon::X,
                                    "Clear search",
                                    false,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.clear_search(cx);
                                        cx.stop_propagation();
                                    },
                                )),
                                2.0,
                                rm,
                            ))
                        })
                        .with_spring(
                            "sidebar-search-focus",
                            spring_bool(Springs::SNAPPY, search_focused, rm),
                            move |el, phase| {
                                el.bg(phase.interpolate_clamped(search_rest_bg, search_focus_bg))
                            },
                        ),
                )
                .child(
                    icon_button(
                        "sidebar-project-scope",
                        p,
                        if shell.state.scoped_project_key.is_some() || shell.scope_menu_open {
                            ButtonVariant::Secondary
                        } else {
                            ButtonVariant::GhostMuted
                        },
                        ButtonSize::IconSm,
                        Icon::ListFilter,
                        "Filter or add projects",
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.scope_menu_open = !this.scope_menu_open;
                        this.thread_menu_target = None;
                        this.scenario_menu_open = false;
                        cx.notify();
                    })),
                )
                .child(
                    icon_button(
                        "sidebar-new-thread",
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::IconSm,
                        Icon::SquarePen,
                        "New thread",
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.start_new_thread(window, cx))),
                ),
        )
        .when_some(model.scoped_project_name.clone(), |col, scope_name| {
            col.child(step_in(
                "sidebar-clear-scope-in",
                div().flex().px(rem(4.0)).child(
                    button(
                        "sidebar-clear-scope",
                        p,
                        ButtonVariant::Outline,
                        ButtonSize::Xs,
                        Some(&scope_name),
                        Some(Icon::ListFilter),
                        false,
                    )
                    .child(icon(Icon::X, rem(12.0), p.muted_foreground))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.scoped_project_key = None;
                        cx.notify();
                    })),
                ),
                3.0,
                rm,
            ))
        });

    // 3. Scrollable list with T3 Code's 0.75rem top/bottom scroll-fade overlays.
    let mut list = div()
        .id("sidebar-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(Layout::SIDEBAR_CONTENT_INSET)
        .py(rem(6.0))
        .flex()
        .flex_col()
        .gap(rem(2.0));

    if let ConnectionState::Disconnected(reason) = &shell.state.connection {
        list = list.child(step_in_block(
            "sidebar-disc-in",
            div().mb(rem(6.0)).child(alert(
                "sidebar-disconnected-alert",
                p,
                AlertVariant::Error,
                Some(Icon::CircleAlert),
                "Codex disconnected",
                Some(reason.clone()),
                None,
            )),
            4.0,
            rm,
        ));
    } else if shell.state.loading_threads && shell.state.threads.is_empty() {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .gap(rem(8.0))
                .px(rem(6.0))
                .py(rem(6.0))
                .child(skeleton(
                    "sk-sb-1",
                    p,
                    SkeletonShape::Block,
                    rem(140.0),
                    rem(16.0),
                    live_reduced,
                ))
                .child(skeleton(
                    "sk-sb-2",
                    p,
                    SkeletonShape::Block,
                    rem(210.0),
                    rem(32.0),
                    live_reduced,
                ))
                .child(skeleton(
                    "sk-sb-3",
                    p,
                    SkeletonShape::Block,
                    rem(188.0),
                    rem(32.0),
                    live_reduced,
                ))
                .child(skeleton(
                    "sk-sb-4",
                    p,
                    SkeletonShape::Block,
                    rem(164.0),
                    rem(32.0),
                    live_reduced,
                )),
        );
    }

    if !model.pinned.is_empty() {
        let expanded = !shell.state.pinned_collapsed;
        list = list.child(
            collapsible_section_header(
                "sidebar-pinned-header",
                p,
                SectionTone::Muted,
                "Pinned",
                Some(expanded),
                None,
                rm,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.pinned_collapsed = !this.state.pinned_collapsed;
                cx.notify();
            })),
        );
        if expanded {
            list = list.child(collapsible_content(
                "sidebar-pinned-list",
                div().flex().flex_col().gap(px(2.0)).mb(rem(4.0)).children(
                    model.pinned.iter().enumerate().map(|(i, thread)| {
                        thread_row(shell, ("pin", i), thread, true, cx, p, live_reduced)
                    }),
                ),
                rm,
            ));
        }
    }

    if model.total_matches == 0 && !shell.state.loading_threads {
        if has_query {
            list = list.child(step_in_block(
                "sidebar-empty-search-in",
                empty_state(
                    p,
                    EmptySize::Compact,
                    Some(Icon::Search),
                    "No matches",
                    "No recent thread titles matched your search.",
                    Some(
                        button(
                            "sidebar-empty-clear",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Xs,
                            Some("Clear search"),
                            None,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.clear_search(cx)))
                        .into_any_element(),
                    ),
                ),
                4.0,
                rm,
            ));
        } else if shell.state.connection.is_connected() && model.projects.is_empty() {
            list = list.child(step_in_block(
                "sidebar-empty-proj-in",
                empty_state(
                    p,
                    EmptySize::Compact,
                    Some(Icon::MessageSquare),
                    "No projects yet",
                    "Add a project folder to start working with Codex.",
                    Some(
                        button(
                            "sidebar-empty-add",
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Xs,
                            Some("Add project"),
                            Some(Icon::Plus),
                            false,
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.prompt_add_project(window, cx)),
                        )
                        .into_any_element(),
                    ),
                ),
                4.0,
                rm,
            ));
        }
    }

    // Direct project folder shelves matching `SidebarProjectFolderHeader.tsx`
    // (no extra `Projects` hairline divider).
    for (g_idx, group) in model.projects.into_iter().enumerate() {
        let key = group.key.clone();
        let hover_key = group.key.clone();
        let group_path = group.path.clone();
        let is_hovered = shell.hovered_project.as_deref() == Some(group.key.as_str());
        let has_collapsed_count = group.collapsed && !group.threads.is_empty();
        let count_text = group.threads.len().to_string();
        let dot_color = group.folder_dot.map(|dot| match dot {
            FolderDot::Attention => p.warning,
            FolderDot::Failed => p.error,
            FolderDot::Working => p.info,
            FolderDot::Unread => p.success,
        });
        let focus_ring = p.focus_ring_inset();

        let folder_row = div()
            .relative()
            .w_full()
            .when(g_idx > 0 || !model.pinned.is_empty(), |d| d.mt(rem(8.0)))
            .child(
                div()
                    .id(("project-folder", g_idx))
                    .role(gpui::Role::Button)
                    .flex()
                    .items_center()
                    .gap(rem(10.0))
                    .h(rem(32.0))
                    .w_full()
                    .px(Layout::SIDEBAR_ROW_INSET)
                    .rounded(Radius::LG)
                    .text_size(TypeScale::SM)
                    .font_weight(TypeScale::WEIGHT_MEDIUM)
                    .text_color(rgba(with_alpha(p.sidebar_foreground, 0xE6)))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(p.sidebar_row_hover)))
                    .focus_visible(move |s| s.shadow(focus_ring.clone()))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.hovered_project = Some(hover_key.clone());
                        } else if this.hovered_project.as_deref() == Some(hover_key.as_str()) {
                            this.hovered_project = None;
                        }
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.toggle_project_collapsed(&key);
                        this.save_prefs(cx);
                    }))
                    .child(icon(
                        if group.collapsed {
                            Icon::Folder
                        } else {
                            Icon::FolderOpen
                        },
                        rem(16.0),
                        p.sidebar_muted_foreground,
                    ))
                    .child(div().flex_1().min_w_0().truncate().child(group.name))
                    .when_some(dot_color, |row, color| {
                        row.child(
                            div()
                                .size(rem(6.0))
                                .flex_shrink_0()
                                .rounded(Radius::FULL)
                                .bg(rgba(color)),
                        )
                    })
                    // Trailing count slot: shown ONLY while collapsed, hidden on hover so `+` sits cleanly over it.
                    .child(
                        div()
                            .w(rem(18.0))
                            .flex_shrink_0()
                            .flex()
                            .justify_end()
                            .opacity(if has_collapsed_count && !is_hovered {
                                1.0
                            } else {
                                0.0
                            })
                            .text_size(TypeScale::XS)
                            .text_color(rgba(p.sidebar_muted_foreground))
                            .child(count_text),
                    )
                    .child(animated_chevron(
                        ("proj-chev", g_idx),
                        icon(Icon::ChevronDown, rem(12.0), p.sidebar_muted_foreground),
                        !group.collapsed,
                        rm,
                    )),
            )
            // Overlaid `+` button sitting over the count slot left of the chevron (zero layout shift!).
            .when_some(group_path, |wrapper, path| {
                wrapper.when(is_hovered, |wrapper| {
                    wrapper.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right(rem(24.0))
                            .flex()
                            .items_center()
                            .child(
                                icon_button(
                                    ("project-new", g_idx),
                                    p,
                                    ButtonVariant::GhostMuted,
                                    ButtonSize::IconXs,
                                    Icon::Plus,
                                    "New thread in project",
                                    false,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.state.add_project(path.clone());
                                        this.save_prefs(cx);
                                        this.start_new_thread(window, cx);
                                        cx.stop_propagation();
                                    },
                                )),
                            ),
                    )
                })
            });

        list = list.child(folder_row);

        if !group.collapsed && !group.threads.is_empty() {
            list = list.child(collapsible_content(
                ("proj-threads", g_idx),
                div().flex().flex_col().gap(px(2.0)).children(
                    group
                        .threads
                        .into_iter()
                        .enumerate()
                        .map(|(t_idx, thread)| {
                            thread_row(
                                shell,
                                ("proj", g_idx * 1000 + t_idx),
                                thread,
                                false,
                                cx,
                                p,
                                live_reduced,
                            )
                        }),
                ),
                rm,
            ));
        }
    }

    // Wrap scroll area with T3 Code's 0.75rem (`12px`) subtle top/bottom fade masks.
    let fade_transparent = with_alpha(p.sidebar, 0x00);
    let scroll_stage = div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(list)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(rem(12.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(rgba(p.sidebar), 0.0),
                    linear_color_stop(rgba(fade_transparent), 1.0),
                )),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(rem(12.0))
                .bg(linear_gradient(
                    0.0,
                    linear_color_stop(rgba(p.sidebar), 0.0),
                    linear_color_stop(rgba(fade_transparent), 1.0),
                )),
        );

    // 4. SidebarChromeFooter (borderless utility icon row matching SidebarChrome.tsx:309-388).
    let footer = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .px(Layout::SIDEBAR_CONTENT_INSET)
        .pt(rem(4.0))
        .pb(Layout::SIDEBAR_CONTENT_INSET)
        .child(step_in(
            (
                "sidebar-footer-mode",
                usize::from(shell.state.route.is_utility()),
            ),
            if shell.state.route.is_utility() {
                button(
                    "sidebar-back-main",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    Some("Back"),
                    Some(Icon::ArrowLeft),
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.route = ShellRoute::Thread;
                    cx.notify();
                }))
                .into_any_element()
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap(rem(2.0))
                    .child(
                        icon_button(
                            "footer-settings",
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::Icon,
                            Icon::Settings,
                            "Settings",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.route = ShellRoute::Settings;
                            cx.notify();
                        })),
                    )
                    .child(
                        icon_button(
                            "footer-usage",
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::Icon,
                            Icon::ChartNoAxesColumn,
                            "Usage",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.route = ShellRoute::Usage;
                            cx.notify();
                        })),
                    )
                    .child(
                        icon_button(
                            "footer-extensions",
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::Icon,
                            Icon::Plug,
                            "Skills, Plugins & MCP",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.route = ShellRoute::Extensions;
                            cx.notify();
                        })),
                    )
                    .child(
                        icon_button(
                            "footer-theme",
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::Icon,
                            if shell.theme.is_dark() {
                                Icon::Sun
                            } else {
                                Icon::Moon
                            },
                            "Toggle theme",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))),
                    )
                    .child(compact_usage_mini(shell, p, cx))
                    .into_any_element()
            },
            3.0,
            rm,
        ))
        .when_some(shell.preview_scenario, |row, scenario| {
            row.child(
                button(
                    "footer-preview-scenario",
                    p,
                    ButtonVariant::Outline,
                    ButtonSize::Micro,
                    Some(scenario.label()),
                    None,
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.scenario_menu_open = !this.scenario_menu_open;
                    this.scope_menu_open = false;
                    this.thread_menu_target = None;
                    cx.notify();
                })),
            )
        });

    div()
        .w(width)
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgba(p.sidebar))
        .border_r_1()
        .border_color(rgba(p.sidebar_border))
        .child(chrome_header)
        .child(thread_header)
        .child(scroll_stage)
        .child(footer)
}

fn compact_usage_mini(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> impl IntoElement {
    let (h5, wk) = shell.usage.compact_limit_ratios();
    let track = with_alpha(p.muted_foreground, 0x26);
    let hover_bg = p.accent;
    let focus_ring = p.focus_ring_inset();

    let gauge = |slot: Option<(f32, UsageTone)>| {
        let mut bar = div()
            .w(px(5.0))
            .h(rem(14.0))
            .rounded_full()
            .bg(rgba(track))
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_end();
        if let Some((ratio, tone)) = slot {
            let color = match tone {
                UsageTone::Normal => p.primary,
                UsageTone::Warning => p.warning,
                UsageTone::Error => p.error,
            };
            let fill_h = (ratio.clamp(0.0, 1.0) * 14.0).max(if ratio > 0.0 { 2.0 } else { 0.0 });
            bar = bar.child(div().w_full().h(rem(fill_h)).rounded_full().bg(rgba(color)));
        }
        bar
    };

    div()
        .id("footer-usage-mini")
        .role(gpui::Role::Button)
        .aria_label("5-hour and weekly usage limits")
        .size(rem(28.0))
        .rounded(Radius::LG)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(3.0))
        .cursor_pointer()
        .hover(move |s| s.bg(rgba(hover_bg)))
        .focus_visible(move |s| s.shadow(focus_ring.clone()))
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.route = ShellRoute::Usage;
            cx.notify();
        }))
        .child(gauge(h5))
        .child(gauge(wk))
}

fn thread_row(
    shell: &AppShell,
    id: (&'static str, usize),
    thread: &ThreadSummary,
    is_pinned: bool,
    cx: &mut Context<AppShell>,
    p: &Palette,
    reduced_motion: bool,
) -> Div {
    let active = shell.state.selected_thread.as_deref() == Some(thread.id.as_str())
        && shell.state.route == ShellRoute::Thread;
    let hovered = shell.hovered_thread.as_deref() == Some(thread.id.as_str());
    let menu_open = shell.thread_menu_target.as_deref() == Some(thread.id.as_str());
    let meta = shell.state.meta(&thread.id);
    let thread_id = thread.id.clone();
    let thread_id_hover = thread.id.clone();
    let thread_id_menu = thread.id.clone();

    let active_bg = rgba(p.sidebar_row_active);
    let rest_bg = rgba(if hovered || menu_open {
        p.sidebar_row_hover
    } else {
        0x0000_0000
    });

    // Settled inactive rows subtly recede (SidebarThreadRow.tsx:1322-1324).
    let recedes = !active && !hovered && meta.status == ThreadStatus::Settled && !meta.has_draft;
    let title_fg = if recedes {
        with_alpha(p.sidebar_muted_foreground, 0xBF) // 75%
    } else {
        p.sidebar_foreground
    };

    let selected_ring = if active {
        p.sidebar_row_selected_ring()
    } else {
        Vec::new()
    };
    let focus_ring = p.focus_ring_inset();
    let row_spring_id = SharedString::from(format!("row-bg:{}:{}", id.0, id.1));

    let status_indicator = match meta.status {
        ThreadStatus::Working => Some(
            spinner(("row-spin", id.1), SpinnerSize::Xs, p.info, reduced_motion).into_any_element(),
        ),
        ThreadStatus::Attention => Some(
            status_dot(("row-attn", id.1), p.warning, 6.0, true, reduced_motion).into_any_element(),
        ),
        ThreadStatus::Failed => Some(
            div()
                .size(rem(6.0))
                .flex_shrink_0()
                .rounded(Radius::FULL)
                .bg(rgba(p.error))
                .into_any_element(),
        ),
        ThreadStatus::Unread => Some(
            div()
                .size(rem(6.0))
                .flex_shrink_0()
                .rounded(Radius::FULL)
                .bg(rgba(p.success))
                .into_any_element(),
        ),
        ThreadStatus::Settled => None,
    };

    let status_label = match meta.status {
        ThreadStatus::Working => Some(("Working", p.info_foreground)),
        ThreadStatus::Attention => Some(("Needs approval", p.warning_foreground)),
        ThreadStatus::Failed => Some(("Failed", p.error_foreground)),
        ThreadStatus::Unread => Some(("Completed", p.success_foreground)),
        ThreadStatus::Settled if meta.has_draft => Some(("Draft", p.muted_foreground)),
        ThreadStatus::Settled => None,
    };

    let has_meta_line = status_label.is_some() || meta.branch.is_some();

    div()
        .relative()
        .w_full()
        .min_w_0()
        .child(
            div()
                .id(id)
                .role(gpui::Role::Button)
                .flex()
                .flex_col()
                .justify_center()
                .w_full()
                .min_w_0()
                .min_h(rem(36.0))
                .px(Layout::SIDEBAR_ROW_INSET)
                .py(rem(6.0))
                .rounded(Radius::MD)
                .shadow(selected_ring)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .on_hover(cx.listener(move |this, is_hovered: &bool, _, cx| {
                    if *is_hovered {
                        this.hovered_thread = Some(thread_id_hover.clone());
                    } else if this.hovered_thread.as_deref() == Some(thread_id_hover.as_str()) {
                        this.hovered_thread = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_thread(thread_id.clone(), cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(rem(8.0))
                        .min_w_0()
                        .when_some(status_indicator, |row, ind| row.child(ind))
                        .when(is_pinned && meta.status == ThreadStatus::Settled, |row| {
                            row.child(icon(Icon::Pin, rem(12.0), p.sidebar_muted_foreground))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(TypeScale::SM)
                                .font_weight(if active {
                                    TypeScale::WEIGHT_MEDIUM
                                } else {
                                    TypeScale::WEIGHT_NORMAL
                                })
                                .text_color(rgba(title_fg))
                                .child(thread.title.clone()),
                        )
                        // Relative time smoothly fades when the overlaid `...` trigger appears (zero layout jump!).
                        .when_some(meta.relative_time.clone(), |row, time| {
                            let time_id = SharedString::from(format!("row-time:{}:{}", id.0, id.1));
                            row.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(TypeScale::XS2)
                                    .text_color(rgba(p.sidebar_muted_foreground))
                                    .child(time)
                                    .with_spring(
                                        time_id,
                                        spring_bool(
                                            Springs::SNAPPY,
                                            !(hovered || menu_open),
                                            reduced_motion,
                                        ),
                                        |el, phase| el.opacity(phase.interpolate_clamped(0.0, 1.0)),
                                    ),
                            )
                        }),
                )
                .when(has_meta_line, |col| {
                    col.child(
                        div()
                            .mt(px(2.0))
                            .flex()
                            .items_center()
                            .gap(rem(6.0))
                            .min_w_0()
                            .text_size(TypeScale::XS)
                            .text_color(rgba(p.sidebar_muted_foreground))
                            .when_some(status_label, |row, (text, color)| {
                                row.child(div().flex_shrink_0().text_color(rgba(color)).child(text))
                            })
                            .when_some(meta.branch.clone(), |row, branch| {
                                row.child(
                                    div()
                                        .flex()
                                        .min_w_0()
                                        .items_center()
                                        .gap(px(3.0))
                                        .child(icon(
                                            Icon::GitBranch,
                                            rem(11.0),
                                            p.sidebar_muted_foreground,
                                        ))
                                        .child(div().min_w_0().truncate().child(branch)),
                                )
                            }),
                    )
                })
                .with_spring(
                    row_spring_id,
                    spring_bool(Springs::SNAPPY, active, reduced_motion),
                    move |el, phase| el.bg(phase.interpolate_clamped(rest_bg, active_bg)),
                ),
        )
        // Overlaid trailing `...` menu button (never shifts row text!).
        .when(hovered || menu_open, |wrapper| {
            let more_anim_id = SharedString::from(format!("row-more-in:{}:{}", id.0, id.1));
            wrapper.child(
                div()
                    .absolute()
                    .top(rem(6.0))
                    .right(rem(6.0))
                    .child(step_in(
                        more_anim_id,
                        icon_button(
                            (id.0, id.1 * 10 + 9),
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::IconXs,
                            Icon::Ellipsis,
                            "Thread actions",
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_thread_menu(
                                thread_id_menu.clone(),
                                ThreadMenuAnchor::Sidebar,
                                cx,
                            );
                            cx.stop_propagation();
                        })),
                        2.0,
                        reduced_motion,
                    )),
            )
        })
}
