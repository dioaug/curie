use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    Subscription, Window, div, prelude::*, px, rgb,
};

use super::BoardView;
use super::card::{description, priority_badge};
use crate::components::dialog::Dialog;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{surface, text};
use crate::workspace::views::task_list::TaskListView;

/// A board card's title and tasks. The tasks are a task list's, which takes
/// the keys, so they work just as in a task list view.
pub struct CardDialog {
    board: Entity<BoardView>,
    column: usize,
    card: usize,
    tasks: Entity<TaskListView>,
    _subscription: Subscription,
}

impl CardDialog {
    pub fn new(
        board: Entity<BoardView>,
        column: usize,
        card: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let card_tasks = board
            .read(cx)
            .card(column, card)
            .map(|card| card.tasks.clone())
            .unwrap_or_default();
        let dialog = cx.entity_id();
        let tasks = cx.new(|cx| TaskListView::new(card_tasks, window, cx).in_dialog(dialog));
        // Back to the card as they change, so its progress keeps up behind.
        let _subscription = cx.observe(&tasks, |this, _, cx| this.save_tasks(cx));
        // A task still being typed when the dialog closes is kept, as it
        // would be in a task list.
        cx.on_release(|this, cx| {
            this.tasks.update(cx, |tasks, cx| tasks.stop_typing(cx));
            this.save_tasks(cx);
        })
        .detach();
        Self {
            board,
            column,
            card,
            tasks,
            _subscription,
        }
    }

    fn save_tasks(&self, cx: &mut App) {
        let tasks = self.tasks.read(cx).tasks().clone();
        let (column, card) = (self.column, self.card);
        self.board
            .update(cx, |board, cx| board.set_card_tasks(column, card, tasks, cx));
    }
}

impl EventEmitter<DismissEvent> for CardDialog {}

impl Focusable for CardDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.tasks.focus_handle(cx)
    }
}

impl Render for CardDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let board = self.board.read(cx);
        let content = div()
            // Fills the panel's height, or shrinks to fit it, so the tasks
            // scroll.
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .rounded_xl()
            .border(BORDER_WIDTH)
            // As the command palette's list.
            .border_color(rgb(surface::BORDER))
            .bg(rgb(surface::BASE))
            .when_some(board.card(self.column, self.card), |d, card| {
                d.child(
                    div()
                        // Lines up with the tasks' checkboxes.
                        .px(px(30.))
                        .py_6()
                        .border_b(BORDER_WIDTH)
                        .border_color(rgb(surface::BORDER))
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
            })
            .child(self.tasks.clone());
        Dialog::new(content)
            .centered()
            .width(px(600.))
            .height(px(600.))
            .on_dismiss(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
    }
}
