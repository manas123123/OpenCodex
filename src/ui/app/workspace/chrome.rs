use gpui::{Context, Div, Window, div, prelude::*, rgb};

use crate::codex::Library;
use crate::ui::{
    components::{button, on_activate},
    design::{Colors, ui_size},
};

use super::{AppPreview, Screen, project_name, resize::Edge};

impl AppPreview {
    pub(in crate::ui::app) fn window_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
        colors: Colors,
    ) -> Div {
        let project = self
            .project()
            .as_deref()
            .map(project_name)
            .unwrap_or_else(|| "Project".into());
        let navigation = on_activate(
            icon_button(
                "window-navigation",
                Icon::Sidebar,
                "Toggle project sidebar",
                colors,
            ),
            cx.listener(|this, _, window, cx| this.toggle_workspace_rail(false, window, cx)),
        );
        let project = on_activate(
            button("window-project", "", colors, false)
                .h(ui_size(29.))
                .max_w(ui_size(230.))
                .aria_label("Switch project")
                .child(div().truncate().child(project))
                .child("⌄"),
            cx.listener(|this, _, _, cx| {
                this.workspace.projects_menu = !this.workspace.projects_menu;
                this.workspace.thread_menu = false;
                cx.notify();
            }),
        );
        let actions = div()
            .flex()
            .items_center()
            .gap_1()
            .child(on_activate(
                icon_button("window-terminal", Icon::Terminal, "Toggle terminal", colors),
                cx.listener(|this, _, _, cx| this.toggle_terminal(cx)),
            ))
            .child(on_activate(
                icon_button("window-usage", Icon::Usage, "Toggle usage sidebar", colors),
                cx.listener(|this, _, window, cx| this.toggle_workspace_rail(true, window, cx)),
            ));
        crate::ui::titlebar::workspace_bar(window, colors, navigation, project, actions)
    }

    pub(in crate::ui::app) fn window_body(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
        colors: Colors,
    ) -> Div {
        let navigation = rail_fits(false, window);
        let usage = rail_fits(true, window) && self.workspace.screen == Screen::Thread;
        div()
            .relative()
            .flex()
            .flex_1()
            .min_h(ui_size(0.))
            .overflow_hidden()
            .when(navigation && self.preferences.navigation, |body| {
                body.child(self.navigation_sidebar(cx, colors))
                    .child(self.splitter(Edge::Navigation, cx, colors))
            })
            .child(self.center_view(cx, colors))
            .when(usage && self.preferences.usage, |body| {
                body.child(self.splitter(Edge::Usage, cx, colors))
                    .child(self.usage_panel(cx, colors))
            })
            .when_some(
                self.workspace
                    .mobile_panel
                    .filter(|rail| if *rail { !usage } else { !navigation }),
                |body, right| {
                    body.child(
                        div()
                            .id("mobile-rail-dismiss")
                            .occlude()
                            .absolute()
                            .inset_0()
                            .bg(gpui::rgba(0x00000044))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.workspace.mobile_panel = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("mobile-rail")
                            .occlude()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .when(right, |rail| {
                                rail.right_0().child(self.usage_panel(cx, colors))
                            })
                            .when(!right, |rail| {
                                rail.left_0().child(self.navigation_sidebar(cx, colors))
                            }),
                    )
                },
            )
    }

    pub(super) fn toggle_workspace_rail(
        &mut self,
        usage: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !rail_fits(usage, window) || (usage && self.workspace.screen != Screen::Thread) {
            self.workspace.mobile_panel =
                (self.workspace.mobile_panel != Some(usage)).then_some(usage);
            cx.notify();
        } else {
            self.toggle_rail(usage, cx);
        }
    }
    pub(super) fn center_view(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let shell = crate::ui::chat_shell::panel(colors);
        match self.workspace.screen {
            Screen::Thread => shell
                .child(self.top_bar(cx, colors))
                .child(self.conversation(cx, colors))
                .child(self.composer(cx, colors))
                .children(self.terminal_panel(cx, colors)),
            Screen::Settings => shell.child(self.settings_view(cx, colors)),
            Screen::Skills => shell.child(self.library_view(Library::Skills, colors, cx)),
            Screen::Plugins => shell.child(self.library_view(Library::Plugins, colors, cx)),
            Screen::Mcp => shell.child(self.library_view(Library::Mcp, colors, cx)),
            Screen::Automations => shell
                .child(self.secondary_header("Automations", colors, cx))
                .child(div().m_6().p_4().rounded_md().border_1().border_color(rgb(colors.border))
                    .bg(rgb(colors.raised)).text_size(ui_size(13.))
                    .child("The supported App Server does not expose desktop automation schedules.")),

        }
    }

    pub(super) fn top_bar(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let thread = self.selected_chat();
        let title = thread.map_or("New thread", |entry| &entry.title).to_owned();
        let project = self
            .workspace_path()
            .as_deref()
            .map(project_name)
            .unwrap_or_else(|| "Workspace".into());
        let can_navigate = self.can_navigate();
        div()
            .h(ui_size(65.))
            .flex_none()
            .relative()
            .pl(ui_size(25.))
            .pr(ui_size(22.))
            .border_b_1()
            .border_color(rgb(colors.border))
            .flex()
            .gap_3()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .truncate()
                            .text_size(ui_size(17.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(ui_size(11.))
                            .text_color(rgb(colors.secondary_text))
                            .child(format!("{project}  /  {}", self.approvals.access.label())),
                    ),
            )
            .children(self.review_picker(cx, colors))
            .when(thread.is_some() && can_navigate, |bar| {
                bar.child(on_activate(
                    icon_button("thread-menu-toggle", Icon::More, "Thread actions", colors),
                    cx.listener(|this, _, _, cx| {
                        this.workspace.thread_menu = !this.workspace.thread_menu;
                        this.workspace.projects_menu = false;
                        cx.notify();
                    }),
                ))
            })
    }

    pub(in crate::ui::app) fn status_bar(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let label = if self.workspace.terminal.visible() {
            "Hide terminal"
        } else {
            "Show terminal"
        };
        div()
            .flex_none()
            .h(ui_size(27.))
            .px(ui_size(12.))
            .border_t_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.chrome))
            .text_color(rgb(colors.secondary_text))
            .text_size(ui_size(10.5))
            .flex()
            .items_center()
            .gap_2()
            .child(on_activate(
                icon_button("toggle-terminal", Icon::Terminal, label, colors).size(ui_size(21.)),
                cx.listener(|this, _, _, cx| this.toggle_terminal(cx)),
            ))
            .child(
                div()
                    .size(ui_size(6.))
                    .rounded_full()
                    .bg(rgb(if self.connected {
                        if self.turn.is_busy() {
                            colors.action
                        } else {
                            0x659B79
                        }
                    } else {
                        colors.border
                    })),
            )
            .child(
                div()
                    .id("chat-status")
                    .role(gpui::Role::Status)
                    .aria_label(self.status.clone())
                    .flex_1()
                    .truncate()
                    .child(self.status.clone()),
            )
            .child(
                div()
                    .pl_2()
                    .border_l_1()
                    .border_color(rgb(colors.border))
                    .child(concat!("OpenCodex ", env!("CARGO_PKG_VERSION"))),
            )
    }

    pub(super) fn secondary_header(
        &self,
        title: &'static str,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .h(ui_size(65.))
            .flex_none()
            .border_b_1()
            .border_color(rgb(colors.border))
            .px_6()
            .flex()
            .items_center()
            .gap_3()
            .child(on_activate(
                icon_button("back-to-thread", Icon::Back, "Back to conversation", colors),
                cx.listener(|this, _, _, cx| this.change_screen(Screen::Thread, cx)),
            ))
            .child(
                div()
                    .text_size(ui_size(17.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title),
            )
    }
}

pub(super) fn rail_fits(usage: bool, window: &Window) -> bool {
    window.viewport_size().width >= window.rem_size() * if usage { 58.75 } else { 45. }
}

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Sidebar,
    Usage,
    More,
    Terminal,
    Search,
    Plus,
    Skills,
    Plugins,
    Settings,
    Account,
    Back,
}

pub(super) fn icon_button(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    colors: Colors,
) -> gpui::Stateful<Div> {
    button(id, "", colors, false)
        .size(ui_size(28.))
        .px_0()
        .aria_label(label)
        .bg(rgb(colors.chrome))
        .border_color(gpui::transparent_black())
        .child(icon.draw(colors.secondary_text))
}

impl Icon {
    pub(super) fn draw(self, color: u32) -> impl IntoElement {
        let strokes: &[&[(f32, f32)]] = match self {
            Self::Sidebar => &[
                &[(1., 2.), (13., 2.), (13., 12.), (1., 12.), (1., 2.)],
                &[(5., 2.), (5., 12.)],
            ],
            Self::Usage => &[
                &[(2., 12.), (2., 8.)],
                &[(7., 12.), (7., 5.)],
                &[(12., 12.), (12., 2.)],
            ],
            Self::More => &[
                &[(2., 7.), (3., 7.)],
                &[(6.5, 7.), (7.5, 7.)],
                &[(11., 7.), (12., 7.)],
            ],
            Self::Terminal => &[
                &[(1., 2.), (13., 2.), (13., 12.), (1., 12.), (1., 2.)],
                &[(4., 5.), (6., 7.), (4., 9.)],
                &[(8., 9.), (10., 9.)],
            ],
            Self::Search => &[
                &[
                    (9., 4.),
                    (9., 8.),
                    (7., 10.),
                    (4., 10.),
                    (2., 8.),
                    (2., 4.),
                    (4., 2.),
                    (7., 2.),
                    (9., 4.),
                ],
                &[(8., 9.), (12., 13.)],
            ],
            Self::Plus => &[&[(2., 7.), (12., 7.)], &[(7., 2.), (7., 12.)]],
            Self::Skills => &[
                &[(1., 5.), (7., 1.), (13., 5.), (7., 9.), (1., 5.)],
                &[(1., 8.), (7., 12.), (13., 8.)],
            ],
            Self::Plugins => &[
                &[(5., 1.), (5., 5.)],
                &[(9., 1.), (9., 5.)],
                &[
                    (3., 5.),
                    (11., 5.),
                    (11., 7.),
                    (8., 10.),
                    (6., 10.),
                    (3., 7.),
                    (3., 5.),
                ],
                &[(7., 10.), (7., 13.)],
            ],
            Self::Settings => &[
                &[(1., 3.), (13., 3.)],
                &[(1., 7.), (13., 7.)],
                &[(1., 11.), (13., 11.)],
                &[(4., 1.), (4., 5.)],
                &[(10., 5.), (10., 9.)],
                &[(5., 9.), (5., 13.)],
            ],
            Self::Account => &[
                &[
                    (5., 2.),
                    (9., 2.),
                    (10., 4.),
                    (9., 6.),
                    (5., 6.),
                    (4., 4.),
                    (5., 2.),
                ],
                &[
                    (2., 12.),
                    (2., 10.),
                    (5., 8.),
                    (9., 8.),
                    (12., 10.),
                    (12., 12.),
                ],
            ],
            Self::Back => &[&[(12., 7.), (2., 7.), (6., 3.)], &[(2., 7.), (6., 11.)]],
        };
        gpui::canvas(
            |bounds, _, _| bounds,
            move |bounds, _, window, _| {
                let unit = bounds.size.width / 14.;
                let mut path = gpui::PathBuilder::stroke(unit * 1.3);
                for stroke in strokes {
                    for (index, &(x, y)) in stroke.iter().enumerate() {
                        let point = bounds.origin + gpui::point(unit * x, unit * y);
                        if index == 0 {
                            path.move_to(point);
                        } else {
                            path.line_to(point);
                        }
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            },
        )
        .size(ui_size(14.))
        .flex_none()
    }
}
