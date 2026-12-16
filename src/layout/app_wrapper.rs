use gpui::{Div, Styled, Window, div, prelude::FluentBuilder, rgb};

use super::window_frame::round_window_top;
use crate::theme::colors::{surface, text};

const FONT_FAMILY: &str = "Roboto";

/// The window's root: fills it, stacks the title bar over `app_body`, and
/// sets the base background, font and text color.
pub fn app_wrapper(window: &Window) -> Div {
    round_window_top(div(), window)
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(surface::BASE))
        .font_family(FONT_FAMILY)
        .text_color(rgb(text::PRIMARY))
}

/// Below the title bar: lays the sidebar and the bands out side by side, and
/// is what overlays (dialogs, notices) cover, so the title bar stays usable.
pub fn app_body(title_bar: bool) -> Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        // Shows at the view's rounded corner, joining the title bar to the
        // sidebar.
        .when(title_bar, |d| d.bg(rgb(surface::SIDEBAR)))
}

/// Holds the open view beside the sidebar, over its footer. Under the app's own title bar its
/// top-left corner is rounded, so the view sits inset in the frame the title
/// bar and the sidebar make.
pub fn view_area(title_bar: bool) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(rgb(surface::BASE))
        .when(title_bar, |d| d.rounded_tl_lg())
}
