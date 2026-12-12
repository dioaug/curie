use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight, Window, div,
    SharedString, prelude::*, rgb,
};

use super::command_list::primary;
use crate::components::dialog::Dialog;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{surface, text};

/// What `:dialog test` opens, to try dialogs out with.
pub struct TestDialog {
    focus_handle: FocusHandle,
    title: SharedString,
    content: SharedString,
}

impl TestDialog {
    /// Without a title or content, it says what it is.
    pub fn new(
        title: Option<SharedString>,
        content: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            title: title.unwrap_or("Test dialog".into()),
            content: content.unwrap_or("Esc or a click outside closes it.".into()),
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
            .border(BORDER_WIDTH)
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
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(primary(0.6))
                    .child(self.content.clone()),
            );
        Dialog::new(content)
            .centered()
            .on_dismiss(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
    }
}
