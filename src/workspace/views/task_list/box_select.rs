use std::time::Instant;

use gpui::{
    App, BorderStyle, Bounds, Context, DispatchPhase, Entity, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Window, canvas, deferred, point, prelude::*, px, quad, rgba,
};

use super::TaskListView;
use crate::components::scroll_area::{clamp_px, scroll_list_at_edge, scroll_y};
use crate::mode::Mode;
use crate::theme::colors::selection;

/// A selection box being drawn with the mouse.
pub(super) struct BoxSelect {
    /// Where it was pressed, on screen at the time: see `start`.
    start: Point<Pixels>,
    /// The list's scroll offset when it was pressed.
    start_scroll: Pixels,
    current: Point<Pixels>,
    /// Set once the pointer has moved far enough, so a plain click on empty
    /// space doesn't select anything.
    pub(super) active: bool,
    /// When the list last scrolled for the box, to scroll by the time since.
    scrolled_at: Option<Instant>,
}

impl BoxSelect {
    /// Where it was pressed, on screen now: it moves with the list as the list
    /// scrolls, so it can be off-screen.
    fn start(&self, scroll: Pixels) -> Point<Pixels> {
        point(self.start.x, self.start.y + scroll - self.start_scroll)
    }
}

/// How far the pointer has to move before a press becomes a selection box.
pub(super) const BOX_SELECT_THRESHOLD: f32 = 4.;

/// Window-level listeners for a selection box drag. Unlike an element's
/// listeners, these keep hearing the pointer after it leaves the window: while
/// the button is held, the window still gets its moves and the release.
pub(super) fn box_select_listeners(app: Entity<TaskListView>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let on_move = app.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    on_move.update(cx, |this, cx| this.box_select_moved(event, window, cx));
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    app.update(cx, |this, cx| {
                        if this.box_select.take().is_some() {
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// The selection box, on top, at exactly `bounds`. Not an element placed
/// there: its position and size would be rounded apart, so the corner it was
/// started from would shake as the pointer moves the other.
pub(super) fn selection_box(bounds: Bounds<Pixels>) -> impl IntoElement {
    let paint = move |_, _, window: &mut Window, _: &mut App| {
        window.paint_quad(quad(
            bounds,
            px(2.),
            rgba(selection::BOX),
            px(1.),
            rgba(selection::BOX_BORDER),
            BorderStyle::Solid,
        ));
    };
    deferred(canvas(|_, _, _| (), paint).absolute().size_0())
}

impl TaskListView {
    /// The selection box, kept inside the main band: the full-width band
    /// around the list. The list fills the band's height. Its start moves with
    /// the list as it scrolls, so with `visible_only` false it can reach past
    /// the band's top or bottom, to rows scrolled out of view.
    pub(super) fn box_select_bounds(
        &self,
        select: &BoxSelect,
        visible_only: bool,
    ) -> Bounds<Pixels> {
        // The list spans the band.
        let list = self.list_scroll.bounds();
        let (left, right) = (list.left(), list.right());
        let (top, bottom) = (list.top(), list.bottom());
        let clamp = |point: Point<Pixels>, clamp_y: bool| {
            Point::new(
                clamp_px(point.x, left, right),
                if clamp_y {
                    clamp_px(point.y, top, bottom)
                } else {
                    point.y
                },
            )
        };
        let start = select.start(scroll_y(&self.list_scroll));
        let (a, b) = (clamp(start, visible_only), clamp(select.current, true));
        Bounds::from_corners(
            Point::new(
                if a.x < b.x { a.x } else { b.x },
                if a.y < b.y { a.y } else { b.y },
            ),
            Point::new(
                if a.x > b.x { a.x } else { b.x },
                if a.y > b.y { a.y } else { b.y },
            ),
        )
    }

    pub(super) fn start_box_select(&mut self, position: Point<Pixels>) {
        // Only from empty space next to or below the tasks: pressing on a
        // task toggles or drags it.
        let list = self.list_scroll.bounds();
        let in_list_band = list.contains(&position);
        let on_row = self.row_bounds().iter().any(|row| row.contains(&position));
        if self.mode == Mode::Normal && self.drag.is_none() && in_list_band && !on_row {
            self.box_select = Some(BoxSelect {
                start: position,
                start_scroll: scroll_y(&self.list_scroll),
                current: position,
                active: false,
                scrolled_at: None,
            });
        }
    }

    /// Selects (in Visual mode) the rows the box overlaps, anchored at the
    /// side the box started from.
    fn update_box_select(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(select) = self.box_select.as_mut() else {
            return;
        };
        select.current = position;
        if !select.active {
            let moved = select.current - select.start;
            if f32::from(moved.x.abs()).max(f32::from(moved.y.abs())) < BOX_SELECT_THRESHOLD {
                return;
            }
            select.active = true;
        }
        let downward = select.current.y >= select.start(scroll_y(&self.list_scroll)).y;
        let bounds = self.box_select_bounds(self.box_select.as_ref().unwrap(), false);
        let touched: Vec<usize> = self
            .row_bounds()
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                row.left() <= bounds.right()
                    && row.right() >= bounds.left()
                    && row.top() <= bounds.bottom()
                    && row.bottom() >= bounds.top()
            })
            .map(|(position, _)| position)
            .collect();
        match (touched.first(), touched.last()) {
            (Some(&first), Some(&last)) => {
                if self.mode != Mode::Visual {
                    self.enter_mode(Mode::Visual, window, cx);
                }
                (self.visual_anchor, self.cursor) = if downward {
                    (first, last)
                } else {
                    (last, first)
                };
            }
            _ => {
                if self.mode == Mode::Visual {
                    self.enter_mode(Mode::Normal, window, cx);
                }
            }
        }
        self.show_cursor = false;
        cx.notify();
    }

    fn box_select_moved(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.box_select.is_none() {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            // Released somewhere we didn't hear about.
            self.box_select = None;
            cx.notify();
            return;
        }
        self.update_box_select(event.position, window, cx);
    }

    /// Scrolls the list while a selection box is held at its top or bottom,
    /// growing the selection as rows scroll in.
    pub(super) fn scroll_for_box_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(select) = self.box_select.as_mut().filter(|select| select.active) else {
            return;
        };
        if scroll_list_at_edge(&self.list_scroll, select.current.y, &mut select.scrolled_at) {
            // Not while rendering: it can change the mode. With the pointer
            // as it is then: mouse moves may have come in since.
            cx.on_next_frame(window, |this, window, cx| {
                if let Some(pointer) = this.box_select.as_ref().map(|select| select.current) {
                    this.update_box_select(pointer, window, cx)
                }
            });
            window.request_animation_frame();
        }
    }
}
