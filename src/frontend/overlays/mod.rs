//! Floating Toast Notification Stack & Confirmation Modal Dialogs.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/ui/toast.tsx`
//! - `apps/web/src/components/ui/dialog-styles.ts`
//! - `apps/web/src/components/settings/SettingsItemRow.tsx` (`RemoveSettingsItemDialog`)

use gpui::{AnyElement, Context, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{fade_backdrop, step_in_block},
    primitives::{
        ButtonSize, ButtonVariant, KbdVariant, animated_dialog, button, dialog_surface,
        icon_button, kbd, popover_surface,
    },
    shell::AppShell,
    theme::{Palette, TypeScale, rem},
};

pub(crate) const MAX_VISIBLE_TOASTS: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum ToastTone {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ToastItem {
    pub id: u64,
    pub tone: ToastTone,
    pub title: String,
    pub description: Option<String>,
}

/// Bounded FIFO toast notification queue with monotonic IDs.
#[derive(Clone, Debug, Default)]
pub(crate) struct ToastQueue {
    items: Vec<ToastItem>,
    next_id: u64,
}

impl ToastQueue {
    pub(crate) fn push(
        &mut self,
        tone: ToastTone,
        title: impl Into<String>,
        description: Option<String>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.items.push(ToastItem {
            id,
            tone,
            title: title.into(),
            description,
        });
        while self.items.len() > MAX_VISIBLE_TOASTS {
            self.items.remove(0);
        }
        id
    }

    pub(crate) fn dismiss(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|t| t.id != id);
        self.items.len() != before
    }

    pub(crate) fn items(&self) -> &[ToastItem] {
        &self.items
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ConfirmAction {
    ArchiveThread(String),
    UninstallPlugin(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ConfirmDialogState {
    pub title: String,
    pub description: String,
    pub confirm_label: String,
    pub destructive: bool,
    pub action: ConfirmAction,
}

/// Floating bottom-right stacked toast notifications (`toast.tsx`).
pub(crate) fn toast_stack(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    let items = shell.toasts.items();
    if items.is_empty() {
        return None;
    }
    let rm = shell.state.prefs.reduced_motion;

    let mut stack = div()
        .id("toast-stack")
        .absolute()
        .bottom(rem(16.0))
        .right(rem(16.0))
        .w(rem(340.0))
        .flex()
        .flex_col()
        .gap(rem(8.0));

    for item in items {
        let id = item.id;
        let (ic, ic_color, border_color) = match item.tone {
            ToastTone::Info => (Icon::Info, p.info_foreground, p.border),
            ToastTone::Success => (Icon::CircleCheck, p.success_foreground, p.success_border),
            ToastTone::Warning => (Icon::TriangleAlert, p.warning_foreground, p.warning_border),
            ToastTone::Error => (Icon::CircleAlert, p.error_foreground, p.error_border),
        };

        let card = popover_surface(p)
            .id(("toast-card", id as usize))
            .occlude()
            .w_full()
            .border_color(rgba(border_color))
            .px(rem(12.0))
            .py(rem(10.0))
            .flex_row()
            .items_start()
            .gap(rem(10.0))
            .child(div().pt(px(2.0)).child(icon(ic, rem(15.0), ic_color)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(TypeScale::XS)
                            .font_weight(TypeScale::WEIGHT_MEDIUM)
                            .text_color(rgba(p.foreground))
                            .child(item.title.clone()),
                    )
                    .when_some(item.description.clone(), |col, desc| {
                        col.child(
                            div()
                                .text_size(TypeScale::XS2)
                                .text_color(rgba(p.muted_foreground))
                                .child(desc),
                        )
                    }),
            )
            .child(
                icon_button(
                    ("toast-dismiss", id as usize),
                    p,
                    ButtonVariant::GhostMuted,
                    ButtonSize::IconXs,
                    Icon::X,
                    "Dismiss notification",
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toasts.dismiss(id);
                    cx.notify();
                })),
            );

        stack = stack.child(step_in_block(("anim-toast", id as usize), card, 8.0, rm));
    }

    Some(stack.into_any_element())
}

/// Centered confirmation dialog matching `DIALOG_SURFACE_CLASS` (`dialog-styles.ts`).
pub(crate) fn confirm_dialog(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    let dialog = shell.confirm_dialog.as_ref()?;
    let rm = shell.state.prefs.reduced_motion;

    let card = dialog_surface(p)
        .id("confirm-dialog-surface")
        .occlude()
        .w(rem(420.0))
        .p(rem(20.0))
        .gap(rem(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(rem(6.0))
                .child(
                    div()
                        .text_size(TypeScale::BASE)
                        .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                        .text_color(rgba(p.foreground))
                        .child(dialog.title.clone()),
                )
                .child(
                    div()
                        .text_size(TypeScale::SM)
                        .line_height(rem(20.0))
                        .text_color(rgba(p.muted_foreground))
                        .child(dialog.description.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(rem(8.0))
                .child(
                    button(
                        "confirm-dialog-cancel",
                        p,
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        Some("Cancel"),
                        None,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirm_dialog = None;
                        cx.notify();
                    })),
                )
                .child(
                    button(
                        "confirm-dialog-accept",
                        p,
                        if dialog.destructive {
                            ButtonVariant::Destructive
                        } else {
                            ButtonVariant::Default
                        },
                        ButtonSize::Sm,
                        Some(&dialog.confirm_label),
                        None,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.accept_confirm_dialog(cx);
                    })),
                ),
        );

    let backdrop = div()
        .id("confirm-dialog-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(p.backdrop))
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.confirm_dialog = None;
                cx.notify();
            }),
        );

    Some(
        div()
            .id("confirm-dialog-layer")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(fade_backdrop("anim-confirm-backdrop", backdrop, rm))
            .child(animated_dialog("anim-confirm-dialog", card, rm))
            .into_any_element(),
    )
}

/// Centered keyboard shortcuts reference modal (`Ctrl+/`).
pub(crate) fn shortcuts_dialog(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    if !shell.shortcuts_open {
        return None;
    }
    let rm = shell.state.prefs.reduced_motion;

    let groups: [(&str, &[(&str, &str)]); 3] = [
        (
            "Navigation",
            &[
                ("New thread", "Ctrl+N"),
                ("Focus thread search", "Ctrl+K"),
                ("History back / forward", "Alt+Left / Right"),
                ("Step sidebar threads", "Up / Down"),
                ("Rename active thread", "F2"),
                ("Settings", "Ctrl+,"),
                ("Usage & Context", "Ctrl+Shift+U"),
                ("Skills, Plugins & MCP", "Ctrl+Shift+E"),
            ],
        ),
        (
            "Panels & View",
            &[
                ("Toggle sidebar", "Ctrl+B"),
                ("Toggle right panel", "Ctrl+]"),
                ("Toggle terminal drawer", "Ctrl+`"),
                ("Find in thread", "Ctrl+F"),
                ("Zoom in / out / reset", "Ctrl+= / - / 0"),
                ("Keyboard shortcuts", "Ctrl+/"),
            ],
        ),
        (
            "Composer",
            &[
                ("Send / Steer", "Enter"),
                ("Insert newline", "Shift+Enter"),
                ("Always send", "Ctrl+Enter"),
                ("Select question option", "Alt+1..9"),
                ("Dismiss overlay / modal", "Esc"),
            ],
        ),
    ];

    let mut body = div().flex().flex_col().gap(rem(14.0));
    for (heading, entries) in groups {
        let mut rows = div().flex().flex_col().gap(rem(6.0));
        for (label, chord) in entries {
            rows = rows.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(rem(12.0))
                    .text_size(TypeScale::XS)
                    .child(
                        div()
                            .text_color(rgba(p.foreground))
                            .child((*label).to_owned()),
                    )
                    .child(kbd(p, KbdVariant::Outline, *chord)),
            );
        }
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(rem(6.0))
                .child(
                    div()
                        .text_size(TypeScale::XS2)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(p.muted_foreground))
                        .child(heading.to_owned()),
                )
                .child(rows),
        );
    }

    let card = dialog_surface(p)
        .id("shortcuts-dialog-surface")
        .occlude()
        .w(rem(460.0))
        .max_h(rem(580.0))
        .p(rem(20.0))
        .gap(rem(14.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(rem(12.0))
                .child(
                    div()
                        .text_size(TypeScale::BASE)
                        .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                        .text_color(rgba(p.foreground))
                        .child("Keyboard shortcuts"),
                )
                .child(
                    icon_button(
                        "shortcuts-dialog-close",
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::IconXs,
                        Icon::X,
                        "Close shortcuts dialog",
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shortcuts_open = false;
                        cx.notify();
                    })),
                ),
        )
        .child(
            div()
                .id("shortcuts-dialog-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        );

    let backdrop = div()
        .id("shortcuts-dialog-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(p.backdrop))
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.shortcuts_open = false;
                cx.notify();
            }),
        );

    Some(
        div()
            .id("shortcuts-dialog-layer")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(fade_backdrop("anim-shortcuts-backdrop", backdrop, rm))
            .child(animated_dialog("anim-shortcuts-dialog", card, rm))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_queue_assigns_monotonic_ids_caps_at_four_and_dismisses() {
        let mut q = ToastQueue::default();
        let a = q.push(ToastTone::Info, "One", None);
        let b = q.push(ToastTone::Success, "Two", Some("Detail".into()));
        let _c = q.push(ToastTone::Warning, "Three", None);
        let _d = q.push(ToastTone::Error, "Four", None);
        let e = q.push(ToastTone::Info, "Five", None);

        assert_eq!(q.items().len(), MAX_VISIBLE_TOASTS);
        assert_eq!(q.items()[0].id, b); // oldest evicted
        assert_eq!(q.items()[3].id, e);
        assert!(!q.dismiss(a));
        assert!(q.dismiss(b));
        assert_eq!(q.items().len(), 3);
    }
}
