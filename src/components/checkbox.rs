use std::time::Duration;

use gpui::{
    Animation, AnimationExt, Div, IntoElement, ParentElement, Pixels, Styled, div,
    prelude::FluentBuilder, pulsating_between, rgb, rgba, svg,
};

use crate::CHECK_ICON;
use crate::colors::{self, ACCENT, surface};

pub fn checkbox(done: bool, line_height: Pixels) -> impl IntoElement {
    line_box(
        line_height,
        check_box().map(|d| {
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
        }),
    )
}

/// The new task's checkbox: faded, with a pulsing square inside.
pub fn pending_checkbox(line_height: Pixels) -> impl IntoElement {
    line_box(
        line_height,
        check_box()
            .border_2()
            .border_color(rgba(surface::BORDER_STRONG << 8 | 0x66))
            .child(
                div()
                    .size_2p5()
                    .rounded_xs()
                    .bg(rgb(colors::NEW_MODE))
                    .with_animation(
                        "adding-todo-pulse",
                        Animation::new(Duration::from_millis(1500))
                            .repeat()
                            .with_easing(pulsating_between(0.2, 1.0)),
                        |square, alpha| square.opacity(alpha),
                    ),
            ),
    )
}

fn check_box() -> Div {
    div()
        .size_5()
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
}

/// One text line tall, so the checkbox lines up with the first line of a task
/// that wraps.
fn line_box(line_height: Pixels, checkbox: impl IntoElement) -> Div {
    div()
        .flex_none()
        .h(line_height)
        .flex()
        .items_center()
        .child(checkbox)
}
