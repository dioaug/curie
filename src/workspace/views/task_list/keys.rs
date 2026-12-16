use std::time::Instant;

use gpui::{Action, App, Context, Div, KeyContext, Window, actions, prelude::*};

use super::TaskListView;
use crate::actions::{
    Cancel, Delete, Edit, EditAtStart, MoveDown, MoveToBottom, MoveToTop, MoveUp, NewAbove,
    NewBelow, NextTab, PrevTab, ToggleVisual,
};
use crate::layout::view_tabs::ViewTab;
use crate::mode::Mode;
use crate::model::task::Filter;

actions!(
    task_list,
    [
        ToggleDone,
        /// Moves the selection (in Normal mode, the cursor's task) past its
        /// neighbour; in New mode, where the new task goes.
        MoveTaskDown,
        MoveTaskUp,
    ]
);

/// Runs `handler` for action `A`, as a key press: see `key_pressed`.
fn on<A: Action>(
    cx: &mut Context<TaskListView>,
    handler: fn(&mut TaskListView, &mut Window, &mut Context<TaskListView>),
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |this, _: &A, window, cx| {
        this.key_pressed(cx);
        handler(this, window, cx);
        this.show_cursor = true;
        cx.notify();
    })
}

impl TaskListView {
    pub(super) fn on_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        let mut context = KeyContext::default();
        context.add("TaskList");
        context.set("mode", self.mode.context_name());
        root.key_context(context)
            // Keys that no action took.
            .on_key_down(cx.listener(|this, _, _, cx| this.key_pressed(cx)))
            .on_action(cx.listener(Self::cancel))
            .on_action(on::<MoveDown>(cx, |this, _, _| {
                this.move_cursor(this.cursor + 1);
                this.moved_at = Some(Instant::now());
            }))
            .on_action(on::<MoveUp>(cx, |this, _, _| {
                this.move_cursor(this.cursor.saturating_sub(1));
                this.moved_at = Some(Instant::now());
            }))
            .on_action(on::<MoveToTop>(cx, |this, _, _| this.move_cursor(0)))
            .on_action(on::<MoveToBottom>(cx, |this, _, _| {
                this.move_cursor(usize::MAX)
            }))
            .on_action(on::<Edit>(cx, |this, window, cx| {
                if this.has_rows() {
                    this.enter_mode(Mode::Edit, window, cx);
                }
            }))
            .on_action(on::<EditAtStart>(cx, |this, window, cx| {
                if this.has_rows() {
                    this.enter_mode(Mode::Edit, window, cx);
                    this.editor.update(cx, |editor, cx| editor.move_to(0, cx));
                }
            }))
            .on_action(on::<NewBelow>(cx, |this, window, cx| {
                this.new_task(false, window, cx)
            }))
            .on_action(on::<NewAbove>(cx, |this, window, cx| {
                this.new_task(true, window, cx)
            }))
            .on_action(on::<ToggleVisual>(cx, |this, window, cx| {
                if this.mode == Mode::Visual {
                    this.enter_mode(Mode::Normal, window, cx);
                } else if this.has_rows() {
                    this.enter_mode(Mode::Visual, window, cx);
                }
            }))
            .on_action(on::<ToggleDone>(cx, |this, window, cx| {
                if this.has_rows() {
                    this.toggle_selection();
                    this.enter_mode(Mode::Normal, window, cx);
                }
            }))
            .on_action(on::<Delete>(cx, |this, window, cx| {
                if this.has_rows() {
                    this.delete_selection();
                    this.enter_mode(Mode::Normal, window, cx);
                }
            }))
            .on_action(on::<MoveTaskDown>(cx, |this, _, _| this.move_task(true)))
            .on_action(on::<MoveTaskUp>(cx, |this, _, _| this.move_task(false)))
            .on_action(on::<NextTab>(cx, |this, window, cx| {
                this.set_filter(this.filter.step(true), window, cx)
            }))
            .on_action(on::<PrevTab>(cx, |this, window, cx| {
                this.set_filter(this.filter.step(false), window, cx)
            }))
    }

    /// Any key closes a task's menu, and unpins the task a click toggled.
    fn key_pressed(&mut self, cx: &mut Context<Self>) {
        if self.task_menu.take().is_some() {
            cx.notify();
        }
        self.unpin();
    }

    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        // With a task's menu open, Esc only closes it.
        if self.task_menu.take().is_some() {
            cx.notify();
            return;
        }
        // Nothing to leave: on to the dialog, which closes.
        if self.dialog.is_some() && self.mode == Mode::Normal {
            cx.propagate();
            return;
        }
        self.unpin();
        // Leaving a text field doesn't bring the cursor's outline back.
        if !self.mode.is_typing() {
            self.show_cursor = true;
        }
        self.enter_mode(Mode::Normal, window, cx);
    }

    fn has_rows(&self) -> bool {
        !self.visible().is_empty()
    }

    fn new_task(&mut self, above: bool, window: &mut Window, cx: &mut Context<Self>) {
        // A new task isn't done, so it would vanish from this view.
        if self.filter == Filter::Done {
            self.set_filter(Filter::All, window, cx);
        }
        self.new_task_index = match (self.has_rows(), above) {
            (false, _) => 0,
            (true, true) => self.cursor,
            (true, false) => self.cursor + 1,
        };
        self.list_scroll.scroll_to_item(self.new_task_index);
        self.enter_mode(Mode::New, window, cx);
    }

    fn move_task(&mut self, down: bool) {
        if self.mode == Mode::New {
            let len = self.visible().len();
            let index = self.new_task_index.min(len);
            self.new_task_index = if down {
                (index + 1).min(len)
            } else {
                index.saturating_sub(1)
            };
            self.reveal_swapped_row(index, self.new_task_index);
        } else {
            let selection = self.selection();
            let neighbour = if down {
                Some(selection.end).filter(|&n| n < self.visible().len())
            } else {
                selection.start.checked_sub(1)
            };
            if let Some(neighbour) = neighbour {
                // The row leading the way swaps with the neighbour.
                let leading = if down {
                    selection.end - 1
                } else {
                    selection.start
                };
                self.reveal_swapped_row(leading, neighbour);
                self.shift_selection(down);
            }
        }
        self.moved_at = Some(Instant::now());
    }
}
