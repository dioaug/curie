#![allow(dead_code, reason = "reusable component")]

use std::cell::Cell;
use std::panic::Location;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, ParentElement, PathBuilder, Pixels, Point,
    RenderOnce, StatefulInteractiveElement, Styled, Window, canvas, deferred, div, point,
    prelude::FluentBuilder, px, relative, rgb,
};

use crate::theme::BORDER_WIDTH;
use crate::theme::colors::text;

const BACKGROUND: u32 = 0x202020;
const BORDER_COLOR: u32 = 0x4d4d4d;
/// How much of a theme color is mixed into the background, and the border.
const TINT_BACKGROUND: f32 = 0.15;
const TINT_BORDER: f32 = 0.45;

const GAP_TO_ARROW_TIP: f32 = 4.;
const GAP_WITHOUT_ARROW: f32 = 6.;
const MAX_WIDTH: Pixels = px(240.);
const CORNER_RADIUS: Pixels = px(6.);
/// The least room it keeps from the edges it stays inside.
const EDGE_MARGIN: Pixels = px(8.);
const ARROW_DEPTH: f32 = 6.;
/// Twice the depth, so the sides are at 45°, which `paint_arrow` relies on.
const ARROW_BASE: f32 = ARROW_DEPTH * 2.;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum TooltipDirection {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

/// The tooltip's colors, as RGB.
#[derive(Clone, Copy)]
struct Theme {
    background: u32,
    border: u32,
    text: u32,
}

impl Theme {
    const DEFAULT: Theme = Theme {
        background: BACKGROUND,
        border: BORDER_COLOR,
        text: text::PRIMARY,
    };

    /// Opaque, mixed into the default background: the arrow is drawn over the
    /// bubble's border, which would show through a translucent one.
    fn from_color(color: u32) -> Theme {
        Theme {
            background: mix(BACKGROUND, color, TINT_BACKGROUND),
            border: mix(BACKGROUND, color, TINT_BORDER),
            text: text::PRIMARY,
        }
    }
}

/// `a` with `t` (0 to 1) of `b` mixed in, per RGB channel.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |mixed, shift| {
        let (a, b) = ((a >> shift & 0xff) as f32, (b >> shift & 0xff) as f32);
        mixed | ((a + (b - a) * t).round() as u32) << shift
    })
}

/// An element's bounds, for tooltips to stay inside: add `track()` as a
/// child of the element, and pass this to `Tooltip::container`.
#[derive(Clone, Default)]
pub struct TooltipContainer(Rc<Cell<Option<Bounds<Pixels>>>>);

impl TooltipContainer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fills its parent, and records the parent's bounds each frame.
    pub fn track(&self) -> impl IntoElement {
        let bounds = self.0.clone();
        canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }
}

#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    content: AnyElement,
    direction: TooltipDirection,
    open: bool,
    show_arrow: bool,
    opacity: f32,
    theme: Theme,
    container: Option<TooltipContainer>,
    /// The trigger: hovering these shows the tooltip.
    children: Vec<AnyElement>,
}

impl Tooltip {
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            direction: TooltipDirection::default(),
            open: false,
            show_arrow: true,
            opacity: 1.,
            theme: Theme::DEFAULT,
            container: None,
            children: Vec::new(),
        }
    }

    pub fn direction(mut self, direction: TooltipDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Shown whether or not the trigger is hovered.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn arrow(mut self, show: bool) -> Self {
        self.show_arrow = show;
        self
    }

    /// Of the tooltip, not its trigger: e.g. to fade it with a trigger at the
    /// end of a list.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Themes it with `color` (RGB): a background and border tinted with it.
    pub fn color(mut self, color: u32) -> Self {
        self.theme = Theme::from_color(color);
        self
    }
}

impl Tooltip {
    /// Keeps it inside `container` as well as the window, as far as its
    /// arrow can still point at the trigger.
    pub fn container(mut self, container: &TooltipContainer) -> Self {
        self.container = Some(container.clone());
        self
    }
}

impl ParentElement for Tooltip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        let shown = self.open || *hovered.read(cx);
        let trigger_in_view = Rc::new(Cell::new(true));

        div()
            .id(self.id)
            // The tooltip is positioned against the trigger.
            .relative()
            .on_hover(move |is_hovered, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = *is_hovered;
                    cx.notify();
                });
            })
            .children(self.children)
            .when(shown, |d| {
                d.child(track_in_view(trigger_in_view.clone()))
                // Drawn last, above everything else.
                .child(deferred(
                    placement(self.direction, self.show_arrow).opacity(self.opacity).child(
                        div()
                            // Otherwise it would shrink to the strip, which
                            // is only as long as the trigger.
                            .flex_none()
                            .max_w(MAX_WIDTH)
                            // The arrow is positioned against the bubble.
                            .relative()
                            .child(KeptInside {
                                child: bubble(self.content, self.theme).into_any_element(),
                                direction: self.direction,
                                container: self.container,
                                show_arrow: self.show_arrow,
                                trigger_in_view: trigger_in_view.clone(),
                            })
                            // After the bubble, so it's drawn over its border.
                            .when(self.show_arrow, |d| {
                                d.child(arrow(self.direction, self.theme, trigger_in_view))
                            }),
                    ),
                ))
            })
    }
}

/// Fills the trigger, and records whether its middle is in view, not scrolled
/// out of it: the tooltip isn't clipped as the trigger is, so it would float
/// on its own. Set before the tooltip, which is deferred, paints.
fn track_in_view(in_view: Rc<Cell<bool>>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            in_view.set(window.content_mask().bounds.contains(&bounds.center()))
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Only as long as the trigger's side: a longer tooltip overflows both ends
/// evenly, so it stays centered.
fn placement(direction: TooltipDirection, show_arrow: bool) -> Div {
    let strip = div().absolute().flex();
    let gap = px(if show_arrow {
        GAP_TO_ARROW_TIP + ARROW_DEPTH
    } else {
        GAP_WITHOUT_ARROW
    });
    match direction {
        TooltipDirection::Top => strip
            .bottom(relative(1.))
            .left_0()
            .right_0()
            .justify_center()
            .pb(gap),
        TooltipDirection::Bottom => strip
            .top(relative(1.))
            .left_0()
            .right_0()
            .justify_center()
            .pt(gap),
        TooltipDirection::Left => strip
            .right(relative(1.))
            .top_0()
            .bottom_0()
            .items_center()
            .pr(gap),
        TooltipDirection::Right => strip
            .left(relative(1.))
            .top_0()
            .bottom_0()
            .items_center()
            .pl(gap),
    }
}

fn bubble(content: AnyElement, theme: Theme) -> Div {
    div()
        .px(px(8.))
        // The font sits high in its line: moved down 1px to look centered.
        .pt(px(5.))
        .pb(px(3.))
        .rounded(CORNER_RADIUS)
        .border(BORDER_WIDTH)
        .border_color(rgb(theme.border))
        .bg(rgb(theme.background))
        .shadow_md()
        .text_xs()
        .text_color(rgb(theme.text))
        .child(content)
}

/// The bubble, moved along its side of the trigger to stay inside the
/// window and the container. The arrow isn't moved, so it still points at the
/// trigger: the bubble moves only as far as the arrow stays on its straight
/// edge.
struct KeptInside {
    child: AnyElement,
    direction: TooltipDirection,
    container: Option<TooltipContainer>,
    show_arrow: bool,
    /// See `track_in_view`.
    trigger_in_view: Rc<Cell<bool>>,
}

impl IntoElement for KeptInside {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for KeptInside {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let window_bounds = Bounds::new(Point::default(), window.viewport_size());
        let area = match self.container.as_ref().and_then(|c| c.0.get()) {
            Some(container) => container.intersect(&window_bounds),
            None => window_bounds,
        };
        let vertical = matches!(
            self.direction,
            TooltipDirection::Left | TooltipDirection::Right
        );
        let along = |p: Point<Pixels>| if vertical { p.y } else { p.x };
        let length = if vertical {
            bounds.size.height
        } else {
            bounds.size.width
        };
        let max_shift = if self.show_arrow {
            (length / 2. - px(ARROW_BASE / 2.) - CORNER_RADIUS).max(px(0.))
        } else {
            Pixels::MAX
        };
        let shift = shift_into(
            along(bounds.origin),
            length,
            along(area.origin) + EDGE_MARGIN,
            along(area.bottom_right()) - EDGE_MARGIN,
        )
        .clamp(-max_shift, max_shift)
        .round();
        let offset = if vertical {
            point(px(0.), shift)
        } else {
            point(shift, px(0.))
        };
        window.with_element_offset(offset, |window| self.child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.trigger_in_view.get() {
            self.child.paint(window, cx);
        }
    }
}

/// How far to move a span at `start`, `length` long, to lie between `min`
/// and `max`; to start at `min` if it's too long to fit.
fn shift_into(start: Pixels, length: Pixels, min: Pixels, max: Pixels) -> Pixels {
    let end = start + length;
    if start < min || length > max - min {
        min - start
    } else if end > max {
        max - end
    } else {
        px(0.)
    }
}

/// Reaches into the bubble's border, to cover it where they join.
fn arrow(
    direction: TooltipDirection,
    theme: Theme,
    trigger_in_view: Rc<Cell<bool>>,
) -> impl IntoElement {
    let (across, along) = (px(ARROW_BASE), px(ARROW_DEPTH) + BORDER_WIDTH);
    let outside = px(-ARROW_DEPTH);
    let centered = |d: Div| match direction {
        TooltipDirection::Top | TooltipDirection::Bottom => d
            .w(across)
            .h(along)
            .left(relative(0.5))
            .ml(px(-ARROW_BASE / 2.)),
        TooltipDirection::Left | TooltipDirection::Right => d
            .w(along)
            .h(across)
            .top(relative(0.5))
            .mt(px(-ARROW_BASE / 2.)),
    };
    let side = |d: Div| match direction {
        // The bubble is above the trigger, so the arrow is on its bottom.
        TooltipDirection::Top => d.bottom(outside),
        TooltipDirection::Bottom => d.top(outside),
        TooltipDirection::Left => d.right(outside),
        TooltipDirection::Right => d.left(outside),
    };
    div().absolute().map(centered).map(side).child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                if trigger_in_view.get() {
                    paint_arrow(direction, theme, bounds, window)
                }
            },
        )
        .size_full(),
    )
}

/// Border over fill, as gpui draws the bubble's. Each is one shape, so they
/// stay right if made translucent: overlapping shapes would show darker.
fn paint_arrow(
    direction: TooltipDirection,
    theme: Theme,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let border = f32::from(BORDER_WIDTH);
    let length = ARROW_DEPTH + border;
    // Points are worked out for an arrow pointing up: `x` across its base,
    // `y` from its tip toward the bubble. Then turned to point at the trigger.
    let place = |x: f32, y: f32| -> Point<Pixels> {
        let (x, y) = match direction {
            TooltipDirection::Bottom => (x, y),
            TooltipDirection::Top => (x, length - y),
            TooltipDirection::Right => (y, x),
            TooltipDirection::Left => (length - y, x),
        };
        bounds.origin + point(px(x), px(y))
    };
    let shape = |points: &[(f32, f32)]| {
        let mut path = PathBuilder::fill();
        path.move_to(place(points[0].0, points[0].1));
        for &(x, y) in &points[1..] {
            path.line_to(place(x, y));
        }
        path.close();
        path.build()
    };

    let center = ARROW_BASE / 2.;
    // The border's inner edge: the outline moved toward the bubble far
    // enough that a 45° side is a border's width away. With 45° sides, a
    // triangle is as wide on each side of the center as it is deep.
    let inner_tip = border * std::f32::consts::SQRT_2;
    let inner_at_base = ARROW_DEPTH - inner_tip;
    let inner_at_bubble = length - inner_tip;

    // The whole arrow, and below its base the bubble's border, inside the
    // arrow's border: covering it opens the bubble into the arrow.
    let fill = shape(&[
        (center, 0.),
        (center + ARROW_DEPTH, ARROW_DEPTH),
        (center + inner_at_base, ARROW_DEPTH),
        (center + inner_at_bubble, length),
        (center - inner_at_bubble, length),
        (center - inner_at_base, ARROW_DEPTH),
        (center - ARROW_DEPTH, ARROW_DEPTH),
    ]);
    let border = shape(&[
        (center, 0.),
        (center + ARROW_DEPTH, ARROW_DEPTH),
        (center + inner_at_base, ARROW_DEPTH),
        (center, inner_tip),
        (center - inner_at_base, ARROW_DEPTH),
        (center - ARROW_DEPTH, ARROW_DEPTH),
    ]);
    if let Ok(path) = fill {
        window.paint_path(path, rgb(theme.background));
    }
    if let Ok(path) = border {
        window.paint_path(path, rgb(theme.border));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_into_moves_a_span_back_inside() {
        let shift = |start: f32, length: f32| shift_into(px(start), px(length), px(0.), px(100.));
        assert_eq!(shift(10., 50.), px(0.));
        assert_eq!(shift(80., 50.), px(-30.));
        assert_eq!(shift(-20., 50.), px(20.));
        // Too long: it starts at the start, overflowing the end.
        assert_eq!(shift(-20., 150.), px(20.));
        assert_eq!(shift(30., 150.), px(-30.));
    }

    #[test]
    fn mix_blends_each_channel() {
        assert_eq!(mix(0x000000, 0xffffff, 0.), 0x000000);
        assert_eq!(mix(0x000000, 0xffffff, 1.), 0xffffff);
        assert_eq!(mix(0x204060, 0x406080, 0.5), 0x305070);
    }
}
