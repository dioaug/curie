use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight, Window, div,
    prelude::*, rgb,
};

use super::command_list::primary;
use crate::components::dialog::Dialog;
use crate::theme::colors::{surface, text};

/// What `:dialog test` opens, to try dialogs out with.
pub struct TestDialog {
    focus_handle: FocusHandle,
}

impl TestDialog {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl EventEmitter<DismissEvent> for TestDialog {}

impl Focusable for TestDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TestDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = div()
            .track_focus(&self.focus_handle)
            .px_3()
            .py_2()
            .rounded_lg()
            .border_2()
            // As the command palette's list.
            .border_color(rgb(surface::BORDER))
            .bg(rgb(surface::RAISED1))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(text::PRIMARY))
                    .child("Test dialog"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(primary(0.6))
                    .child("Esc or a click outside closes it."),
            );
        Dialog::new(content)
            .centered()
            .on_dismiss(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
    }
}
