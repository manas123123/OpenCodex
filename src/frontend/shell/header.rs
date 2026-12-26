//! Borderless `52px` ChatHeader (`WorkspaceBreadcrumb` + Windows caption buttons).
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/ChatView.tsx` (lines 4212–4255: borderless `52px` header)
//! - `apps/web/src/components/WorkspaceBreadcrumb.tsx`
//! - `apps/web/src/components/chat/ChatHeader.tsx` (clickable title menu, hover chevron, double-click & blur-save rename)
//!
//! Reuses proven non-visual Win32 Snap Layouts hit-testing from `crate::ui::titlebar`.

use gpui::{AnimationExt, Context, Div, Window, WindowControlArea, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, brand_mark, icon},
    motion::{Springs, animated_flip_chevron, spring_bg_layer, spring_bool, step_in},
    primitives::{ButtonSize, ButtonVariant, InputSize, InputState, icon_button, input_frame},
    state::{ShellRoute, project_display_name},
    theme::{Layout, Palette, Radius, TypeScale, rem},
};

use super::AppShell;

pub(super) fn chat_header(
    shell: &AppShell,
    window: &Window,
    cx: &mut Context<AppShell>,
    p: &Palette,
    sidebar_visible: bool,
) -> Div {
    let selected = shell.state.selected();
    let project_name = shell.state.active_project_path().map(project_display_name);
    let thread_title = selected.map(|t| t.title.clone());
    let is_renaming =
        shell.renaming_thread.is_some() && shell.renaming_thread == shell.state.selected_thread;

    let rm = shell.state.prefs.reduced_motion;
    let route_tag: usize = match shell.state.route {
        ShellRoute::Thread => 0,
        ShellRoute::Settings => 1,
        ShellRoute::Usage => 2,
        ShellRoute::Extensions => 3,
    };

    let collapsed_inset = if sidebar_visible {
        div().flex().flex_shrink_0().into_any_element()
    } else {
        step_in(
            "header-collapsed-inset",
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(rem(8.0))
                .child(
                    icon_button(
                        "header-toggle-sidebar",
                        p,
                        ButtonVariant::Ghost,
                        ButtonSize::IconSm,
                        Icon::PanelLeft,
                        "Show sidebar",
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_sidebar(window, cx))),
                )
                .child(brand_mark(18.0, p)),
            4.0,
            rm,
        )
    };

    let left_content = if shell.state.route != ShellRoute::Thread {
        step_in(
            ("header-route", route_tag),
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(rem(8.0))
                .text_size(TypeScale::SM)
                .font_weight(TypeScale::WEIGHT_MEDIUM)
                .text_color(rgba(p.foreground))
                .child(shell.state.route.label()),
            3.0,
            rm,
        )
    } else {
        // WorkspaceBreadcrumb (`gap-3 text-sm font-medium`).
        step_in(
            ("header-route", route_tag),
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(rem(10.0))
                .text_size(TypeScale::SM)
                .font_weight(TypeScale::WEIGHT_MEDIUM)
                .when_some(project_name, |row, name| {
                    let focus_ring = p.focus_ring_inset();
                    row.child(
                        div()
                            .id("breadcrumb-project")
                            .role(gpui::Role::Button)
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(rem(6.0))
                            .max_w(rem(200.0))
                            .px(rem(4.0))
                            .py(rem(2.0))
                            .rounded(Radius::SM)
                            .text_color(rgba(p.muted_foreground))
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgba(p.foreground)))
                            .focus_visible(move |s| s.shadow(focus_ring.clone()))
                            // Mirrors `data-abandons-rename` in ChatHeader.tsx:355.
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _, _, _| {
                                    this.abandon_rename_on_blur = true;
                                }),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.renaming_thread = None;
                                this.start_new_thread(window, cx);
                            }))
                            .child(icon(Icon::Folder, rem(14.0), p.muted_foreground))
                            .child(div().min_w_0().truncate().child(name)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(rgba(p.muted_foreground))
                            .child("/"),
                    )
                })
                .child(if is_renaming {
                    step_in(
                        "header-rename-in",
                        div().flex_1().min_w(rem(140.0)).max_w(rem(420.0)).child(
                            input_frame(p, InputSize::Compact, InputState::Focused)
                                .child(shell.rename_input.clone()),
                        ),
                        3.0,
                        rm,
                    )
                } else if let Some(title) = thread_title {
                    let focus_ring = p.focus_ring_inset();
                    let menu_open = shell.thread_menu_target.is_some();
                    let show_chevron = shell.title_hovered || menu_open;
                    div()
                        .id("breadcrumb-title-button")
                        .role(gpui::Role::Button)
                        .flex()
                        .min_w_0()
                        .max_w(rem(460.0))
                        .items_center()
                        .gap(rem(4.0))
                        .px(rem(4.0))
                        .py(rem(2.0))
                        .rounded(Radius::SM)
                        .text_color(rgba(p.foreground))
                        .cursor_pointer()
                        .focus_visible(move |s| s.shadow(focus_ring.clone()))
                        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                            this.title_hovered = *hovered;
                            cx.notify();
                        }))
                        .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                            let Some(id) = this.state.selected_thread.clone() else {
                                return;
                            };
                            if event.click_count() >= 2 {
                                this.thread_menu_target = None;
                                this.begin_rename(id, window, cx);
                            } else {
                                this.toggle_thread_menu(id, super::ThreadMenuAnchor::Header, cx);
                            }
                        }))
                        .child(div().min_w_0().truncate().child(title))
                        // Always present to avoid width jump; smoothly fades opacity & flips on open.
                        .child(
                            div()
                                .flex_shrink_0()
                                .child(animated_flip_chevron(
                                    "header-title-chevron-flip",
                                    icon(Icon::ChevronDown, rem(14.0), p.muted_foreground),
                                    menu_open,
                                    rm,
                                ))
                                .with_spring(
                                    "header-title-chevron",
                                    spring_bool(Springs::SNAPPY, show_chevron, rm),
                                    |el, phase| el.opacity(phase.interpolate_clamped(0.0, 1.0)),
                                ),
                        )
                        .into_any_element()
                } else {
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(rgba(p.foreground))
                        .child("New thread")
                        .into_any_element()
                }),
            3.0,
            rm,
        )
    };

    div()
        .h(Layout::TOPBAR_HEIGHT)
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(rem(10.0))
        .pl(if sidebar_visible {
            Layout::WORKSPACE_GUTTER
        } else {
            rem(10.0)
        })
        .bg(rgba(p.background))
        .child(collapsed_inset)
        .child(left_content)
        .child(
            div()
                .flex_1()
                .min_w(rem(24.0))
                .h_full()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(rem(2.0))
                .pr(rem(6.0))
                .child(
                    div()
                        .relative()
                        .rounded(Radius::LG)
                        .child(spring_bg_layer(
                            "hdr-term-bg",
                            Radius::LG,
                            shell.terminal.open,
                            0x0000_0000,
                            p.secondary,
                            rm,
                        ))
                        .child(
                            icon_button(
                                "header-toggle-terminal",
                                p,
                                ButtonVariant::GhostMuted,
                                ButtonSize::IconSm,
                                Icon::Terminal,
                                "Toggle terminal (Ctrl+`)",
                                false,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.toggle_terminal(window, cx);
                                },
                            )),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .rounded(Radius::LG)
                        .child(spring_bg_layer(
                            "hdr-rp-bg",
                            Radius::LG,
                            shell.right_panel.open,
                            0x0000_0000,
                            p.secondary,
                            rm,
                        ))
                        .child(
                            icon_button(
                                "header-toggle-right-panel",
                                p,
                                ButtonVariant::GhostMuted,
                                ButtonSize::IconSm,
                                Icon::PanelRight,
                                "Toggle right panel (Ctrl+])",
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let next = !this.right_panel.open;
                                this.set_right_panel_open(next, cx);
                            })),
                        ),
                ),
        )
        .child(caption_buttons(window, p))
}

fn caption_buttons(window: &Window, p: &Palette) -> Div {
    #[cfg(windows)]
    let hovered = crate::ui::titlebar::hovered(window);
    #[cfg(not(windows))]
    let hovered = None;

    div()
        .flex()
        .flex_shrink_0()
        .h_full()
        .child(caption_button(
            Icon::Minus,
            WindowControlArea::Min,
            hovered,
            p,
            false,
        ))
        .child(caption_button(
            if window.is_maximized() {
                Icon::Minimize2
            } else {
                Icon::Maximize2
            },
            WindowControlArea::Max,
            hovered,
            p,
            false,
        ))
        .child(caption_button(
            Icon::X,
            WindowControlArea::Close,
            hovered,
            p,
            true,
        ))
}

fn caption_button(
    ic: Icon,
    area: WindowControlArea,
    hovered: Option<WindowControlArea>,
    p: &Palette,
    is_close: bool,
) -> Div {
    let active = hovered == Some(area);
    let fg = if active && is_close {
        0xFFFF_FFFF
    } else if active {
        p.foreground
    } else {
        p.muted_foreground
    };
    let bg = if active && is_close {
        0xC42B_1CFF
    } else if active {
        p.accent
    } else {
        0x0000_0000
    };

    div()
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .w(px(46.0))
        .h_full()
        .bg(rgba(bg))
        .when(!cfg!(windows), |d| d.window_control_area(area))
        .child(icon(ic, rem(if is_close { 15.0 } else { 13.0 }), fg))
        .map(|control| {
            #[cfg(windows)]
            let control = control.child(
                gpui::canvas(
                    move |bounds, window, _| {
                        crate::ui::titlebar::record_bounds(window, area, bounds)
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            );
            control
        })
}
