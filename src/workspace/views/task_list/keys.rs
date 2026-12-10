use std::time::Instant;

use gpui::{Context, KeyDownEvent, Window};

use super::TaskListView;
use crate::layout::sidebar::SIDEBAR_ITEMS;
use crate::mode::Mode;
use crate::model::task::Filter;

impl TaskListView {
    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Any key closes a task's menu; Esc does nothing else.
        if self.task_menu.take().is_some() {
            cx.notify();
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                return;
            }
        }
        self.unpin();
        let ks = &event.keystroke;
        let key = ks.key.as_str();

        let only_ctrl = ks.modifiers.control
            && !ks.modifiers.shift
            && !ks.modifiers.alt
            && !ks.modifiers.platform;
        if only_ctrl && key == "s" {
            let mode = if self.mode == Mode::Switch {
                Mode::Normal
            } else {
                Mode::Switch
            };
            self.enter_mode(mode, window, cx);
            cx.stop_propagation();
            return;
        }
        if self.mode == Mode::New && only_ctrl && matches!(key, "j" | "k") {
            let len = self.visible().len();
            let index = self.new_task_index.min(len);
            self.new_task_index = if key == "j" {
                (index + 1).min(len)
            } else {
                index.saturating_sub(1)
            };
            self.reveal_swapped_row(index, self.new_task_index);
            self.moved_at = Some(Instant::now());
            cx.stop_propagation();
            cx.notify();
            return;
        }

        // Moves the selection (in Normal mode, the cursor's task) past its
        // neighbour in the list.
        if matches!(self.mode, Mode::Normal | Mode::Visual) && only_ctrl && matches!(key, "j" | "k")
        {
            let down = key == "j";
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
            self.moved_at = Some(Instant::now());
            self.show_cursor = true;
            cx.stop_propagation();
            cx.notify();
            return;
        }

        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }

        // While typing, keys go to the text field; only Esc is ours.
        if self.mode.is_typing() {
            if key == "escape" {
                self.enter_mode(self.mode_after_typing(), window, cx);
                cx.stop_propagation();
            }
            return;
        }

        if self.mode == Mode::Switch {
            let last = SIDEBAR_ITEMS.len() - 1;
            match (key, ks.modifiers.shift) {
                ("j" | "down", false) => self.sidebar_cursor = (self.sidebar_cursor + 1).min(last),
                ("k" | "up", false) => self.sidebar_cursor = self.sidebar_cursor.saturating_sub(1),
                ("g", false) => self.sidebar_cursor = 0,
                ("g", true) => self.sidebar_cursor = last,
                ("enter" | "space", false) => {
                    self.select_sidebar_item(self.sidebar_cursor, window, cx)
                }
                ("escape", _) => self.enter_mode(Mode::Normal, window, cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }

        let has_tasks = !self.visible().is_empty();
        match (key, ks.modifiers.shift) {
            ("j" | "down", false) => {
                self.move_cursor(self.cursor + 1);
                self.moved_at = Some(Instant::now());
            }
            ("k" | "up", false) => {
                self.move_cursor(self.cursor.saturating_sub(1));
                self.moved_at = Some(Instant::now());
            }
            ("g", false) => self.move_cursor(0),
            ("g", true) => self.move_cursor(usize::MAX),
            ("i" | "a", false) if has_tasks && self.mode == Mode::Normal => {
                self.enter_mode(Mode::Edit, window, cx)
            }
            ("i", true) if has_tasks && self.mode == Mode::Normal => {
                self.enter_mode(Mode::Edit, window, cx);
                self.editor.update(cx, |editor, cx| editor.move_to(0, cx));
            }
            ("o", shift) => {
                // A new task isn't done, so it would vanish from this view.
                if self.filter == Filter::Done {
                    self.set_filter(Filter::All, window, cx);
                }
                let has_tasks = !self.visible().is_empty();
                self.new_task_index = match (has_tasks, shift) {
                    (false, _) => 0,
                    (true, true) => self.cursor,
                    (true, false) => self.cursor + 1,
                };
                self.list_scroll.scroll_to_item(self.new_task_index);
                self.enter_mode(Mode::New, window, cx);
            }
            (":", _) => self.enter_mode(Mode::Command, window, cx),
            ("v", _) if self.mode == Mode::Visual => self.enter_mode(Mode::Normal, window, cx),
            ("v", _) if has_tasks => self.enter_mode(Mode::Visual, window, cx),
            ("escape", _) => self.enter_mode(Mode::Normal, window, cx),
            ("x" | "space" | "enter", false) if has_tasks => {
                self.toggle_selection();
                self.enter_mode(Mode::Normal, window, cx);
            }
            ("d", false) if has_tasks => {
                self.delete_selection();
                self.enter_mode(Mode::Normal, window, cx);
            }
            _ => return,
        }
        self.show_cursor = true;
        // Mark the key as handled, so e.g. the `i` that switches to Edit mode
        // isn't also typed into the editor.
        cx.stop_propagation();
        cx.notify();
    }
}
