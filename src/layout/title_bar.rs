use gpui::{
    App, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point,
    RenderOnce, SharedString, Styled, TitlebarOptions, Window, WindowControlArea, div, point, px,
    rgb, rgba, svg,
};

use super::main_content::ROOT_PADDING;
use crate::assets::{
    WINDOW_CLOSE_ICON, WINDOW_MAXIMIZE_ICON, WINDOW_MINIMIZE_ICON, WINDOW_RESTORE_ICON,
};
use crate::theme::colors::{selection, surface, text};

/// How the app's own title bar looks and behaves, after the platform's.
#[derive(Clone, Copy)]
enum Style {
    /// The title at the left, and caption buttons the app draws at the right.
    Windows,
    /// The system's traffic lights at the left, and the title centered.
    Mac,
}

const STYLE: Option<Style> = if cfg!(target_os = "windows") {
    Some(Style::Windows)
} else if cfg!(target_os = "macos") {
    Some(Style::Mac)
} else {
    None
};

/// Whether the app draws its own title bar in place of the system's. The
/// system keeps the window's border, shadow, resizing and snapping, and
/// handles dragging the bar and its buttons.
pub const TITLE_BAR: bool = STYLE.is_some();

const HEIGHT: Pixels = px(32.);

/// The system's own caption buttons' size.
const BUTTON_WIDTH: Pixels = px(46.);
const ICON_SIZE: Pixels = px(10.);
/// The system's close button, hovered.
const CLOSE_HOVER: u32 = 0xc42b1c;
const CLOSE_GROUP: &str = "title-bar-close";

/// Centers the traffic lights in the bar.
const TRAFFIC_LIGHTS: Point<Pixels> = point(px(9.), px(8.));
/// The system's: each light's frame, and from one frame to the next.
const TRAFFIC_LIGHT_SIZE: Pixels = px(14.);
const TRAFFIC_LIGHT_SPACING: Pixels = px(20.);
/// Clears the traffic lights, at both sides so the title is centered.
const TRAFFIC_LIGHTS_INSET: Pixels = px(72.);

/// Where the system draws the middle traffic light's center, from the
/// window's left edge; `None` without them.
pub fn traffic_lights_center() -> Option<Pixels> {
    matches!(STYLE, Some(Style::Mac))
        .then(|| TRAFFIC_LIGHTS.x + TRAFFIC_LIGHT_SPACING + TRAFFIC_LIGHT_SIZE / 2.)
}

pub fn titlebar_options(title: SharedString) -> TitlebarOptions {
    TitlebarOptions {
        title: Some(title),
        appears_transparent: TITLE_BAR,
        traffic_light_position: matches!(STYLE, Some(Style::Mac)).then_some(TRAFFIC_LIGHTS),
    }
}

/// The window's title, and its buttons where the system doesn't draw them.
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
        let bar = div()
            .flex_none()
            .w_full()
            .h(HEIGHT)
            .flex()
            .items_center()
            .bg(rgb(surface::SIDEBAR))
            .text_xs()
            .text_color(rgb(color));
        match STYLE {
            Some(Style::Mac) => mac_bar(bar, self.title, window),
            _ => windows_bar(bar, self.title, color, window),
        }
    }
}

/// The system handles the caption buttons' clicks, double-click to
/// maximize, the window menu and snap layouts.
fn windows_bar(bar: Div, title: SharedString, color: u32, window: &Window) -> Div {
    let maximize_icon = if window.is_maximized() {
        WINDOW_RESTORE_ICON
    } else {
        WINDOW_MAXIMIZE_ICON
    };
    bar.child(
        system_area(div(), WindowControlArea::Drag)
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .pl(ROOT_PADDING)
            .child(div().truncate().child(title)),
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

/// The system draws the traffic lights and drags the window. A double-click
/// does what the user's settings say, zooming by default.
fn mac_bar(bar: Div, title: SharedString, window: &Window) -> Div {
    // Fullscreen hides the traffic lights.
    let inset = if window.is_fullscreen() {
        ROOT_PADDING
    } else {
        TRAFFIC_LIGHTS_INSET
    };
    bar.px(inset)
        .justify_center()
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 2 {
                window.titlebar_double_click();
            }
        })
        .child(div().min_w_0().truncate().child(title))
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
