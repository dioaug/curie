use gpui::{
    App, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point,
    SharedString, StatefulInteractiveElement, Styled, Window, WindowControls, div,
    prelude::FluentBuilder, px, rgb, rgba, svg,
};

use super::ICON_SIZE;
use super::linux_desktop::{Action, Button, settings};
use crate::assets::{
    WINDOW_CLOSE_ICON, WINDOW_MAXIMIZE_ICON, WINDOW_MINIMIZE_ICON, WINDOW_RESTORE_ICON,
};
use crate::layout::main_content::ROOT_PADDING;
use crate::layout::window_frame::round_window_top;
use crate::theme::colors::{selection, surface};
use crate::workspace::close_window;

const BUTTON_SIZE: Pixels = px(24.);
const BUTTON_GAP: Pixels = px(8.);

/// The title, between the buttons at the sides the desktop's settings put
/// them. A press only starts dragging the window once the pointer moves, so
/// a double-click can still do what the settings say. A right-click opens the
/// window menu.
pub fn linux_bar(
    bar: Div,
    title: SharedString,
    color: u32,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let settings = settings();
    let dragging = window.use_keyed_state("title-bar-drag", cx, |_, _| false);
    let controls = window.window_controls();
    let maximized = window.is_maximized();
    let buttons = |side: &[Button]| {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(BUTTON_GAP)
            .children(
                side.iter()
                    .filter(|&&button| supported(button, controls))
                    .map(|&button| title_button(button, maximized, color)),
            )
    };
    round_window_top(bar, window)
        .map(|d| {
            if settings.left.is_empty() {
                d.pl(ROOT_PADDING)
            } else {
                d.pl(BUTTON_GAP)
            }
        })
        .map(|d| {
            if settings.right.is_empty() {
                d.pr(ROOT_PADDING)
            } else {
                d.pr(BUTTON_GAP)
            }
        })
        .gap(BUTTON_GAP)
        .on_mouse_down(MouseButton::Left, {
            let dragging = dragging.clone();
            move |event, window, cx| {
                if event.click_count == 2 {
                    run(settings.double_click, event.position, controls, window, cx);
                } else {
                    dragging.update(cx, |d, _| *d = true);
                }
            }
        })
        .on_mouse_up(MouseButton::Left, {
            let dragging = dragging.clone();
            move |_, _, cx| dragging.update(cx, |d, _| *d = false)
        })
        .on_mouse_down_out({
            let dragging = dragging.clone();
            move |_, _, cx| dragging.update(cx, |d, _| *d = false)
        })
        .on_mouse_move(move |_, window, cx| {
            if *dragging.read(cx) {
                dragging.update(cx, |d, _| *d = false);
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            run(Action::Menu, event.position, controls, window, cx)
        })
        .when(!settings.left.is_empty(), |d| {
            d.child(buttons(&settings.left))
        })
        .child(div().flex_1().min_w_0().truncate().child(title))
        .when(!settings.right.is_empty(), |d| {
            d.child(buttons(&settings.right))
        })
}

fn supported(button: Button, controls: WindowControls) -> bool {
    match button {
        Button::Minimize => controls.minimize,
        Button::Maximize => controls.maximize,
        Button::Close => true,
    }
}

fn run(
    action: Action,
    position: Point<Pixels>,
    controls: WindowControls,
    window: &mut Window,
    cx: &mut App,
) {
    match action {
        Action::Maximize if controls.maximize => window.zoom_window(),
        Action::Minimize if controls.minimize => window.minimize_window(),
        Action::Menu if controls.window_menu => window.show_window_menu(position),
        Action::Close => close_window(window, cx),
        _ => {}
    }
}

/// Occludes the bar under it, so its presses don't drag the window.
fn title_button(button: Button, maximized: bool, color: u32) -> impl IntoElement {
    let (id, icon) = match button {
        Button::Minimize => ("minimize", WINDOW_MINIMIZE_ICON),
        Button::Maximize if maximized => ("maximize", WINDOW_RESTORE_ICON),
        Button::Maximize => ("maximize", WINDOW_MAXIMIZE_ICON),
        Button::Close => ("close", WINDOW_CLOSE_ICON),
    };
    div()
        .id(id)
        .occlude()
        .size(BUTTON_SIZE)
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgba(selection::MUTED))
        .hover(|style| style.bg(rgba(surface::RAISED1_OVERLAY)))
        .on_click(move |_, window, cx| match button {
            Button::Minimize => window.minimize_window(),
            Button::Maximize => window.zoom_window(),
            Button::Close => close_window(window, cx),
        })
        .child(svg().path(icon).size(ICON_SIZE).text_color(rgb(color)))
}
