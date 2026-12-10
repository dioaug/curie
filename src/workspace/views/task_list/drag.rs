use std::time::Instant;

use gpui::{Context, Pixels, Point, Window, div, prelude::*, px};

use super::TaskListView;
use crate::components::scroll_area::{clamp_px, scroll_list_at_edge, scroll_y};
use crate::mode::Mode;

/// The value gpui carries while a task row is dragged. Which task it is lives
/// in `TaskListView::drag`, since the task's index changes as it moves.
pub(super) struct DraggedTask;

/// gpui's own drag preview, left empty: the app draws the dragged row itself.
/// gpui puts its preview at the exact (fractional) pointer position, so
/// keeping it in the list by correcting that position jittered by a pixel.
pub(super) struct NoDragPreview;

impl Render for NoDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub(super) struct Drag {
    /// Index of the dragged task. It moves through the list as the pointer
    /// passes other rows, so this follows it.
    pub(super) task: usize,
    /// Where in the row it was grabbed.
    pub(super) grab_offset: Point<Pixels>,
    pub(super) pointer: Point<Pixels>,
    /// The row's height, for keeping its copy above the list's bottom.
    pub(super) height: Pixels,
    /// When the list last scrolled for the drag, to scroll by the time since.
    scrolled_at: Option<Instant>,
    /// Set when the whole Visual selection is dragged. Then
    /// `grab_offset` and `height` are the whole selection's.
    pub(super) group: Option<GroupDrag>,
}

/// Where a dragged selection's rows are, kept by hand: the list's layout lags
/// a frame behind the moves, and more than one pointer move can come in a
/// frame.
pub(super) struct GroupDrag {
    /// Each listed task's row height, in list order, moved along with them.
    pub(super) heights: Vec<Pixels>,
    /// The first row's top, in the list's unscrolled layout. Rows touch, so
    /// the rest follow from the heights.
    rows_top: Pixels,
}

impl GroupDrag {
    fn row_top(&self, position: usize, scroll: Pixels) -> Pixels {
        self.rows_top + scroll + self.heights[..position].iter().fold(px(0.), |a, &b| a + b)
    }
}

impl TaskListView {
    /// The listed task whose row is at `point`, on screen.
    fn row_at(&self, point: Point<Pixels>) -> Option<usize> {
        self.row_bounds()
            .iter()
            .position(|row| row.contains(&point))
    }

    /// Whether a press at `point` is on the Visual selection, which it may
    /// then drag.
    pub(super) fn grabs_selection(&self, point: Point<Pixels>) -> bool {
        self.mode == Mode::Visual
            && self
                .row_at(point)
                .is_some_and(|position| self.selection().contains(&position))
    }

    /// Starts dragging task `task`, grabbed `grab_offset` into its row; or,
    /// if it's in the Visual selection, the whole selection.
    pub(super) fn start_drag(
        &mut self,
        task: usize,
        grab_offset: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.unpin();
        let visible = self.visible();
        let Some(position) = visible.iter().position(|&i| i == task) else {
            return;
        };
        let heights: Vec<Pixels> = (0..visible.len())
            .filter_map(|p| self.list_scroll.bounds_for_item(p))
            .map(|row| row.size.height)
            .collect();
        let rows_top = self.list_scroll.bounds_for_item(0).map(|row| row.top());
        let selection = self.selection();
        let group = self.mode == Mode::Visual
            && selection.contains(&position)
            && heights.len() == visible.len();
        let mut drag = Drag {
            task,
            grab_offset,
            pointer: window.mouse_position(),
            height: heights
                .get(position)
                .copied()
                .unwrap_or(window.line_height()),
            scrolled_at: None,
            group: None,
        };
        if let (true, Some(rows_top)) = (group, rows_top) {
            let sum = |rows: &[Pixels]| rows.iter().fold(px(0.), |a, &b| a + b);
            drag.grab_offset.y += sum(&heights[selection.start..position]);
            drag.height = sum(&heights[selection.clone()]);
            drag.group = Some(GroupDrag { heights, rows_top });
        } else {
            if self.mode != Mode::Normal {
                self.enter_mode(Mode::Normal, window, cx);
            }
            self.move_cursor_to_task(task);
        }
        self.drag = Some(drag);
        self.show_cursor = false;
        cx.notify();
    }

    pub(super) fn drag_moved(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.pointer = pointer;
        self.reorder_drag(pointer);
        cx.notify();
    }

    /// Moves the dragged task into the place of the row under the pointer,
    /// once the pointer is past that row's middle. Waiting for the middle keeps
    /// rows of different heights from swapping back and forth under it.
    ///
    /// Above or below the rows on screen, the pointer counts as over the
    /// nearest one, so a task dragged past the list's edge follows the rows
    /// scrolling in.
    fn reorder_drag(&mut self, pointer: Point<Pixels>) {
        if self.drag.as_ref().is_some_and(|drag| drag.group.is_some()) {
            self.reorder_group_drag(pointer);
            return;
        }
        let Some(dragged) = self.drag.as_ref().map(|drag| drag.task) else {
            return;
        };
        let rows = self.row_bounds();
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            return;
        };
        let list = self.list_scroll.bounds();
        let top = if first.top() > list.top() {
            first.top()
        } else {
            list.top()
        };
        let bottom = if last.bottom() < list.bottom() {
            last.bottom()
        } else {
            list.bottom()
        };
        let y = clamp_px(pointer.y, top, bottom - px(1.));

        let visible = self.visible();
        let Some(from) = visible.iter().position(|&i| i == dragged) else {
            return;
        };
        let Some(to) = rows
            .iter()
            .position(|row| y >= row.top() && y < row.bottom())
        else {
            return;
        };
        let middle = rows[to].center().y;
        if to == from || (to > from && y < middle) || (to < from && y > middle) {
            return;
        }
        // Removing first shifts the tasks after `dragged`, so inserting at
        // `task` lands after it when moving down and before it when moving up.
        let task = visible[to];
        let moved = self.tasks.remove(dragged);
        self.tasks.insert(task, moved);
        if let Some(drag) = self.drag.as_mut() {
            drag.task = task;
        }
        self.cursor = to;
    }

    /// Moves a dragged selection past the row above or below it, once its copy
    /// (kept inside the rows on screen, as drawn) covers that row's middle.
    /// Measuring from the selection's edges keeps a tall neighbour from
    /// swapping back right away.
    fn reorder_group_drag(&mut self, pointer: Point<Pixels>) {
        let scroll = scroll_y(&self.list_scroll);
        let list = self.list_scroll.bounds();
        loop {
            let Some(drag) = self.drag.as_ref() else {
                return;
            };
            let Some(group) = drag.group.as_ref() else {
                return;
            };
            let len = group.heights.len();
            let rows_top = group.row_top(0, scroll);
            let rows_bottom = group.row_top(len, scroll);
            let mut top = pointer.y - drag.grab_offset.y;
            if top + drag.height > rows_bottom.min(list.bottom()) {
                top = rows_bottom.min(list.bottom()) - drag.height;
            }
            if top < rows_top.max(list.top()) {
                top = rows_top.max(list.top());
            }
            let middle =
                |position: usize| group.row_top(position, scroll) + group.heights[position] / 2.;
            let selection = self.selection();
            let down = if selection.end < len && top + drag.height > middle(selection.end) {
                true
            } else if selection.start > 0 && top < middle(selection.start - 1) {
                false
            } else {
                return;
            };
            self.shift_selection(down);
        }
    }

    /// Scrolls the list while a dragged task is held at its top or bottom,
    /// keeping the task under the pointer as rows scroll in.
    pub(super) fn scroll_for_drag(&mut self, window: &mut Window) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        if scroll_list_at_edge(&self.list_scroll, drag.pointer.y, &mut drag.scrolled_at) {
            let pointer = drag.pointer;
            self.reorder_drag(pointer);
            window.request_animation_frame();
        }
    }
}
