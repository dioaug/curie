//! A box that scrolls vertically, with a thin scrollbar over its right edge.
//! When the scrollbar shows is set by `ScrollbarVisibility`; it fades out.
//!
//! Style it like the scrolling div it replaces. What places it in its parent
//! (size, margins, flex item, position) applies to an outer box that also
//! holds the scrollbar; the rest (padding, layout of the children, colors)
//! applies to the scrolling box, whose children are the scroll handle's items.

#![allow(dead_code, reason = "reusable component")]

use std::cell::Cell;
use std::mem;
use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, Axis, Bounds, Div, DragMoveEvent,
    ElementId, EmptyView, EntityId, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, RenderOnce, ScrollHandle, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, canvas, div, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder, px, rgba,
};

/// Fully shown, after scrolling, before it starts to fade.
const SHOW_DURATION: Duration = Duration::from_millis(500);
const FADE_DURATION: Duration = Duration::from_millis(300);

/// The strip along the right edge that takes presses and drags.
const TRACK_WIDTH: Pixels = px(12.);
const THUMB_WIDTH: Pixels = px(6.);
/// The thumb's gap from the box's edges.
const INSET: Pixels = px(3.);
const MIN_THUMB_HEIGHT: Pixels = px(24.);

// Translucent white, so the thumb shows the same over any background.
const THUMB: u32 = 0xffffff40;
const THUMB_ACTIVE: u32 = 0xffffff73;

/// How far a box's content can overflow it from layout's rounding alone:
/// taffy rounds each child's position and size on its own, so fractional
/// heights (text's line heights) can leave the last one a pixel past the end.
const ROUNDING_OVERFLOW: Pixels = px(1.);

/// How far the edges fade, unless said otherwise.
pub const EDGE_FADE: Pixels = px(120.);

/// The scrollbar shows while the pointer is anywhere over this group.
const GROUP: &str = "scroll-area";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ScrollbarVisibility {
    /// While the pointer is over the area, and for a moment after it scrolls
    /// or the mouse wheel is used.
    #[default]
    Hover,
    /// Only for a moment after the mouse wheel is used, even if the area is
    /// already at its end. The pointer over the area doesn't show it, but over
    /// the shown scrollbar keeps it shown.
    Scrolling,
    /// Never, e.g. where there's no room for it. It still scrolls.
    Hidden,
}

#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    handle: Option<ScrollHandle>,
    visibility: ScrollbarVisibility,
    revealed_at: Option<Instant>,
    /// The background, and how far it fades.
    fade: Option<(Hsla, Pixels)>,
    scrollbar_padding: Option<Pixels>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl ScrollArea {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            handle: None,
            visibility: ScrollbarVisibility::default(),
            revealed_at: None,
            fade: None,
            scrollbar_padding: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// To read or set the scroll position, or scroll to a child, from
    /// outside. Without one, the area keeps its own.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    pub fn scrollbar_visibility(mut self, visibility: ScrollbarVisibility) -> Self {
        self.visibility = visibility;
        self
    }

    /// Shows the scrollbar for a moment from `at`, e.g. the last time the
    /// keyboard moved through the list. Pass the same time on every render:
    /// only a new one shows it again.
    pub fn reveal_scrollbar(mut self, at: Option<Instant>) -> Self {
        self.revealed_at = at;
        self
    }

    /// Fades the content out at the top and bottom edges while there's more
    /// of it past them, into `background`: the color behind the area, over
    /// `length`. (gpui can't fade the content itself, so this paints over it.)
    pub fn fade_edges(mut self, background: impl Into<Hsla>, length: Pixels) -> Self {
        self.fade = Some((background.into(), length));
        self
    }

    /// The right padding while the content overflows, in place of the one
    /// styled: room for the scrollbar, only when there is one.
    pub fn scrollbar_padding(mut self, padding: Pixels) -> Self {
        self.scrollbar_padding = Some(padding);
        self
    }
}

impl Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// What the area remembers between frames.
struct State {
    /// Used when the caller doesn't pass a handle.
    handle: ScrollHandle,
    /// The scroll offset last rendered, to notice scrolling.
    offset: Point<Pixels>,
    /// Counts the times the scrollbar was shown; a new count restarts its
    /// show-then-fade animation.
    shows: usize,
    shown_at: Option<Instant>,
    /// The caller's last `reveal_scrollbar` time.
    revealed_at: Option<Instant>,
    dragging: bool,
    /// The pointer is over the scrollbar's track.
    track_hovered: bool,
}

impl State {
    fn show(&mut self) {
        self.shows += 1;
        self.shown_at = Some(Instant::now());
    }

    /// Still showing, or fading, since it was last shown.
    fn showing(&self) -> bool {
        self.shown_at
            .is_some_and(|at| at.elapsed() < SHOW_DURATION + FADE_DURATION)
    }
}

/// The value gpui carries while the thumb is dragged.
struct ThumbDrag {
    /// The `State` entity of the area being scrolled: every area's track hears
    /// every thumb drag.
    area: EntityId,
    /// How far below the thumb's top it was grabbed.
    grab: Cell<Pixels>,
}

#[derive(Clone, Copy, PartialEq)]
struct Thumb {
    /// From the top of the box.
    top: Pixels,
    height: Pixels,
}

impl Thumb {
    /// Where the thumb sits for the handle's last layout, or None if nothing
    /// overflows.
    fn new(handle: &ScrollHandle) -> Option<Self> {
        let (track, height, travel) = Self::lengths(handle)?;
        let max = handle.max_offset().height;
        let scrolled = (-handle.offset().y / max).clamp(0., 1.);
        debug_assert!(height <= track);
        Some(Self {
            top: INSET + travel * scrolled,
            height,
        })
    }

    /// The track's length, the thumb's height, and how far the thumb moves.
    fn lengths(handle: &ScrollHandle) -> Option<(Pixels, Pixels, Pixels)> {
        let viewport = handle.bounds().size.height;
        let max = handle.max_offset().height;
        if !overflows(handle) || viewport <= px(0.) {
            return None;
        }
        let track = viewport - INSET * 2.;
        let height = (track * (viewport / (viewport + max)))
            .max(MIN_THUMB_HEIGHT)
            .min(track);
        Some((track, height, track - height))
    }

    /// Scrolls so the thumb's top is at `top`, from the top of the box.
    fn scroll_to(handle: &ScrollHandle, top: Pixels) {
        let Some((_, _, travel)) = Self::lengths(handle) else {
            return;
        };
        let fraction = if travel > px(0.) {
            ((top - INSET) / travel).clamp(0., 1.)
        } else {
            0.
        };
        let y = handle.max_offset().height * -fraction;
        handle.set_offset(point(handle.offset().x, y));
    }

    fn contains(&self, y: Pixels) -> bool {
        y >= self.top && y < self.top + self.height
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            let handle = ScrollHandle::new();
            State {
                offset: handle.offset(),
                handle,
                shows: 0,
                shown_at: None,
                revealed_at: None,
                dragging: false,
                track_hovered: false,
            }
        });
        let handle = self.handle.unwrap_or_else(|| state.read(cx).handle.clone());
        // Nothing to scroll to: scrolled through the pixel of rounding, by
        // the wheel or to reveal a child, the content's edge would be cut.
        // But with a child added since that layout, there may be: it may
        // have been scrolled to.
        let same_children = handle.children_count() == self.children.len();
        if !overflows(&handle) && same_children && handle.offset().y != px(0.) {
            handle.set_offset(point(handle.offset().x, px(0.)));
        }

        let visibility = self.visibility;
        let hover = visibility == ScrollbarVisibility::Hover;
        let hidden = visibility == ScrollbarVisibility::Hidden;
        let drag_active = cx.has_active_drag();
        state.update(cx, |state, _| {
            // The drag has ended, wherever it was released.
            if state.dragging && !drag_active {
                state.dragging = false;
                // Fade out from here rather than vanish.
                state.show();
            }
            if handle.offset() != state.offset {
                state.offset = handle.offset();
                if hover {
                    state.show();
                }
            }
            // Without a track, nothing hears the pointer leave it.
            if hidden || Thumb::new(&handle).is_none() {
                state.track_hovered = false;
            }
            if self.revealed_at != state.revealed_at {
                state.revealed_at = self.revealed_at;
                // Not a time from before the area was last rendered.
                if self
                    .revealed_at
                    .is_some_and(|at| at.elapsed() < SHOW_DURATION)
                {
                    state.show();
                }
            }
        });
        let state_now = state.read(cx);
        let (shows, dragging) = (state_now.shows, state_now.dragging);
        let held = dragging || state_now.track_hovered;
        // Hidden, it takes no presses either; the pointer over the area
        // shows it in Hover mode, so there it's always there.
        let shown = !hidden && (hover || held || state_now.showing());
        // While it's fading, keep rendering, so it's gone (and takes no
        // presses) once it has faded.
        let fading = shown && !hover && !held;
        let area = state.entity_id();

        let fades = self
            .fade
            .map(|(color, length)| edge_fades(&handle, color, Axis::Vertical, length));
        let thumb = Thumb::new(&handle).filter(|_| shown);

        let (outer, inner) = split_style(self.style);
        let mut viewport = div();
        *viewport.style() = inner;
        let viewport = viewport
            .id("viewport")
            .track_scroll(&handle)
            .overflow_y_scroll()
            // Fills the outer box, which has the caller's size.
            .flex_1()
            .min_h(px(0.))
            .when_some(
                self.scrollbar_padding
                    .filter(|_| overflows(&handle)),
                |d, padding| d.pr(padding),
            )
            // Before gpui's own scrolling, so it hears attempts past either end.
            .on_scroll_wheel({
                let state = state.clone();
                move |_, _, cx| {
                    state.update(cx, |state, cx| {
                        state.show();
                        cx.notify();
                    })
                }
            })
            .children(self.children);

        let scrollbar = thumb.map(|thumb| {
            let thumb_element = div()
                .absolute()
                .top(thumb.top)
                .right(INSET)
                .w(THUMB_WIDTH)
                .h(thumb.height)
                .rounded_full()
                .bg(rgba(if dragging { THUMB_ACTIVE } else { THUMB }))
                .hover(|style| style.bg(rgba(THUMB_ACTIVE)))
                .when(hover, |d| d.group_hover(GROUP, |style| style.opacity(1.)));
            let thumb_element = if held {
                thumb_element.into_any_element()
            } else if shows == 0 {
                thumb_element.opacity(0.).into_any_element()
            } else {
                let total = SHOW_DURATION + FADE_DURATION;
                let shown = SHOW_DURATION.as_secs_f32() / total.as_secs_f32();
                thumb_element
                    .with_animation(
                        ("scrollbar-fade", shows),
                        Animation::new(total),
                        move |thumb, t| {
                            thumb.opacity(if t < shown {
                                1.
                            } else {
                                1. - (t - shown) / (1. - shown)
                            })
                        },
                    )
                    .into_any_element()
            };

            let hover_state = state.clone();
            let press_handle = handle.clone();
            let drag_handle = handle.clone();
            let move_handle = handle.clone();
            div()
                .id("scrollbar")
                .absolute()
                .top_0()
                .right_0()
                .h_full()
                .w(TRACK_WIDTH)
                .on_hover(move |hovered, _, cx| {
                    hover_state.update(cx, |state, cx| {
                        state.track_hovered = *hovered;
                        if !hovered {
                            // Fade out from here rather than vanish.
                            state.show();
                        }
                        cx.notify();
                    })
                })
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    // Not a press on whatever is under the track, and it
                    // doesn't move focus.
                    window.prevent_default();
                    cx.stop_propagation();
                    // Pressing the track off the thumb centers the thumb there.
                    let Some(thumb) = Thumb::new(&press_handle) else {
                        return;
                    };
                    let y = event.position.y - press_handle.bounds().top();
                    if !thumb.contains(y) {
                        Thumb::scroll_to(&press_handle, y - thumb.height / 2.);
                        window.refresh();
                    }
                })
                .on_drag(
                    ThumbDrag {
                        area,
                        grab: Cell::new(px(0.)),
                    },
                    move |drag, press, _, cx| {
                        if let Some(thumb) = Thumb::new(&drag_handle) {
                            drag.grab.set(press.y - thumb.top);
                        }
                        state.update(cx, |state, cx| {
                            state.dragging = true;
                            cx.notify();
                        });
                        cx.new(|_| EmptyView)
                    },
                )
                .on_drag_move(move |event: &DragMoveEvent<ThumbDrag>, window, cx| {
                    let drag = event.drag(cx);
                    if drag.area != area {
                        return;
                    }
                    let y = event.event.position.y - event.bounds.top();
                    Thumb::scroll_to(&move_handle, y - drag.grab.get());
                    window.refresh();
                })
                .child(thumb_element)
        });

        // Rendering uses the last frame's layout, so if this frame's differs
        // (the content changed size, or the box scrolled to a child after
        // rendering), render again. The scrollable height is checked too:
        // the fades follow it even while the scrollbar is hidden.
        let check_handle = handle.clone();
        let max_offset = handle.max_offset();
        let check = canvas(
            move |_, window, _| {
                let layout_changed = Thumb::new(&check_handle).filter(|_| shown) != thumb
                    || check_handle.offset() != handle.offset()
                    || check_handle.max_offset() != max_offset;
                if layout_changed || fading {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute();

        let mut area_element = div();
        *area_element.style() = outer;
        let positioned = area_element.style().position.is_some();
        area_element
            .id(self.id)
            .group(GROUP)
            .when(!positioned, |d| d.relative())
            .flex()
            .flex_col()
            .child(viewport)
            .children(fades.into_iter().flatten())
            .children(scrollbar)
            .child(check)
    }
}

/// Whether the content is longer than the box: not by just `ROUNDING_OVERFLOW`,
/// which would show a scrollbar, and its padding, for nothing to scroll to,
/// and let it scroll that pixel.
fn overflows(handle: &ScrollHandle) -> bool {
    handle.max_offset().height > ROUNDING_OVERFLOW
}

/// Over a scrolling box's two ends, gradients from transparent to `color`,
/// the box's background, so its content fades out there, `length` long.
/// Each strengthens over the first `length` scrolled away from its end, so it
/// doesn't pop in. Placed absolutely, over the box: their parent is the box's, relative,
/// and the same size.
pub fn edge_fades(handle: &ScrollHandle, color: Hsla, axis: Axis, length: Pixels) -> Vec<Div> {
    let (start_strength, end_strength) = fade_strengths(handle, axis, length);
    // Angles are clockwise from the top: each towards its edge.
    let (start_angle, end_angle) = match axis {
        Axis::Vertical => (0., 180.),
        Axis::Horizontal => (270., 90.),
    };
    let fade = move |angle: f32, strength: f32| {
        let fade = div().absolute().bg(linear_gradient(
            angle,
            linear_color_stop(color.opacity(0.), 0.),
            linear_color_stop(color.opacity(strength), 1.),
        ));
        match axis {
            Axis::Vertical => fade.left_0().right_0().h(length),
            Axis::Horizontal => fade.top_0().bottom_0().w(length),
        }
    };
    let start = (start_strength > 0.).then(|| {
        let fade = fade(start_angle, start_strength);
        match axis {
            Axis::Vertical => fade.top_0(),
            Axis::Horizontal => fade.left_0(),
        }
    });
    let end = (end_strength > 0.).then(|| {
        let fade = fade(end_angle, end_strength);
        match axis {
            Axis::Vertical => fade.bottom_0(),
            Axis::Horizontal => fade.right_0(),
        }
    });
    start.into_iter().chain(end).collect()
}

/// How strong `edge_fades` are at the box's very start and end, 0 to 1.
fn fade_strengths(handle: &ScrollHandle, axis: Axis, length: Pixels) -> (f32, f32) {
    let (offset, max) = match axis {
        Axis::Vertical => (handle.offset().y, handle.max_offset().height),
        Axis::Horizontal => (handle.offset().x, handle.max_offset().width),
    };
    // A wheel scroll moves the offset past the ends until the next layout
    // clamps it, so clamp here too: else a fade flashes for a frame, even in
    // a box that doesn't scroll.
    let scrolled = (-offset).clamp(px(0.), max);
    let strength = |distance: Pixels| (distance / length).clamp(0., 1.);
    (strength(scrolled), strength(max - scrolled))
}

/// How much of item `index`'s middle shows through the fades at the top and
/// bottom, `length` long, 0 to 1: the opacity for what goes with the item but
/// is drawn over the fades, as its tooltip is.
pub fn opacity_under_fades(handle: &ScrollHandle, index: usize, length: Pixels) -> f32 {
    let Some(item) = handle.bounds_for_item(index) else {
        return 1.;
    };
    let view = handle.bounds();
    let middle = item.center().y + scroll_y(handle);
    let (top, bottom) = fade_strengths(handle, Axis::Vertical, length);
    let shows = |strength: f32, distance: Pixels| {
        1. - strength * (1. - (distance / length).clamp(0., 1.))
    };
    shows(top, middle - view.top()) * shows(bottom, view.bottom() - middle)
}

/// Rendering uses the last frame's layout, so if a scrolling box's offset or
/// how far it scrolls differ in this frame's (it scrolled to a child after
/// rendering, or its content changed size), renders again: for what follows
/// them, as `edge_fades` do. Placed absolutely, anywhere in the box's view.
pub fn rerender_on_scroll_change(handle: &ScrollHandle) -> impl IntoElement {
    let (offset, max_offset) = (handle.offset(), handle.max_offset());
    let handle = handle.clone();
    canvas(
        move |_, window, _| {
            if handle.offset() != offset || handle.max_offset() != max_offset {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
}

/// Splits the caller's style: what places the area in its parent goes on the
/// outer box, the rest on the scrolling box.
fn split_style(mut style: StyleRefinement) -> (StyleRefinement, StyleRefinement) {
    let mut outer = StyleRefinement {
        position: style.position.take(),
        inset: mem::take(&mut style.inset),
        size: mem::take(&mut style.size),
        min_size: mem::take(&mut style.min_size),
        max_size: mem::take(&mut style.max_size),
        aspect_ratio: style.aspect_ratio.take(),
        margin: mem::take(&mut style.margin),
        align_self: style.align_self.take(),
        flex_basis: style.flex_basis.take(),
        flex_grow: style.flex_grow.take(),
        flex_shrink: style.flex_shrink.take(),
        ..Default::default()
    };
    // As a scroll container's are: otherwise, as a flex item, the outer box
    // would be at least as big as its content, so the content would never
    // scroll or wrap.
    outer.min_size.width.get_or_insert(px(0.).into());
    outer.min_size.height.get_or_insert(px(0.).into());
    (outer, style)
}

/// How close to the list's ends a dragged task or selection box starts
/// scrolling it.
const DRAG_SCROLL_EDGE: Pixels = px(40.);
/// The fastest the list scrolls for them, in pixels a second: reached
/// `DRAG_SCROLL_EDGE` past the list's edge.
const DRAG_SCROLL_SPEED: f32 = 1000.;

pub fn clamp_px(value: Pixels, low: Pixels, high: Pixels) -> Pixels {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// How far the list is scrolled, as the next layout will have it. A wheel
/// scroll moves the offset past the ends until layout clamps it: read raw,
/// anything placed by it (the selection box, rows' bounds) jumps for a frame.
pub fn scroll_y(list: &ScrollHandle) -> Pixels {
    clamp_px(list.offset().y, -list.max_offset().height, px(0.))
}

/// Scrolls the list the least it takes to keep `row` (in the list's
/// unscrolled layout) `margin` clear of its ends, as far as they fade, so
/// there's room to see what comes next. Rows near the ends stop where the
/// list stops scrolling.
pub fn reveal_row(list: &ScrollHandle, row: Bounds<Pixels>, margin: Pixels) {
    let view = list.bounds();
    // The top wins for a row too tall to clear both.
    let y = scroll_y(list)
        .min(view.bottom() - margin - row.bottom())
        .max(view.top() + margin - row.top());
    list.set_offset(point(
        list.offset().x,
        clamp_px(y, -list.max_offset().height, px(0.)),
    ));
}

/// As `reveal_row`, along either axis: keeps `item` `EDGE_FADE` clear of the
/// box's ends, faded or not, so there's room to see what comes next. It may
/// be one about to be added, past the end: the next layout stops it where
/// the box stops scrolling, then with room for it.
pub fn reveal_item(list: &ScrollHandle, item: Bounds<Pixels>, axis: Axis) {
    let view = list.bounds();
    let (offset, max) = (list.offset(), list.max_offset());
    let (offset_along, max_along) = match axis {
        Axis::Vertical => (offset.y, max.height),
        Axis::Horizontal => (offset.x, max.width),
    };
    let ((view_start, view_end), (start, end)) = match axis {
        Axis::Vertical => ((view.top(), view.bottom()), (item.top(), item.bottom())),
        Axis::Horizontal => ((view.left(), view.right()), (item.left(), item.right())),
    };
    // The start wins for an item too big to clear both.
    let along = clamp_px(offset_along, -max_along, px(0.))
        .min(view_end - EDGE_FADE - end)
        .max(view_start + EDGE_FADE - start)
        .min(px(0.));
    list.set_offset(match axis {
        Axis::Vertical => point(offset.x, along),
        Axis::Horizontal => point(along, offset.y),
    });
}

/// Scrolls item `index` clear of `scroll`'s ends: see `reveal_item`. Without
/// its `bounds`, which it has once laid out, just into view.
pub fn reveal(scroll: &ScrollHandle, index: usize, bounds: Option<Bounds<Pixels>>, axis: Axis) {
    match bounds {
        Some(bounds) => reveal_item(scroll, bounds, axis),
        None => scroll.scroll_to_item(index),
    }
}

/// Where an item about to be added at `at` will be: where the one at `at`
/// is, or `gap` past the last, the size of either.
pub fn new_item_bounds(
    scroll: &ScrollHandle,
    at: usize,
    gap: Pixels,
    axis: Axis,
) -> Option<Bounds<Pixels>> {
    scroll.bounds_for_item(at).or_else(|| {
        let last = scroll.bounds_for_item(at.checked_sub(1)?)?;
        let origin = match axis {
            Axis::Vertical => point(last.left(), last.bottom() + gap),
            Axis::Horizontal => point(last.right() + gap, last.top()),
        };
        Some(Bounds::new(origin, last.size))
    })
}

/// Where the list's row `from` lands once swapped with its neighbour `to`,
/// from their last layout: together they still span the same space.
pub fn swapped_row(list: &ScrollHandle, from: usize, to: usize) -> Option<Bounds<Pixels>> {
    let (row, other) = (list.bounds_for_item(from)?, list.bounds_for_item(to)?);
    let top = if to > from {
        other.bottom() - row.size.height
    } else {
        other.top()
    };
    Some(Bounds::new(point(row.origin.x, top), row.size))
}

/// For a drag held at `at` along `axis`: if it's near or past the list's
/// start or end (its top or bottom, or its left or right), scrolls the list
/// that way, faster the further out it is. Called every frame; `scrolled_at`
/// keeps the time between calls. Returns whether it scrolled (or just
/// started), so whether to call again next frame.
pub fn scroll_at_edge(
    list: &ScrollHandle,
    at: Pixels,
    axis: Axis,
    scrolled_at: &mut Option<Instant>,
) -> bool {
    let bounds = list.bounds();
    let (offset, max, start, end) = match axis {
        Axis::Vertical => (
            list.offset().y,
            list.max_offset().height,
            bounds.top(),
            bounds.bottom(),
        ),
        Axis::Horizontal => (
            list.offset().x,
            list.max_offset().width,
            bounds.left(),
            bounds.right(),
        ),
    };
    let (direction, depth) = if at < start + DRAG_SCROLL_EDGE {
        (1., start + DRAG_SCROLL_EDGE - at)
    } else if at > end - DRAG_SCROLL_EDGE {
        (-1., at - (end - DRAG_SCROLL_EDGE))
    } else {
        *scrolled_at = None;
        return false;
    };
    let at_end = if direction > 0. {
        offset >= px(0.)
    } else {
        offset <= -max
    };
    if at_end {
        *scrolled_at = None;
        return false;
    }

    let now = Instant::now();
    // Capped, so a long gap between frames doesn't jump. The first frame only
    // starts the clock.
    let elapsed = scrolled_at.map_or(0., |at| (now - at).as_secs_f32().min(0.05));
    let speed = DRAG_SCROLL_SPEED * (depth / (DRAG_SCROLL_EDGE * 2.)).min(1.);
    let target = clamp_px(offset + px(direction * speed * elapsed), -max, px(0.));
    *scrolled_at = Some(now);
    let offset = list.offset();
    list.set_offset(match axis {
        Axis::Vertical => point(offset.x, target),
        Axis::Horizontal => point(target, offset.y),
    });
    true
}
