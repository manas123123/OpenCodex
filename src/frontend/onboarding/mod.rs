//! Full-window Authentication & Onboarding gate rendered before the chat workspace.
//!
//! Keeps the native borderless `52px` titlebar, drag region, Snap Layouts, and
//! Windows caption controls functional across every step.

pub(crate) mod model;
mod visuals;

use gpui::{
    ClipboardItem, Context, Div, Focusable, Window, WindowControlArea, div, prelude::*, px, rgba,
};

use crate::frontend::{
    icons::{Icon, brand_mark, icon},
    primitives::{
        BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, InputSize, InputState, badge, button,
        input_frame,
    },
    shell::{AppShell, caption_buttons},
    state::project_display_name,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

pub(crate) use model::{AuthMethod, OnboardingState, OnboardingStep};

/// Opens an auth/verification URL in the user's default browser without blocking the UI thread.
pub(crate) fn open_url_in_browser(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

pub(crate) fn onboarding_view(
    shell: &AppShell,
    window: &Window,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> impl IntoElement {
    let rm = shell.state.prefs.reduced_motion;
    let visible = shell.window_visible;
    let step = &shell.onboarding.step;

    let topbar = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .h(rem(52.0))
        .w_full()
        .pl(rem(16.0))
        .window_control_area(WindowControlArea::Drag)
        .child(
            div()
                .flex()
                .items_center()
                .gap(rem(8.0))
                .child(brand_mark(18.0, p))
                .child(
                    div()
                        .text_size(TypeScale::SM)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(p.foreground))
                        .child("Open Codex"),
                ),
        )
        .child(caption_buttons(window, p));

    let body_content = match step {
        OnboardingStep::Checking => checking_card(shell, p),
        OnboardingStep::CliUnavailable { message } => cli_unavailable_card(message, cx, p),
        OnboardingStep::AuthRequired => auth_required_card(shell, cx, p),
        OnboardingStep::AuthInProgress {
            method,
            login_id,
            auth_url,
            verification_url,
            user_code,
        } => auth_in_progress_card(
            shell,
            *method,
            login_id.clone(),
            auth_url.clone(),
            verification_url.clone(),
            user_code.clone(),
            cx,
            p,
        ),
        OnboardingStep::AuthError { message } => auth_error_card(message, cx, p),
        OnboardingStep::Setup {
            account_label,
            plan_label,
            email,
        } => setup_card(
            shell,
            account_label,
            plan_label.as_deref(),
            email.as_deref(),
            cx,
            p,
        ),
        OnboardingStep::Ready => div(),
    };

    let mut root = div()
        .id("onboarding-root")
        .size_full()
        .flex()
        .flex_col()
        .bg(rgba(p.background))
        .text_color(rgba(p.foreground))
        .child(topbar)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .px(rem(24.0))
                .pb(rem(32.0))
                .child(
                    div()
                        .w_full()
                        .max_w(rem(440.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(rem(20.0))
                        .child(visuals::readiness_emblem(step, p, rm, visible))
                        .child(body_content)
                        .child(visuals::step_progress_track(step, p, rm)),
                ),
        );

    if shell.onboarding.preview_only {
        root = root.child(preview_step_switcher(shell, cx, p));
    }

    root
}

fn heading(title: impl Into<String>, subtitle: impl Into<String>, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(rem(6.0))
        .text_center()
        .child(
            div()
                .text_size(TypeScale::XL)
                .font_weight(TypeScale::WEIGHT_MEDIUM)
                .text_color(rgba(p.foreground))
                .child(title.into()),
        )
        .child(
            div()
                .text_size(TypeScale::SM)
                .text_color(rgba(p.muted_foreground))
                .child(subtitle.into()),
        )
}

fn checking_card(shell: &AppShell, p: &Palette) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(rem(16.0))
        .child(heading(
            "Starting Open Codex",
            "Checking your local Codex CLI and account status.",
            p,
        ))
        .child(visuals::verification_pipeline(&shell.onboarding, p))
}

fn cli_unavailable_card(message: &str, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let diag = message.to_owned();
    let diag_copy = diag.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(rem(16.0))
        .child(heading(
            "Codex CLI unavailable",
            "Install or update the official Codex CLI, then retry connecting.",
            p,
        ))
        .child(
            div()
                .w_full()
                .p(rem(12.0))
                .rounded(Radius::LG)
                .bg(rgba(p.error_surface))
                .border_1()
                .border_color(rgba(p.error_border))
                .font_family(FONT_MONO)
                .text_size(TypeScale::XS)
                .text_color(rgba(p.error_foreground))
                .child(diag),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(rem(8.0))
                .child(
                    button(
                        "onboard-cli-retry",
                        p,
                        ButtonVariant::Default,
                        ButtonSize::Default,
                        Some("Retry"),
                        Some(Icon::RefreshCw),
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.onboarding.on_retry_check();
                        this.reconnect_live(window, cx);
                    })),
                )
                .child(
                    button(
                        "onboard-cli-copy",
                        p,
                        ButtonVariant::Outline,
                        ButtonSize::Default,
                        Some("Copy diagnostics"),
                        Some(Icon::Copy),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(diag_copy.clone()));
                        this.push_toast(
                            crate::frontend::overlays::ToastTone::Info,
                            "Diagnostics copied",
                            None,
                            cx,
                        );
                    })),
                ),
        )
}

fn auth_required_card(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(rem(16.0))
        .child(heading(
            "Sign in to Open Codex",
            "Authenticate directly through your official Codex CLI session.",
            p,
        ))
        .child(
            button(
                "onboard-login-chatgpt",
                p,
                ButtonVariant::Default,
                ButtonSize::Default,
                Some("Sign in with ChatGPT"),
                Some(Icon::ArrowRight),
                false,
            )
            .w_full()
            .on_click(cx.listener(|this, _, _, cx| {
                this.start_onboarding_login(AuthMethod::ChatGpt, None, cx);
            })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(rem(8.0))
                .child(
                    button(
                        "onboard-login-device",
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::Xs,
                        Some("Use device code"),
                        None,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.start_onboarding_login(AuthMethod::DeviceCode, None, cx);
                    })),
                )
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.border))
                        .child("·"),
                )
                .child(
                    button(
                        "onboard-login-apikey-toggle",
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::Xs,
                        Some(if shell.onboarding.api_key_open {
                            "Hide API key"
                        } else {
                            "Use API key"
                        }),
                        None,
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.onboarding.api_key_open = !this.onboarding.api_key_open;
                        if this.onboarding.api_key_open {
                            this.api_key_input
                                .read(cx)
                                .focus_handle(cx)
                                .focus(window, cx);
                        }
                        cx.notify();
                    })),
                ),
        );

    if shell.onboarding.api_key_open {
        card = card.child(
            div()
                .w_full()
                .p(rem(12.0))
                .rounded(Radius::LG)
                .bg(rgba(p.card))
                .border_1()
                .border_color(rgba(p.border))
                .flex()
                .flex_col()
                .gap(rem(10.0))
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.muted_foreground))
                        .child("Passed straight to Codex CLI and never saved by Open Codex."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(rem(8.0))
                        .child(
                            div().flex_1().min_w_0().child(
                                input_frame(p, InputSize::Default, InputState::Idle)
                                    .child(shell.api_key_input.clone()),
                            ),
                        )
                        .child(
                            button(
                                "onboard-login-apikey-submit",
                                p,
                                ButtonVariant::Secondary,
                                ButtonSize::Default,
                                Some("Continue"),
                                None,
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let key = this.api_key_input.read(cx).value().trim().to_owned();
                                if key.is_empty() {
                                    this.push_toast(
                                        crate::frontend::overlays::ToastTone::Warning,
                                        "Enter an API key first",
                                        None,
                                        cx,
                                    );
                                    return;
                                }
                                this.api_key_input.update(cx, |input, cx| {
                                    input.clear(cx);
                                });
                                this.start_onboarding_login(AuthMethod::ApiKey, Some(key), cx);
                            })),
                        ),
                ),
        );
    }

    card
}

#[allow(clippy::too_many_arguments)]
fn auth_in_progress_card(
    shell: &AppShell,
    method: AuthMethod,
    login_id: Option<String>,
    auth_url: Option<String>,
    verification_url: Option<String>,
    user_code: Option<String>,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Div {
    let url = auth_url.or(verification_url);
    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(rem(16.0))
        .child(heading(
            "Waiting for sign-in",
            format!("Complete {} to continue.", method.label()),
            p,
        ))
        .child(visuals::verification_pipeline(&shell.onboarding, p));

    if let Some(code) = user_code {
        let code_copy = code.clone();
        card = card.child(
            div()
                .w_full()
                .px(rem(14.0))
                .py(rem(12.0))
                .rounded(Radius::LG)
                .bg(rgba(p.card))
                .border_1()
                .border_color(rgba(p.border))
                .flex()
                .items_center()
                .justify_between()
                .gap(rem(10.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(2.0))
                        .child(
                            div()
                                .text_size(TypeScale::XS)
                                .text_color(rgba(p.muted_foreground))
                                .child("One-time device code"),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(TypeScale::LG)
                                .font_weight(TypeScale::WEIGHT_MEDIUM)
                                .text_color(rgba(p.foreground))
                                .child(code),
                        ),
                )
                .child(
                    button(
                        "onboard-copy-code",
                        p,
                        ButtonVariant::Outline,
                        ButtonSize::Xs,
                        Some("Copy code"),
                        Some(Icon::Copy),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(code_copy.clone()));
                        this.push_toast(
                            crate::frontend::overlays::ToastTone::Info,
                            "Device code copied",
                            None,
                            cx,
                        );
                    })),
                ),
        );
    }

    let mut actions = div().flex().items_center().gap(rem(8.0));
    if let Some(target_url) = url {
        let open_url = target_url.clone();
        let copy_url = target_url;
        actions = actions
            .child(
                button(
                    "onboard-open-browser",
                    p,
                    ButtonVariant::Secondary,
                    ButtonSize::Default,
                    Some("Open browser"),
                    Some(Icon::ExternalLink),
                    false,
                )
                .on_click(move |_, _, _| {
                    open_url_in_browser(&open_url);
                }),
            )
            .child(
                button(
                    "onboard-copy-url",
                    p,
                    ButtonVariant::Outline,
                    ButtonSize::Default,
                    Some("Copy link"),
                    Some(Icon::Copy),
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy_url.clone()));
                    this.push_toast(
                        crate::frontend::overlays::ToastTone::Info,
                        "Sign-in link copied",
                        None,
                        cx,
                    );
                })),
            );
    }

    actions = actions.child(
        button(
            "onboard-cancel-login",
            p,
            ButtonVariant::GhostMuted,
            ButtonSize::Default,
            Some("Cancel"),
            None,
            false,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.cancel_onboarding_login(login_id.clone(), cx);
        })),
    );

    card.child(actions)
}

fn auth_error_card(message: &str, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(rem(16.0))
        .child(heading(
            "Sign-in failed",
            "Please try again or choose another sign-in method.",
            p,
        ))
        .child(
            div()
                .w_full()
                .p(rem(12.0))
                .rounded(Radius::LG)
                .bg(rgba(p.error_surface))
                .border_1()
                .border_color(rgba(p.error_border))
                .text_size(TypeScale::XS)
                .text_color(rgba(p.error_foreground))
                .child(message.to_owned()),
        )
        .child(
            button(
                "onboard-error-retry",
                p,
                ButtonVariant::Default,
                ButtonSize::Default,
                Some("Try again"),
                Some(Icon::RefreshCw),
                false,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.onboarding.on_login_canceled();
                cx.notify();
            })),
        )
}

fn setup_card(
    shell: &AppShell,
    account_label: &str,
    plan_label: Option<&str>,
    email: Option<&str>,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Div {
    let active_project = shell.state.active_project_path().map(project_display_name);
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(rem(16.0))
        .child(heading(
            "Welcome to Open Codex",
            "Your Codex session is ready. Confirm a workspace folder to start.",
            p,
        ))
        .child(
            div()
                .w_full()
                .p(rem(14.0))
                .rounded(Radius::LG)
                .bg(rgba(p.card))
                .border_1()
                .border_color(rgba(p.border))
                .flex()
                .flex_col()
                .gap(rem(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(8.0))
                                .child(icon(Icon::CircleCheck, rem(15.0), p.success))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(TypeScale::SM)
                                                .font_weight(TypeScale::WEIGHT_MEDIUM)
                                                .text_color(rgba(p.foreground))
                                                .child(account_label.to_owned()),
                                        )
                                        .when_some(email, |col, addr| {
                                            col.child(
                                                div()
                                                    .text_size(TypeScale::XS)
                                                    .text_color(rgba(p.muted_foreground))
                                                    .child(addr.to_owned()),
                                            )
                                        }),
                                ),
                        )
                        .when_some(plan_label, |row, plan| {
                            row.child(badge(
                                p,
                                BadgeVariant::Secondary,
                                BadgeSize::Default,
                                plan.to_owned(),
                                None,
                            ))
                        }),
                )
                .child(div().h(px(1.0)).w_full().bg(rgba(p.border)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(8.0))
                                .min_w_0()
                                .child(icon(Icon::Folder, rem(14.0), p.muted_foreground))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(TypeScale::SM)
                                        .text_color(rgba(p.foreground))
                                        .child(
                                            active_project
                                                .unwrap_or_else(|| "No folder selected".into()),
                                        ),
                                ),
                        )
                        .child(
                            button(
                                "onboard-choose-folder",
                                p,
                                ButtonVariant::Outline,
                                ButtonSize::Xs,
                                Some("Choose folder"),
                                None,
                                false,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.prompt_add_project(window, cx);
                                },
                            )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.muted_foreground))
                        .child("Default access mode")
                        .child(badge(
                            p,
                            BadgeVariant::Secondary,
                            BadgeSize::Default,
                            "Read only",
                            None,
                        )),
                ),
        )
        .child(
            button(
                "onboard-finish",
                p,
                ButtonVariant::Default,
                ButtonSize::Default,
                Some("Continue to Open Codex"),
                Some(Icon::ArrowRight),
                false,
            )
            .w_full()
            .on_click(cx.listener(|this, _, _, cx| {
                this.finish_onboarding(cx);
            })),
        )
}

fn preview_step_switcher(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let steps: [(&'static str, OnboardingStep); 6] = [
        ("Checking", OnboardingStep::Checking),
        (
            "CLI Error",
            OnboardingStep::CliUnavailable {
                message: "codex-cli not found on PATH (preview fixture)".into(),
            },
        ),
        ("Sign In", OnboardingStep::AuthRequired),
        (
            "Waiting",
            OnboardingStep::AuthInProgress {
                method: AuthMethod::DeviceCode,
                login_id: Some("prev-login".into()),
                auth_url: None,
                verification_url: Some("https://auth.openai.com/codex/device".into()),
                user_code: Some("ABCD-1234".into()),
            },
        ),
        (
            "Auth Error",
            OnboardingStep::AuthError {
                message: "Sign-in timed out before authorization completed (preview fixture)"
                    .into(),
            },
        ),
        (
            "Setup",
            OnboardingStep::Setup {
                account_label: "ChatGPT".into(),
                plan_label: Some("pro".into()),
                email: Some("dev@example.com".into()),
            },
        ),
    ];

    let active_stage = std::mem::discriminant(&shell.onboarding.step);
    div()
        .w_full()
        .flex_shrink_0()
        .py(rem(12.0))
        .px(rem(16.0))
        .border_t_1()
        .border_color(rgba(p.border))
        .bg(rgba(with_alpha(p.card, 0xCC)))
        .flex()
        .items_center()
        .justify_center()
        .flex_wrap()
        .gap(rem(6.0))
        .child(
            div()
                .font_family(FONT_MONO)
                .text_size(TypeScale::XS)
                .text_color(rgba(p.muted_foreground))
                .mr(rem(6.0))
                .child("PREVIEW:"),
        )
        .children(steps.into_iter().enumerate().map(|(idx, (label, target))| {
            let selected = std::mem::discriminant(&target) == active_stage;
            button(
                ("onboard-prev-step", idx),
                p,
                if selected {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::GhostMuted
                },
                ButtonSize::Micro,
                Some(label),
                None,
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.onboarding = OnboardingState::new_onboarding_preview(target.clone());
                cx.notify();
            }))
        }))
}
