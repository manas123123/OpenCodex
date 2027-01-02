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
    AnimationExt, Context, Div, DragMoveEvent, Focusable, Render, SharedString, Window,
    WindowControlArea, div, linear_color_stop, linear_gradient, prelude::*, px, rgba,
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
        state::{ConnectionState, FolderDot, ProjectGroup, ShellRoute, ThreadStatus},
        theme::{Layout, Palette, Radius, TypeScale, rem, with_alpha},
        usage::model::UsageTone,
    },
};

use super::{AppShell, LabelEditMode, ThreadMenuAnchor};

#[derive(Clone, Debug, Eq, PartialEq)]
enum SidebarDragPayload {
    Label(String),
    Project(String),
    Thread(String),
}

struct DragChip {
    label: String,
    ic: Icon,
    palette: Palette,
}

impl Render for DragChip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(rem(8.0))
            .py(rem(4.0))
            .rounded(Radius::MD)
            .bg(rgba(self.palette.popover))
            .border_1()
            .border_color(rgba(self.palette.ring))
            .text_size(TypeScale::XS)
            .font_weight(TypeScale::WEIGHT_MEDIUM)
            .text_color(rgba(self.palette.foreground))
            .flex()
            .items_center()
            .gap(rem(6.0))
            .child(icon(self.ic, rem(12.0), self.palette.muted_foreground))
            .child(self.label.clone())
    }
}

fn auto_scroll_sidebar(handle: &gpui::ScrollHandle, event: &DragMoveEvent<SidebarDragPayload>) {
    let bounds = handle.bounds();
    if f32::from(bounds.size.height) <= 0.0 {
        return;
    }
    let y = f32::from(event.event.position.y);
    let top = f32::from(bounds.origin.y);
    let bottom = top + f32::from(bounds.size.height);
    let edge = 28.0_f32;
    let step = 12.0_f32;
    let mut offset = handle.offset();
    if y < top + edge {
        offset.y = px((f32::from(offset.y) + step).min(0.0));
        handle.set_offset(offset);
    } else if y > bottom - edge {
        let min_y = -f32::from(handle.max_offset().y);
        offset.y = px((f32::from(offset.y) - step).max(min_y));
        handle.set_offset(offset);
    }
}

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
                        "Organize, sort, or filter sidebar",
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = !this.scope_menu_open;
                        this.close_popovers();
                        this.scope_menu_open = next;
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
    let scroll_handle = shell.sidebar_scroll.clone();
    let mut list = div()
        .id("sidebar-scroll")
        .track_scroll(&shell.sidebar_scroll)
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(Layout::SIDEBAR_CONTENT_INSET)
        .py(rem(6.0))
        .flex()
        .flex_col()
        .gap(rem(2.0))
        .on_drag_move::<SidebarDragPayload>(move |event, _, _| {
            auto_scroll_sidebar(&scroll_handle, event);
        });

    if let Some(edit_mode) = &shell.editing_label {
        let heading = match edit_mode {
            LabelEditMode::Create => "New collection",
            LabelEditMode::Rename(_) => "Rename collection",
            LabelEditMode::RenameProject(_) => "Rename project",
        };
        list = list.child(step_in_block(
            "sidebar-label-editor-in",
            div()
                .mb(rem(6.0))
                .px(rem(8.0))
                .py(rem(6.0))
                .rounded(Radius::MD)
                .bg(rgba(p.sidebar_row_hover))
                .border_1()
                .border_color(rgba(p.ring))
                .flex()
                .flex_col()
                .gap(rem(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(TypeScale::XS2)
                        .text_color(rgba(p.sidebar_muted_foreground))
                        .child(heading)
                        .child(
                            icon_button(
                                "sidebar-label-cancel",
                                p,
                                ButtonVariant::GhostMuted,
                                ButtonSize::IconMicro,
                                Icon::X,
                                "Cancel",
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.editing_label = None;
                                cx.notify();
                            })),
                        ),
                )
                .child(shell.label_input.clone()),
            3.0,
            rm,
        ));
    }

    if let ConnectionState::Disconnected(reason) = &shell.state.connection {
        let reconnect_action = if !shell.is_preview_mode() {
            Some(
                button(
                    "sidebar-reconnect-btn",
                    p,
                    ButtonVariant::Outline,
                    ButtonSize::Xs,
                    Some("Reconnect"),
                    Some(Icon::RefreshCw),
                    false,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.reconnect_live(window, cx);
                }))
                .into_any_element(),
            )
        } else {
            None
        };
        list = list.child(step_in_block(
            "sidebar-disc-in",
            div().mb(rem(6.0)).child(alert(
                "sidebar-disconnected-alert",
                p,
                AlertVariant::Error,
                Some(Icon::CircleAlert),
                "Codex disconnected",
                Some(reason.clone()),
                reconnect_action,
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
        let expanded = !shell.state.prefs.pinned_section_collapsed;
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
                this.state.toggle_pinned_section_collapsed();
                this.save_prefs(cx);
            })),
        );
        if expanded {
            list = list.child(collapsible_content(
                "sidebar-pinned-list",
                div().flex().flex_col().gap(px(2.0)).mb(rem(4.0)).children(
                    model.pinned.iter().enumerate().map(|(i, thread)| {
                        thread_row(
                            shell,
                            ("pin", i),
                            thread,
                            true,
                            "__pinned__",
                            None,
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

    if model.total_matches == 0 && !shell.state.loading_threads {
        if has_query {
            list = list.child(step_in_block(
                "sidebar-empty-search-in",
                empty_state(
                    p,
                    EmptySize::Compact,
                    Some(Icon::Search),
                    "No matches",
                    "No projects or chats matched your search.",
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
        } else if shell.state.connection.is_connected()
            && model.projects.is_empty()
            && model.groups.is_empty()
            && model.recents.is_empty()
        {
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

    let drop_ring_color = p.ring;
    let drop_bg = with_alpha(p.ring, 0x1A);

    // Discoverable Collections header with an always-visible `+` button so users can
    // create their first custom collection in one click without hunting in menus.
    if !has_query || !model.groups.is_empty() {
        let add_btn = icon_button(
            "sidebar-new-collection",
            p,
            ButtonVariant::GhostMuted,
            ButtonSize::IconMicro,
            Icon::Plus,
            "New collection",
            false,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.begin_create_label(window, cx);
            cx.stop_propagation();
        }))
        .into_any_element();

        list = list.child(
            div()
                .when(!model.pinned.is_empty(), |d| d.mt(rem(8.0)))
                .child(collapsible_section_header(
                    "sidebar-collections-header",
                    p,
                    SectionTone::Muted,
                    "Collections",
                    None,
                    Some(add_btn),
                    rm,
                )),
        );
    }

    // Custom Collections (user-defined; hold references to projects and/or standalone chats).
    for (o_idx, org) in model.groups.into_iter().enumerate() {
        let lid = org.id.clone();
        let lid_hover = org.id.clone();
        let lid_menu = org.id.clone();
        let lid_drag = org.id.clone();
        let lid_drop = org.id.clone();
        let lid_can_drop = org.id.clone();
        let drag_name = org.name.clone();
        let is_hovered = shell.hovered_label.as_deref() == Some(org.id.as_str());
        let menu_open = shell.label_menu_target.as_deref() == Some(org.id.as_str());
        let color = org.color_hex.unwrap_or(p.sidebar_muted_foreground);
        let has_collapsed_count = org.collapsed && org.thread_count > 0;
        let count_text = org.thread_count.to_string();
        let dot_color = org.folder_dot.map(|dot| match dot {
            FolderDot::Attention => p.warning,
            FolderDot::Failed => p.error,
            FolderDot::Working => p.info,
            FolderDot::Unread => p.success,
        });
        let focus_ring = p.focus_ring_inset();
        let chip_palette = *p;

        let group_header = div()
            .relative()
            .w_full()
            .when(o_idx > 0 || !model.pinned.is_empty(), |d| d.mt(rem(8.0)))
            .child(
                div()
                    .id(("org-group", o_idx))
                    .role(gpui::Role::Button)
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .h(rem(30.0))
                    .w_full()
                    .px(Layout::SIDEBAR_ROW_INSET)
                    .rounded(Radius::LG)
                    .text_size(TypeScale::XS2)
                    .font_weight(TypeScale::WEIGHT_MEDIUM)
                    .text_color(rgba(p.sidebar_muted_foreground))
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgba(p.sidebar_row_hover))
                            .text_color(rgba(p.sidebar_foreground))
                    })
                    .focus_visible(move |s| s.shadow(focus_ring.clone()))
                    .on_drag(SidebarDragPayload::Label(lid_drag), move |_, _, _, cx| {
                        cx.new(|_| DragChip {
                            label: drag_name.clone(),
                            ic: Icon::Folder,
                            palette: chip_palette,
                        })
                    })
                    .can_drop(
                        move |any, _, _| match any.downcast_ref::<SidebarDragPayload>() {
                            Some(SidebarDragPayload::Label(id)) => id != &lid_can_drop,
                            Some(
                                SidebarDragPayload::Project(_) | SidebarDragPayload::Thread(_),
                            ) => true,
                            None => false,
                        },
                    )
                    .drag_over::<SidebarDragPayload>(move |style, _, _, _| {
                        style
                            .bg(rgba(drop_bg))
                            .border_t_2()
                            .border_color(rgba(drop_ring_color))
                    })
                    .on_drop::<SidebarDragPayload>(cx.listener(move |this, payload, _, cx| {
                        let changed = match payload {
                            SidebarDragPayload::Label(from_id) => {
                                this.state.reorder_labels(from_id, &lid_drop)
                            }
                            SidebarDragPayload::Project(pkey) => this
                                .state
                                .assign_project_to_label(pkey, Some(lid_drop.clone())),
                            SidebarDragPayload::Thread(tid) => this
                                .state
                                .assign_thread_to_label(tid, Some(lid_drop.clone())),
                        };
                        if changed {
                            this.save_prefs(cx);
                        }
                    }))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.hovered_label = Some(lid_hover.clone());
                        } else if this.hovered_label.as_deref() == Some(lid_hover.as_str()) {
                            this.hovered_label = None;
                        }
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.state.toggle_label_collapsed(&lid) {
                            this.save_prefs(cx);
                        }
                    }))
                    .child(
                        div()
                            .size(rem(8.0))
                            .flex_shrink_0()
                            .rounded(Radius::FULL)
                            .bg(rgba(color)),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(org.name))
                    .when_some(dot_color, |row, c| {
                        row.child(
                            div()
                                .size(rem(6.0))
                                .flex_shrink_0()
                                .rounded(Radius::FULL)
                                .bg(rgba(c)),
                        )
                    })
                    .child(
                        div()
                            .w(rem(18.0))
                            .flex_shrink_0()
                            .flex()
                            .justify_end()
                            .opacity(if has_collapsed_count && !(is_hovered || menu_open) {
                                1.0
                            } else {
                                0.0
                            })
                            .text_size(TypeScale::XS)
                            .text_color(rgba(p.sidebar_muted_foreground))
                            .child(count_text),
                    )
                    .child(animated_chevron(
                        ("org-chev", o_idx),
                        icon(Icon::ChevronDown, rem(12.0), p.sidebar_muted_foreground),
                        !org.collapsed,
                        rm,
                    )),
            )
            .when(is_hovered || menu_open, |wrapper| {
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
                                ("org-menu", o_idx),
                                p,
                                ButtonVariant::GhostMuted,
                                ButtonSize::IconXs,
                                Icon::Ellipsis,
                                "Collection actions",
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.toggle_label_menu(lid_menu.clone(), cx);
                                    cx.stop_propagation();
                                },
                            )),
                        ),
                )
            });

        list = list.child(group_header);

        if !org.collapsed {
            let is_empty_projects = org.projects.is_empty();
            let mut inner = div()
                .ml(rem(10.0))
                .pl(rem(10.0))
                .flex()
                .flex_col()
                .gap(px(2.0));

            for (p_idx, project) in org.projects.into_iter().enumerate() {
                inner = inner.child(project_section(
                    shell,
                    o_idx * 100 + p_idx + 10_000,
                    project,
                    Some(org.id.clone()),
                    cx,
                    p,
                    rm,
                    live_reduced,
                ));
            }

            if !org.direct_threads.is_empty() {
                let container_key = format!("__group__:{}", org.id);
                for (t_idx, thread) in org.direct_threads.into_iter().enumerate() {
                    inner = inner.child(thread_row(
                        shell,
                        ("grp-t", o_idx * 1000 + t_idx),
                        thread,
                        false,
                        &container_key,
                        Some(Some(org.id.clone())),
                        cx,
                        p,
                        live_reduced,
                    ));
                }
            }

            if org.thread_count == 0 && is_empty_projects {
                inner = inner.child(
                    div()
                        .px(Layout::SIDEBAR_ROW_INSET)
                        .py(rem(4.0))
                        .text_size(TypeScale::XS2)
                        .text_color(rgba(with_alpha(p.sidebar_muted_foreground, 0x99)))
                        .child("Drop projects or chats here"),
                );
            }

            list = list.child(collapsible_content(("org-body", o_idx), inner, rm));
        }
    }

    // Built-in Projects section (automatic; always shows non-hidden projects).
    // Dropping a project from a custom collection onto this header removes its collection reference.
    if !model.projects.is_empty() || model.hidden_project_count > 0 {
        let projects_expanded = !shell.state.prefs.projects_section_collapsed || has_query;
        let hidden_n = model.hidden_project_count;
        let projects_actions = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .when(hidden_n > 0, |row| {
                row.child(
                    button(
                        "sidebar-projects-restore",
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::Micro,
                        Some(&format!("{hidden_n} hidden")),
                        Some(Icon::Eye),
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.restore_all_hidden_projects(cx);
                        cx.stop_propagation();
                    })),
                )
            })
            .when(!model.projects.is_empty(), |row| {
                row.child(
                    icon_button(
                        "sidebar-projects-collapse-all",
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::IconMicro,
                        Icon::Minimize2,
                        "Collapse all projects",
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.collapse_all_projects(cx);
                        cx.stop_propagation();
                    })),
                )
            })
            .child(
                icon_button(
                    "sidebar-projects-add",
                    p,
                    ButtonVariant::GhostMuted,
                    ButtonSize::IconMicro,
                    Icon::Plus,
                    "Add project folder",
                    false,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.prompt_add_project(window, cx);
                    cx.stop_propagation();
                })),
            )
            .into_any_element();

        list = list.child(
            div()
                .id("sidebar-projects-drop")
                .mt(rem(8.0))
                .rounded(Radius::MD)
                .can_drop(|any, _, _| {
                    matches!(
                        any.downcast_ref::<SidebarDragPayload>(),
                        Some(SidebarDragPayload::Project(_))
                    )
                })
                .drag_over::<SidebarDragPayload>(move |style, _, _, _| {
                    style
                        .bg(rgba(drop_bg))
                        .border_t_2()
                        .border_color(rgba(drop_ring_color))
                })
                .on_drop::<SidebarDragPayload>(cx.listener(|this, payload, _, cx| {
                    if let SidebarDragPayload::Project(pkey) = payload
                        && this.state.assign_project_to_label(pkey, None)
                    {
                        this.save_prefs(cx);
                    }
                }))
                .child(
                    collapsible_section_header(
                        "sidebar-projects-header",
                        p,
                        SectionTone::Muted,
                        "Projects",
                        Some(projects_expanded),
                        Some(projects_actions),
                        rm,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.toggle_projects_section_collapsed();
                        this.save_prefs(cx);
                    })),
                ),
        );

        if projects_expanded {
            list = list.child(collapsible_content(
                "sidebar-projects-list",
                div().flex().flex_col().gap(px(2.0)).children(
                    model
                        .projects
                        .into_iter()
                        .enumerate()
                        .map(|(g_idx, group)| {
                            project_section(shell, g_idx, group, None, cx, p, rm, live_reduced)
                        }),
                ),
                rm,
            ));
        }
    }

    // Built-in Recents section (automatic; chats remain eligible even if pinned or in a collection).
    // Dropping a conversation from a custom collection onto this header removes its collection reference.
    if !model.recents.is_empty() {
        let recents_expanded = !shell.state.prefs.recents_section_collapsed || has_query;
        list = list.child(
            div()
                .id("sidebar-recents-drop")
                .mt(rem(8.0))
                .rounded(Radius::MD)
                .can_drop(|any, _, _| {
                    matches!(
                        any.downcast_ref::<SidebarDragPayload>(),
                        Some(SidebarDragPayload::Thread(_))
                    )
                })
                .drag_over::<SidebarDragPayload>(move |style, _, _, _| {
                    style
                        .bg(rgba(drop_bg))
                        .border_t_2()
                        .border_color(rgba(drop_ring_color))
                })
                .on_drop::<SidebarDragPayload>(cx.listener(|this, payload, _, cx| {
                    if let SidebarDragPayload::Thread(tid) = payload
                        && this.state.assign_thread_to_label(tid, None)
                    {
                        this.save_prefs(cx);
                    }
                }))
                .child(
                    collapsible_section_header(
                        "sidebar-recents-header",
                        p,
                        SectionTone::Muted,
                        "Recents",
                        Some(recents_expanded),
                        None,
                        rm,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.toggle_recents_section_collapsed();
                        this.save_prefs(cx);
                    })),
                ),
        );

        if recents_expanded {
            list = list.child(collapsible_content(
                "sidebar-recents-list",
                div().flex().flex_col().gap(px(2.0)).children(
                    model
                        .recents
                        .into_iter()
                        .enumerate()
                        .map(|(r_idx, thread)| {
                            thread_row(
                                shell,
                                ("rec", r_idx),
                                thread,
                                false,
                                "__recents__",
                                None,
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
                            "footer-extensions",
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::Icon,
                            Icon::Plug,
                            "Skills, Plugins & MCP",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_extensions(cx);
                        })),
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
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_end();
        if let Some((remaining, tone)) = slot {
            bar = bar.bg(rgba(track));
            let color = match tone {
                UsageTone::Normal => p.primary,
                UsageTone::Warning => p.warning,
                UsageTone::Error => p.error,
            };
            let fill_h =
                (remaining.clamp(0.0, 1.0) * 14.0).max(if remaining > 0.0 { 2.0 } else { 0.0 });
            bar = bar.child(div().w_full().h(rem(fill_h)).rounded_full().bg(rgba(color)));
        } else {
            // Unavailable allowance renders as a distinct outlined empty slot
            // rather than looking like 0% or 100% remaining.
            bar = bar.border_1().border_color(rgba(track));
        }
        bar
    };

    div()
        .id("footer-usage-mini")
        .role(gpui::Role::Button)
        .aria_label("Remaining 5-hour and weekly usage limits")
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
            this.open_usage(cx);
        }))
        .child(gauge(h5))
        .child(gauge(wk))
}

#[allow(clippy::too_many_arguments)]
fn project_section(
    shell: &AppShell,
    g_idx: usize,
    group: ProjectGroup<'_>,
    parent_label: Option<String>,
    cx: &mut Context<AppShell>,
    p: &Palette,
    rm: bool,
    live_reduced: bool,
) -> Div {
    let collapse_key = match &parent_label {
        Some(lid) => format!("{lid}::{}", group.key),
        None => group.key.clone(),
    };
    let key = collapse_key.clone();
    let hover_key = collapse_key.clone();
    let menu_key = group.key.clone();
    let drag_key = group.key.clone();
    let drop_key = group.key.clone();
    let can_drop_key = group.key.clone();
    let drag_name = group.name.clone();
    let group_path = group.path.clone();
    let is_hovered = shell.hovered_project.as_deref() == Some(collapse_key.as_str());
    let menu_open = shell.project_menu_target.as_deref() == Some(group.key.as_str())
        && (is_hovered || parent_label.is_none());
    let has_collapsed_count = group.collapsed && !group.threads.is_empty();
    let count_text = group.threads.len().to_string();
    let dot_color = group.folder_dot.map(|dot| match dot {
        FolderDot::Attention => p.warning,
        FolderDot::Failed => p.error,
        FolderDot::Working => p.info,
        FolderDot::Unread => p.success,
    });
    let focus_ring = p.focus_ring_inset();
    let chip_palette = *p;
    let drop_ring = p.ring;
    let drop_bg = with_alpha(p.ring, 0x1A);
    let show_actions = is_hovered || menu_open;
    let has_menu = true;

    let folder_row = div()
        .relative()
        .w_full()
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
                .on_drag(SidebarDragPayload::Project(drag_key), move |_, _, _, cx| {
                    cx.new(|_| DragChip {
                        label: drag_name.clone(),
                        ic: Icon::Folder,
                        palette: chip_palette,
                    })
                })
                .can_drop(
                    move |any, _, _| match any.downcast_ref::<SidebarDragPayload>() {
                        Some(SidebarDragPayload::Project(pk)) => pk != &can_drop_key,
                        Some(SidebarDragPayload::Label(_) | SidebarDragPayload::Thread(_))
                        | None => false,
                    },
                )
                .drag_over::<SidebarDragPayload>(move |style, _, _, _| {
                    style
                        .bg(rgba(drop_bg))
                        .border_t_2()
                        .border_color(rgba(drop_ring))
                })
                .on_drop::<SidebarDragPayload>({
                    let target_collection = parent_label.clone().map(Some);
                    cx.listener(move |this, payload, _, cx| {
                        if let SidebarDragPayload::Project(dragged_key) = payload
                            && this.state.reorder_project(
                                dragged_key,
                                &drop_key,
                                target_collection.clone(),
                            )
                        {
                            this.save_prefs(cx);
                        }
                    })
                })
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
                .child(
                    div()
                        .w(rem(18.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_end()
                        .opacity(if has_collapsed_count && !show_actions {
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
        .when(
            show_actions && (group_path.is_some() || has_menu),
            |wrapper| {
                wrapper.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right(rem(24.0))
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .when_some(group_path, |row, path| {
                            row.child(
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
                            )
                        })
                        .when(has_menu, |row| {
                            row.child(
                                icon_button(
                                    ("project-menu", g_idx),
                                    p,
                                    ButtonVariant::GhostMuted,
                                    ButtonSize::IconXs,
                                    Icon::Ellipsis,
                                    "Project actions",
                                    false,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.toggle_project_menu(menu_key.clone(), cx);
                                        cx.stop_propagation();
                                    },
                                )),
                            )
                        }),
                )
            },
        );

    let mut section = div().flex().flex_col().gap(px(2.0)).child(folder_row);
    if !group.collapsed && !group.threads.is_empty() {
        let container_key = group.key.clone();
        section = section.child(collapsible_content(
            ("proj-threads", g_idx),
            div()
                .ml(rem(12.0))
                .pl(rem(8.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .children(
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
                                &container_key,
                                parent_label.clone().map(Some),
                                cx,
                                p,
                                live_reduced,
                            )
                        }),
                ),
            rm,
        ));
    }
    section
}

#[allow(clippy::too_many_arguments)]
fn thread_row(
    shell: &AppShell,
    id: (&'static str, usize),
    thread: &ThreadSummary,
    is_pinned: bool,
    container_key: &str,
    target_label: Option<Option<String>>,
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
    let thread_id_drag = thread.id.clone();
    let thread_id_drop = thread.id.clone();
    let thread_id_can_drop = thread.id.clone();
    let drag_title = thread.title.clone();
    let container_key_owned = container_key.to_owned();
    let chip_palette = *p;
    let drop_ring = p.ring;
    let drop_bg = with_alpha(p.ring, 0x1A);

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
            spinner(
                SharedString::from(format!("row-spin:{}:{}", id.0, id.1)),
                SpinnerSize::Xs,
                p.info,
                reduced_motion,
            )
            .into_any_element(),
        ),
        ThreadStatus::Attention => Some(
            status_dot(
                SharedString::from(format!("row-attn:{}:{}", id.0, id.1)),
                p.warning,
                6.0,
                true,
                reduced_motion,
            )
            .into_any_element(),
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
                .on_drag(
                    SidebarDragPayload::Thread(thread_id_drag),
                    move |_, _, _, cx| {
                        cx.new(|_| DragChip {
                            label: drag_title.clone(),
                            ic: Icon::MessageSquare,
                            palette: chip_palette,
                        })
                    },
                )
                .can_drop(
                    move |any, _, _| match any.downcast_ref::<SidebarDragPayload>() {
                        Some(SidebarDragPayload::Thread(tid)) => tid != &thread_id_can_drop,
                        Some(SidebarDragPayload::Label(_) | SidebarDragPayload::Project(_))
                        | None => false,
                    },
                )
                .drag_over::<SidebarDragPayload>(move |style, _, _, _| {
                    style
                        .bg(rgba(drop_bg))
                        .border_t_2()
                        .border_color(rgba(drop_ring))
                })
                .on_drop::<SidebarDragPayload>(cx.listener(move |this, payload, _, cx| {
                    if let SidebarDragPayload::Thread(dragged_id) = payload
                        && this.state.reorder_thread(
                            dragged_id,
                            &thread_id_drop,
                            &container_key_owned,
                            target_label.clone(),
                        )
                    {
                        this.save_prefs(cx);
                    }
                }))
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
                            SharedString::from(format!("row-more:{}:{}", id.0, id.1)),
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
