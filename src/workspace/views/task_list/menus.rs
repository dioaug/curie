use gpui::{Context, FontWeight, div, prelude::*, rgb};

use super::TaskListView;
use crate::components::button::{Button, ButtonCommon, ButtonVariant};
use crate::components::dropdown_menu::{DropdownMenu, dropdown_menu_divider};
use crate::mode::Mode;
use crate::theme::colors::text;

impl TaskListView {
    /// The actions for task `i`, opened from its row's ⋮ button; or, while
    /// several tasks are selected, for all of them.
    pub(super) fn task_menu(&self, i: usize, cx: &mut Context<Self>) -> DropdownMenu {
        if self.selecting_many() {
            return self.selection_menu(cx);
        }
        DropdownMenu::new("task-menu")
            .child(
                Button::new("edit", "Edit")
                    .ghost(true)
                    .full_width(true)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.task_menu = None;
                        if this.mode != Mode::Normal {
                            this.enter_mode(Mode::Normal, window, cx);
                        }
                        this.unpin();
                        this.move_cursor_to_task(i);
                        this.enter_mode(Mode::Edit, window, cx);
                        this.editor
                            .update(cx, |editor, cx| editor.select_all_text(cx));
                        cx.notify();
                    })),
            )
            .child(dropdown_menu_divider())
            .child(
                Button::new("delete", "Delete")
                    .variant(ButtonVariant::Danger)
                    .ghost(true)
                    .full_width(true)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.task_menu = None;
                        // Finish any edit or selection first: removing a task
                        // shifts the indexes.
                        if this.mode != Mode::Normal {
                            this.enter_mode(Mode::Normal, window, cx);
                        }
                        this.unpin();
                        this.tasks.remove(&[i]);
                        this.clamp_cursor();
                        cx.notify();
                    })),
            )
    }

    fn selection_menu(&self, cx: &mut Context<Self>) -> DropdownMenu {
        DropdownMenu::new("selection-menu")
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(rgb(text::SECONDARY))
                    .font_weight(FontWeight::BOLD)
                    .child(format!("{} selected", self.selection().len())),
            )
            .child(self.mark_selection_button(true, cx))
            .child(self.mark_selection_button(false, cx))
            .child(dropdown_menu_divider())
            .child(
                Button::new("delete", "Delete")
                    .variant(ButtonVariant::Danger)
                    .ghost(true)
                    .full_width(true)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.task_menu = None;
                        this.unpin();
                        this.delete_selection();
                        this.enter_mode(Mode::Normal, window, cx);
                        cx.notify();
                    })),
            )
    }

    fn mark_selection_button(&self, done: bool, cx: &mut Context<Self>) -> Button {
        let (id, label) = if done {
            ("mark-done", "Mark as Done")
        } else {
            ("mark-in-progress", "Mark as In Progress")
        };
        Button::new(id, label)
            .ghost(true)
            .full_width(true)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.task_menu = None;
                this.unpin();
                this.set_selection_done(done);
                this.enter_mode(Mode::Normal, window, cx);
                cx.notify();
            }))
    }
}
