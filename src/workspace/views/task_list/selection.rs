use std::ops::Range;

use super::TaskListView;
use crate::components::scroll_area::{reveal_row, swapped_row};
use crate::mode::Mode;

impl TaskListView {
    pub(super) fn in_visual_selection(&self) -> bool {
        self.mode == Mode::Visual || (self.mode == Mode::Command && self.command_from_visual)
    }

    /// Whether a Visual selection spans more than one task, so the cursor's
    /// menu acts on them all.
    pub(super) fn selecting_many(&self) -> bool {
        self.in_visual_selection() && self.selection().len() > 1
    }

    pub(super) fn move_cursor_to_task(&mut self, task: usize) {
        if let Some(position) = self.visible().iter().position(|&i| i == task) {
            self.cursor = position;
        }
    }

    /// Positions in the filtered list that Normal/Visual commands act on.
    pub(super) fn selection(&self) -> Range<usize> {
        if self.visible().is_empty() {
            return 0..0;
        }
        if self.in_visual_selection() {
            self.cursor.min(self.visual_anchor)..self.cursor.max(self.visual_anchor) + 1
        } else {
            self.cursor..self.cursor + 1
        }
    }

    /// Indexes into `tasks` of the selection.
    fn selected_tasks(&self) -> Vec<usize> {
        self.visible()[self.selection()].to_vec()
    }

    pub(super) fn move_cursor(&mut self, position: usize) {
        self.cursor = position.min(self.visible().len().saturating_sub(1));
        match self.list_scroll.bounds_for_item(self.cursor) {
            Some(row) => reveal_row(&self.list_scroll, row),
            None => self.list_scroll.scroll_to_item(self.cursor),
        }
    }

    /// Scrolls to the row at `from` after it swaps places with `to`.
    pub(super) fn reveal_swapped_row(&self, from: usize, to: usize) {
        match swapped_row(&self.list_scroll, from, to) {
            Some(row) => reveal_row(&self.list_scroll, row),
            None => self.list_scroll.scroll_to_item(to),
        }
    }

    pub(super) fn clamp_cursor(&mut self) {
        let last = self.visible().len().saturating_sub(1);
        self.cursor = self.cursor.min(last);
        self.visual_anchor = self.visual_anchor.min(last);
    }

    /// Marks the selected tasks done, or undone if they all already are.
    pub(super) fn toggle_selection(&mut self) {
        let all_done = self.selected_tasks().iter().all(|&i| self.tasks[i].done);
        self.set_selection_done(!all_done);
    }

    pub(super) fn set_selection_done(&mut self, done: bool) {
        for i in self.selected_tasks() {
            self.tasks[i].set_done(done);
        }
        // Changed tasks may have left the filtered list.
        self.clamp_cursor();
    }

    pub(super) fn delete_selection(&mut self) {
        let selected = self.selected_tasks();
        self.cursor = self.selection().start;
        for i in selected.into_iter().rev() {
            self.tasks.remove(i);
        }
        self.clamp_cursor();
    }

    /// Moves the selection one row down (or up) the list, past the task next
    /// to it; with a filter on, hidden tasks between them stay where they are.
    pub(super) fn shift_selection(&mut self, down: bool) {
        let visible = self.visible();
        let selection = self.selection();
        let rows = if down {
            selection.start..selection.end + 1
        } else {
            selection.start - 1..selection.end
        };
        // Swaps the neighbour past each selected task in turn.
        let slots = &visible[rows.clone()];
        if down {
            for pair in slots.windows(2).rev() {
                self.tasks.swap(pair[0], pair[1]);
            }
        } else {
            for pair in slots.windows(2) {
                self.tasks.swap(pair[0], pair[1]);
            }
        }
        if let Some(group) = self.drag.as_mut().and_then(|drag| drag.group.as_mut()) {
            if down {
                group.heights[rows].rotate_right(1);
            } else {
                group.heights[rows].rotate_left(1);
            }
        }
        let step = |position: &mut usize| {
            if down {
                *position += 1;
            } else {
                *position -= 1;
            }
        };
        step(&mut self.cursor);
        // Outside Visual mode it's left over, and may be at either end.
        if self.in_visual_selection() {
            step(&mut self.visual_anchor);
        }
    }
}
