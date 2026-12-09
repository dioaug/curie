use gpui::{Div, InteractiveElement, ParentElement, Pixels, Styled, div, px, rgb};

use super::main_content::ROOT_PADDING;
use crate::theme::colors::{surface, text};

pub const SIDEBAR_WIDTH: Pixels = px(280.);

pub fn sidebar() -> Div {
    div()
        .flex_none()
        .w(SIDEBAR_WIDTH)
        .h_full()
        .p(ROOT_PADDING)
        .flex()
        .flex_col()
        .gap_1()
        .bg(rgb(surface::SIDEBAR))
        .text_sm()
        .text_color(rgb(text::SECONDARY))
        .children(["Item1", "Item2", "Item3", "Item4"].map(|label| {
            div()
                .id(label)
                .px_3()
                .py_2()
                .rounded_md()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(surface::RAISED1)))
                .child(label)
        }))
}
