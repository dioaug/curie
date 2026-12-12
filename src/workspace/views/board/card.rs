use gpui::{
    Div, FontWeight, ParentElement, Styled, div, prelude::FluentBuilder, relative, rgb, rgba,
    transparent_black,
};

use crate::model::board::{Card, Priority};
use crate::theme::colors::{ACCENT, priority, text};

/// A card on the board: its priority, title, description and progress. The
/// caller sets its border's color, for the cursor.
pub fn card(card: &Card) -> Div {
    div()
        .p_5()
        .rounded_lg()
        // Always there, so the cursor's doesn't shift the layout.
        .border_2()
        .border_color(transparent_black())
        // Translucent white, as a ghost button's: it lightens its column,
        // whatever its color, by the same amount. 6%, as one pressed.
        .bg(rgba(0xffffff0f))
        .flex()
        .flex_col()
        .gap_3()
        .when_some(card.priority, |d, level| {
            d.child(div().flex().child(priority_badge(level)))
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(text::STRONG))
                        .child(card.title.clone()),
                )
                .children(card.description.clone().map(description)),
        )
        .child(progress(card.progress()))
}

pub fn description(content: String) -> Div {
    div()
        .text_sm()
        .text_color(rgb(text::SECONDARY))
        .child(content)
}

pub fn priority_badge(level: Priority) -> Div {
    let (label, color) = match level {
        Priority::Low => ("Low", priority::LOW),
        Priority::Medium => ("Medium", priority::MEDIUM),
        Priority::High => ("High", priority::HIGH),
    };
    div()
        .px_1p5()
        .rounded_md()
        // Its color at 15%.
        .bg(rgba(color << 8 | 0x26))
        .text_color(rgb(color))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

/// `done`, 0 to 1, as a bar and a percentage.
fn progress(done: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .text_xs()
        .text_color(rgb(text::SECONDARY))
        .child(
            div()
                .flex()
                .justify_between()
                .child("Progress")
                .child(format!("{}%", (done * 100.).round())),
        )
        .child(
            div()
                .h_1p5()
                .rounded_full()
                // White at 8%.
                .bg(rgba(0xffffff14))
                .child(
                    div()
                        .h_full()
                        .w(relative(done))
                        .rounded_full()
                        .bg(rgb(ACCENT)),
                ),
        )
}
