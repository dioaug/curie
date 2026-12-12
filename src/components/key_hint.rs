use gpui::{FontWeight, IntoElement, ParentElement, Styled, div, px, rgb};

use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{surface, text};

pub fn key_hint(key: &'static str) -> impl IntoElement {
    div()
        .px(px(4.))
        .h(px(21.))
        .min_w(px(21.))
        .flex()
        .items_center()
        .justify_center()
        .pt(px(2.))
        .rounded_md()
        .border(BORDER_WIDTH)
        .font_weight(FontWeight::BOLD)
        .border_color(rgb(surface::BORDER))
        .bg(rgb(surface::RAISED1))
        .text_color(rgb(text::PRIMARY))
        .text_xs()
        .child(key)
}
