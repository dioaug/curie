use gpui::{Div, ParentElement, Pixels, Styled, div, prelude::FluentBuilder, rgb};

use super::checkbox::checkbox;
use crate::Task;
use crate::colors::{ACCENT, surface};

/// The copy of a dragged task's row that follows the pointer.
pub fn drag_preview(task: &Task, line_height: Pixels) -> Div {
    div()
        .flex()
        .items_start()
        .gap_3()
        .px_2()
        .py_1()
        .border_2()
        .border_color(rgb(ACCENT))
        .rounded_lg()
        .bg(rgb(surface::RAISED))
        .shadow_lg()
        .child(checkbox(task.done, line_height))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(task.done, |d| d.line_through().text_color(rgb(0x7a7a7a)))
                .child(task.text.clone()),
        )
}
