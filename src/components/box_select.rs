//! What a view's selection box, drawn with the mouse, is made of: its
//! threshold, its look, and listeners that follow the pointer anywhere.

use std::rc::Rc;

use gpui::{
    App, BorderStyle, Bounds, ClickEvent, Context, DispatchPhase, Entity, MouseButton,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, canvas, deferred, point, prelude::*, px,
    quad, rgba,
};

use crate::theme::colors::selection;

/// How far the pointer has to move before a press becomes a selection box.
const THRESHOLD: f32 = 4.;

/// Whether the pointer has gone from `from` to `to` far enough to draw a box.
pub fn past_threshold(from: Point<Pixels>, to: Point<Pixels>) -> bool {
    let moved = to - from;
    f32::from(moved.x.abs()).max(f32::from(moved.y.abs())) >= THRESHOLD
}

/// A click pressed in one place and released in another: the end of a box
/// drawn over what was clicked, rather than a click on it.
pub fn is_box_drawn(event: &ClickEvent) -> bool {
    match event {
        ClickEvent::Mouse(click) => past_threshold(click.down.position, click.up.position),
        ClickEvent::Keyboard(_) => false,
    }
}

/// The box with corners `a` and `b`, whichever they are.
pub fn box_between(a: Point<Pixels>, b: Point<Pixels>) -> Bounds<Pixels> {
    let min = |a: Pixels, b: Pixels| if a < b { a } else { b };
    let max = |a: Pixels, b: Pixels| if a > b { a } else { b };
    Bounds::from_corners(
        Point::new(min(a.x, b.x), min(a.y, b.y)),
        Point::new(max(a.x, b.x), max(a.y, b.y)),
    )
}

/// Whether `a` and `b` overlap, touching included.
pub fn touch(a: &Bounds<Pixels>, b: &Bounds<Pixels>) -> bool {
    a.left() <= b.right() && a.right() >= b.left() && a.top() <= b.bottom() && a.bottom() >= b.top()
}

/// The selection box, on top, at exactly `bounds`. Not an element placed
/// there: its position and size would be rounded apart, so the corner it was
/// started from would shake as the pointer moves the other.
///
/// Drawn along a line, it's at least its two borders wide, so it still
/// shows: with no size, nothing would be painted, border and all.
pub fn selection_box(bounds: Bounds<Pixels>) -> impl IntoElement {
    let border = px(1.);
    let grow = |length: Pixels| (border * 2. - length).max(px(0.));
    let (wider, taller) = (grow(bounds.size.width), grow(bounds.size.height));
    let bounds = Bounds::from_corners(
        point(bounds.left() - wider / 2., bounds.top() - taller / 2.),
        point(bounds.right() + wider / 2., bounds.bottom() + taller / 2.),
    );
    let paint = move |_, _, window: &mut Window, _: &mut App| {
        window.paint_quad(quad(
            bounds,
            px(2.),
            rgba(selection::BOX),
            border,
            rgba(selection::BOX_BORDER),
            BorderStyle::Solid,
        ));
    };
    deferred(canvas(|_, _, _| (), paint).absolute().size_0())
}

/// Window-level listeners for a box being drawn in `view`: `on_move` as the
/// pointer moves, `on_release` as the button is let go. Unlike an element's
/// listeners, these keep hearing the pointer after it leaves the window:
/// while the button is held, the window still gets its moves and the
/// release.
pub fn box_select_listeners<V: 'static>(
    view: Entity<V>,
    on_move: impl Fn(&mut V, &MouseMoveEvent, &mut Window, &mut Context<V>) + 'static,
    on_release: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> impl IntoElement {
    let (on_move, on_release) = (Rc::new(on_move), Rc::new(on_release));
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let (moved, on_move) = (view.clone(), on_move.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    moved.update(cx, |this, cx| on_move(this, event, window, cx));
                }
            });
            let (released, on_release) = (view.clone(), on_release.clone());
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    released.update(cx, |this, cx| on_release(this, cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}
