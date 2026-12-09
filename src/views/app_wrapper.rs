use gpui::{Div, Styled, div, rgb};

use crate::theme::colors::{surface, text};

const FONT_FAMILY: &str = "Roboto";

/// The window's root: fills it, lays the sidebar and the bands out side by
/// side, and sets the base background, font and text color.
pub fn app_wrapper() -> Div {
    div()
        .relative()
        .size_full()
        .flex()
        .bg(rgb(surface::BASE))
        .font_family(FONT_FAMILY)
        .text_color(rgb(text::PRIMARY))
}
