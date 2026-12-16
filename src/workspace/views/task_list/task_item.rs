use gpui::{
    Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, SharedString, Styled,
    div, prelude::FluentBuilder, rgb, rgba, transparent_black,
};

use crate::assets::ELLIPSIS_ICON;
use crate::components::button::{ButtonCommon, ButtonSize};
use crate::components::checkbox::{checkbox, pending_checkbox};
use crate::components::icon_button::IconButton;
use crate::model::task::Task;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{ACCENT, surface, text};

/// The row every task is drawn with: a checkbox, then the body, which takes
/// the rest of the width. Callers add ids, events, colors and any trailing
/// children.
pub fn task_item(checkbox: impl IntoElement, body: impl IntoElement) -> Div {
    div()
        .flex()
        .items_start()
        .gap_3()
        .px_2()
        .py_1()
        // Always there, so a colored border doesn't shift the layout.
        .border(BORDER_WIDTH)
        .border_color(transparent_black())
        .rounded_lg()
        .child(checkbox)
        .child(
            div()
                .flex_1()
                // Let the body shrink below its text width, so long tasks wrap.
                .min_w_0()
                // Stretches the body to this width. In a block, the editor
                // (which takes 100%) got its unwrapped text's width instead,
                // so it drew one line and overflowed.
                .flex()
                .flex_col()
                .child(body),
        )
}

pub fn task_text(text: impl Into<SharedString>, done: bool) -> Div {
    div()
        .child(text.into())
        .when(done, |d| d.line_through().text_color(rgb(text::MUTED)))
}

/// The row of the task being added, shown where it will be inserted.
pub fn new_task_item(input: impl IntoElement, line_height: Pixels) -> Div {
    task_item(
        pending_checkbox(line_height),
        div()
            // Not a block, as the body it's in: the input wouldn't wrap.
            .flex()
            .flex_col()
            // 55% opacity.
            .text_color(rgba(text::PRIMARY << 8 | 0x8c))
            .child(input),
    )
    // Unseen, in the place of the menu's button in the other rows, so the
    // text wraps where it will once it's added.
    .child(
        div()
            .invisible()
            .flex_none()
            .h(line_height)
            .flex()
            .items_center()
            .child(IconButton::new("new-task-menu", ELLIPSIS_ICON).size(ButtonSize::Small)),
    )
    // Keep focus in the input when clicking elsewhere on the row.
    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// The copy of a dragged task's row that follows the pointer.
pub fn drag_preview(task: &Task, line_height: Pixels) -> Div {
    task_item(
        checkbox(task.is_done(), false, false, line_height),
        task_text(task.text.clone(), task.is_done()),
    )
    .border_color(rgb(ACCENT))
    .bg(rgb(surface::RAISED1))
    .shadow_lg()
}

/// The copy of a dragged selection: its rows as one block.
pub fn group_drag_preview<'a>(tasks: impl Iterator<Item = &'a Task>, line_height: Pixels) -> Div {
    div()
        .relative()
        .rounded_lg()
        .bg(rgb(surface::RAISED1))
        .shadow_lg()
        .children(tasks.map(|task| {
            task_item(
                checkbox(task.is_done(), false, false, line_height),
                task_text(task.text.clone(), task.is_done()),
            )
        }))
        // Over the rows' own (transparent) borders rather than around them,
        // so the block is as tall as the rows it stands for.
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right_0()
                .rounded_lg()
                .border(BORDER_WIDTH)
                .border_color(rgb(ACCENT)),
        )
}
