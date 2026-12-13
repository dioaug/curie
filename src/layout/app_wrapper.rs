use gpui::{Div, Styled, div, prelude::FluentBuilder, rgb};

use super::title_bar::TITLE_BAR;
use crate::theme::colors::{surface, text};

const FONT_FAMILY: &str = "Roboto";

/// The window's root: fills it, stacks the title bar over `app_body`, and
/// sets the base background, font and text color.
pub fn app_wrapper() -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(surface::BASE))
        .font_family(FONT_FAMILY)
        .text_color(rgb(text::PRIMARY))
}

/// Below the title bar: lays the sidebar and the bands out side by side, and
/// is what overlays (dialogs, notices) cover, so the title bar stays usable.
pub fn app_body() -> Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        // Shows at the view's rounded corner, joining the title bar to the
        // sidebar.
        .when(TITLE_BAR, |d| d.bg(rgb(surface::SIDEBAR)))
}

/// Holds the open view beside the sidebar. Under the app's own title bar its
/// top-left corner is rounded, so the view sits inset in the frame the title
/// bar and the sidebar make.
pub fn view_area() -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .bg(rgb(surface::BASE))
        .when(TITLE_BAR, |d| d.rounded_tl_lg())
}
