use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Window,
    div, prelude::*, px, rgb,
};

use super::BoardView;
use super::card::{description, priority_badge};
use crate::components::checkbox::checkbox;
use crate::components::dialog::Dialog;
use crate::components::scroll_area::ScrollArea;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{surface, text};
use crate::workspace::views::task_list::task_item::{task_item, task_text};

/// A board card's title and tasks.
pub struct CardDialog {
    focus_handle: FocusHandle,
    board: Entity<BoardView>,
    column: usize,
    card: usize,
}

impl CardDialog {
    pub fn new(
        board: Entity<BoardView>,
        column: usize,
        card: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            board,
            column,
            card,
        }
    }
}

impl EventEmitter<DismissEvent> for CardDialog {}

impl Focusable for CardDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CardDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line_height = window.line_height();
        let board = self.board.read(cx);
        let content = div()
            .track_focus(&self.focus_handle)
            // Fills the panel's height, or shrinks to fit it, so the tasks
            // scroll.
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .p_5()
            .rounded_lg()
            .border(BORDER_WIDTH)
            // As the command palette's list.
            .border_color(rgb(surface::BORDER))
            .bg(rgb(surface::RAISED1))
            .when_some(board.card(self.column, self.card), |d, card| {
                let tasks = card.tasks.iter().map(|task| {
                    task_item(
                        checkbox(task.is_done(), false, false, line_height),
                        task_text(task.text.clone(), task.is_done()),
                    )
                });
                d.child(
                    div()
                        .px_2()
                        .pt_1()
                        .pb_5()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(text::STRONG))
                                        .child(card.title.clone()),
                                )
                                .children(card.priority.map(priority_badge)),
                        )
                        .children(card.description.clone().map(description)),
                )
                .when(card.tasks.is_empty(), |d| {
                    d.child(
                        div()
                            .px_2()
                            .py_1()
                            .text_color(rgb(text::MUTED))
                            .child("No tasks yet."),
                    )
                })
                .child(
                    ScrollArea::new("card-tasks")
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .children(tasks),
                )
            });
        Dialog::new(content)
            .centered()
            .width(px(600.))
            .height(px(600.))
            .on_dismiss(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
    }
}
