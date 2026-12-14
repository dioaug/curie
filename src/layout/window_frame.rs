use gpui::{
    Bounds, BoxShadow, CursorStyle, Decorations, Div, HitboxBehavior, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Point, ResizeEdge, Size, Styled, Tiling,
    Window, canvas, div, hsla, point, prelude::FluentBuilder, px, rgb,
};

use super::title_bar;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::surface;

/// Around the window, at its sides that aren't against the screen's edges.
/// The window is resized from it.
const SHADOW: Pixels = px(10.);
const RADIUS: Pixels = px(10.);

/// Draws the window's decorations where the app has to, on Linux: its
/// shadow, border and rounded top corners around `content`, and resizing
/// from its edges. Elsewhere, and where the compositor draws them, holds
/// `content` as it is.
pub fn window_frame(window: &mut Window, content: impl IntoElement) -> Div {
    let Some(tiling) = client_tiling(window) else {
        return div().size_full().child(content);
    };
    window.set_client_inset(SHADOW);
    div()
        .size_full()
        .when(!tiling.top, |d| d.pt(SHADOW))
        .when(!tiling.bottom, |d| d.pb(SHADOW))
        .when(!tiling.left, |d| d.pl(SHADOW))
        .when(!tiling.right, |d| d.pr(SHADOW))
        .child(resize_cursor(tiling))
        // To update the cursor over the shadow.
        .on_mouse_move(|_, window, _| window.refresh())
        .on_mouse_down(MouseButton::Left, move |event, window, _| {
            let size = window.window_bounds().get_bounds().size;
            if let Some(edge) = resize_edge(event.position, size, tiling) {
                window.start_window_resize(edge);
            }
        })
        .child(
            round_top(div(), tiling, RADIUS)
                .size_full()
                .cursor(CursorStyle::Arrow)
                .on_mouse_move(|_, _, cx| cx.stop_propagation())
                .border_color(rgb(surface::BORDER_MUTED))
                .when(!tiling.top, |d| d.border_t(BORDER_WIDTH))
                .when(!tiling.bottom, |d| d.border_b(BORDER_WIDTH))
                .when(!tiling.left, |d| d.border_l(BORDER_WIDTH))
                .when(!tiling.right, |d| d.border_r(BORDER_WIDTH))
                .when(!tiling.is_tiled(), |d| {
                    d.shadow(vec![BoxShadow {
                        color: hsla(0., 0., 0., 0.4),
                        offset: point(px(0.), px(0.)),
                        blur_radius: SHADOW / 2.,
                        spread_radius: px(0.),
                    }])
                })
                .child(content),
        )
}

/// Rounds `div`'s top corners as the frame's, inside its border: what paints
/// a background there, as the frame only clips its content to a rectangle.
pub fn round_window_top(div: Div, window: &Window) -> Div {
    match client_tiling(window) {
        Some(tiling) => round_top(div, tiling, RADIUS - BORDER_WIDTH),
        None => div,
    }
}

/// Which sides are against the screen's edges, where the app draws the
/// window's decorations.
fn client_tiling(window: &Window) -> Option<Tiling> {
    match window.window_decorations() {
        Decorations::Client { tiling } if title_bar::shown(window) => Some(tiling),
        _ => None,
    }
}

/// A corner against the screen's edges stays square.
fn round_top(div: Div, tiling: Tiling, radius: Pixels) -> Div {
    div.when(!(tiling.top || tiling.left), |d| d.rounded_tl(radius))
        .when(!(tiling.top || tiling.right), |d| d.rounded_tr(radius))
}

/// Shows the resize cursor over the shadow.
fn resize_cursor(tiling: Tiling) -> impl IntoElement {
    canvas(
        |_, window, _| {
            let size = window.window_bounds().get_bounds().size;
            window.insert_hitbox(Bounds::new(Point::default(), size), HitboxBehavior::Normal)
        },
        move |_, hitbox, window, _| {
            let size = window.window_bounds().get_bounds().size;
            let Some(edge) = resize_edge(window.mouse_position(), size, tiling) else {
                return;
            };
            let style = match edge {
                ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
                ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
                ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
                ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
            };
            window.set_cursor_style(style, &hitbox);
        },
    )
    .size_full()
    .absolute()
}

/// The edge or corner of the window at `position`, in the shadow; none at a
/// side against the screen's edge.
fn resize_edge(position: Point<Pixels>, size: Size<Pixels>, tiling: Tiling) -> Option<ResizeEdge> {
    // Corners reach further along the edges, to be easier to grab.
    let corner = SHADOW + RADIUS;
    let top = !tiling.top && position.y < SHADOW;
    let bottom = !tiling.bottom && position.y > size.height - SHADOW;
    let left = !tiling.left && position.x < SHADOW;
    let right = !tiling.right && position.x > size.width - SHADOW;
    let near_top = !tiling.top && position.y < corner;
    let near_bottom = !tiling.bottom && position.y > size.height - corner;
    let near_left = !tiling.left && position.x < corner;
    let near_right = !tiling.right && position.x > size.width - corner;
    let edge = if (top && near_left) || (left && near_top) {
        ResizeEdge::TopLeft
    } else if (top && near_right) || (right && near_top) {
        ResizeEdge::TopRight
    } else if (bottom && near_left) || (left && near_bottom) {
        ResizeEdge::BottomLeft
    } else if (bottom && near_right) || (right && near_bottom) {
        ResizeEdge::BottomRight
    } else if top {
        ResizeEdge::Top
    } else if bottom {
        ResizeEdge::Bottom
    } else if left {
        ResizeEdge::Left
    } else if right {
        ResizeEdge::Right
    } else {
        return None;
    };
    Some(edge)
}
