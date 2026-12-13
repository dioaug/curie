use gpui::{
    App, Div, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, SharedString,
    Styled, Window, WindowControlArea, div, px, rgb, rgba, svg,
};

use super::main_content::ROOT_PADDING;
use crate::assets::{
    WINDOW_CLOSE_ICON, WINDOW_MAXIMIZE_ICON, WINDOW_MINIMIZE_ICON, WINDOW_RESTORE_ICON,
};
use crate::theme::colors::{selection, surface, text};

/// Whether the app draws its own title bar in place of the system's. Only
/// on Windows: there the system keeps the window's border, shadow, resizing
/// and snapping, and takes the bar's drag area and buttons as its own.
pub const TITLE_BAR: bool = cfg!(target_os = "windows");

const HEIGHT: Pixels = px(32.);
/// The system's own caption buttons' size.
const BUTTON_WIDTH: Pixels = px(46.);
const ICON_SIZE: Pixels = px(10.);
/// The system's close button, hovered.
const CLOSE_HOVER: u32 = 0xc42b1c;
const CLOSE_GROUP: &str = "title-bar-close";

/// The window's title, a drag area and the minimize, maximize and close
/// buttons. The system handles their clicks, double-click to maximize, the
/// window menu and snap layouts.
#[derive(IntoElement)]
pub struct TitleBar {
    title: SharedString,
}

pub fn title_bar(title: impl Into<SharedString>) -> TitleBar {
    TitleBar {
        title: title.into(),
    }
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        // Dimmed while another window has the focus, as the system's is.
        let color = if window.is_window_active() {
            text::SECONDARY
        } else {
            text::MUTED
        };
        let maximize_icon = if window.is_maximized() {
            WINDOW_RESTORE_ICON
        } else {
            WINDOW_MAXIMIZE_ICON
        };
        div()
            .flex_none()
            .w_full()
            .h(HEIGHT)
            .flex()
            .items_center()
            .bg(rgb(surface::SIDEBAR))
            .text_xs()
            .text_color(rgb(color))
            .child(
                system_area(div(), WindowControlArea::Drag)
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(ROOT_PADDING)
                    .child(div().truncate().child(self.title)),
            )
            .child(
                caption_button(WINDOW_MINIMIZE_ICON, color, WindowControlArea::Min)
                    .hover(|style| style.bg(rgba(selection::MUTED))),
            )
            .child(
                caption_button(maximize_icon, color, WindowControlArea::Max)
                    .hover(|style| style.bg(rgba(selection::MUTED))),
            )
            .child(
                caption_button(WINDOW_CLOSE_ICON, color, WindowControlArea::Close)
                    .group(CLOSE_GROUP)
                    .hover(|style| style.bg(rgb(CLOSE_HOVER))),
            )
    }
}

/// Gives `area`'s presses to the system. They reach the app first, and the
/// system only gets those nothing in it took: the workspace takes the focus
/// on any press inside it, so the area hides what's behind it from the
/// pointer.
fn system_area(div: Div, area: WindowControlArea) -> Div {
    div.window_control_area(area).occlude()
}

fn caption_button(icon: &'static str, color: u32, area: WindowControlArea) -> Div {
    let icon = svg().path(icon).size(ICON_SIZE).text_color(rgb(color));
    // svgs don't inherit the text color, so the close glyph turns white with
    // its button's group.
    let icon = if matches!(area, WindowControlArea::Close) {
        icon.group_hover(CLOSE_GROUP, |style| style.text_color(rgb(text::STRONG)))
    } else {
        icon
    };
    system_area(div(), area)
        .flex_none()
        .w(BUTTON_WIDTH)
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icon)
}
