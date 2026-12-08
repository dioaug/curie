use gpui::{IntoElement, ParentElement, Pixels, Styled, div, prelude::FluentBuilder, rgb, svg};

use crate::CHECK_ICON;
use crate::colors::{ACCENT, surface};

pub fn checkbox(done: bool, line_height: Pixels) -> impl IntoElement {
    let checkbox = div()
        .size_5()
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .map(|d| {
            if done {
                d.bg(rgb(ACCENT)).child(
                    svg()
                        .path(CHECK_ICON)
                        .size_4()
                        .text_color(rgb(surface::BASE)),
                )
            } else {
                d.border_2().border_color(rgb(surface::BORDER_STRONG))
            }
        });
    // One text line tall, so the checkbox lines up with the first line of a
    // task that wraps.
    div()
        .flex_none()
        .h(line_height)
        .flex()
        .items_center()
        .child(checkbox)
}
