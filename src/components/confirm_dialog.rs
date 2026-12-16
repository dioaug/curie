use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight, SharedString,
    Window, actions, div, prelude::*, px, rgb,
};

use super::button::{Button, ButtonCommon, ButtonVariant};
use super::dialog::Dialog;
use super::dialogs;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{surface, text};

actions!(
    confirm_dialog,
    [
        PrevButton,
        NextButton,
        /// Presses the focused button.
        PressButton,
    ]
);

/// What to say before deleting something: what goes with it, by how many and
/// its name for one, as in `(2, "card")`.
pub fn deletion_description(with_it: &[(usize, &str)]) -> String {
    let parts: Vec<String> = with_it
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, name)| match count {
            1 => format!("1 {name}"),
            _ => format!("{count} {name}s"),
        })
        .collect();
    if parts.is_empty() {
        return "This can't be undone.".to_owned();
    }
    format!("{} will be deleted too. This can't be undone.", parts.join(" and "))
}

type ConfirmHandler = Box<dyn FnOnce(&mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Cancel,
    Confirm,
}

/// Asks before doing something. To be shown with `dialogs::open`: either button
/// closes it, and Esc or a click outside is as Cancel.
pub struct ConfirmDialog {
    focus_handle: FocusHandle,
    title: SharedString,
    description: SharedString,
    /// The button the keys act on. The dialog itself has the keys.
    focused: Choice,
    danger: bool,
    /// Taken as it runs, so it runs once.
    on_confirm: Option<ConfirmHandler>,
}

impl ConfirmDialog {
    pub fn new(
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        on_confirm: impl FnOnce(&mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            title: title.into(),
            description: description.into(),
            focused: Choice::Cancel,
            danger: false,
            on_confirm: Some(Box::new(on_confirm)),
        }
    }

    /// Confirm in red, for what can't be undone.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    fn focus_button(&mut self, choice: Choice, cx: &mut Context<Self>) {
        self.focused = choice;
        cx.notify();
    }

    fn press(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        if choice == Choice::Confirm
            && let Some(on_confirm) = self.on_confirm.take()
        {
            on_confirm(window, cx);
        }
    }

    fn button(&self, choice: Choice, cx: &mut Context<Self>) -> Button {
        let (id, label, variant) = match choice {
            Choice::Cancel => ("cancel", "Cancel", ButtonVariant::Secondary),
            Choice::Confirm if self.danger => ("confirm", "Confirm", ButtonVariant::Danger),
            Choice::Confirm => ("confirm", "Confirm", ButtonVariant::Primary),
        };
        Button::new(id, label)
            .variant(variant)
            // Not under another dialog, which has the keys.
            .focused(self.focused == choice && dialogs::top(cx) == Some(cx.entity_id()))
            .on_click(cx.listener(move |this, _, window, cx| this.press(choice, window, cx)))
    }
}

impl EventEmitter<DismissEvent> for ConfirmDialog {}

impl Focusable for ConfirmDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ConfirmDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = div()
            .p_5()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(text::STRONG))
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(text::SECONDARY))
                    .child(self.description.clone()),
            );
        let footer = div()
            .px_5()
            .pb_5()
            .flex()
            .justify_end()
            .gap_3()
            .child(self.button(Choice::Cancel, cx))
            .child(self.button(Choice::Confirm, cx));
        let content = div()
            .key_context("ConfirmDialog")
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|this, _: &PrevButton, _, cx| this.focus_button(Choice::Cancel, cx)),
            )
            .on_action(
                cx.listener(|this, _: &NextButton, _, cx| this.focus_button(Choice::Confirm, cx)),
            )
            .on_action(cx.listener(|this, _: &PressButton, window, cx| {
                this.press(this.focused, window, cx)
            }))
            .flex()
            .flex_col()
            .rounded_xl()
            .border(BORDER_WIDTH)
            // As the card's dialog.
            .border_color(rgb(surface::BORDER))
            .bg(rgb(surface::BASE))
            .child(body)
            .child(footer);
        Dialog::new(content)
            .centered()
            .width(px(440.))
            .on_dismiss(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deletion_says_what_goes_too() {
        let alone = "This can't be undone.";
        assert_eq!(deletion_description(&[]), alone);
        assert_eq!(deletion_description(&[(0, "task")]), alone);
        assert_eq!(
            deletion_description(&[(1, "task")]),
            "1 task will be deleted too. This can't be undone."
        );
        assert_eq!(
            deletion_description(&[(2, "column"), (0, "card")]),
            "2 columns will be deleted too. This can't be undone."
        );
        assert_eq!(
            deletion_description(&[(1, "column"), (3, "card")]),
            "1 column and 3 cards will be deleted too. This can't be undone."
        );
    }
}
