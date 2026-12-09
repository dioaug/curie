//! A label that appears beside an element while it's hovered, with an arrow
//! pointing at it.
//!
//! ```ignore
//! Tooltip::new("delete-tip", "Delete task")
//!     .direction(TooltipDirection::Bottom)
//!     .child(IconButton::new("delete", TRASH_ICON))
//! ```

#![allow(dead_code, reason = "reusable component")]

use gpui::{
    AnyElement, App, Bounds, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    PathBuilder, Pixels, Point, RenderOnce, StatefulInteractiveElement, Styled, Window, canvas,
    deferred, div, point, prelude::FluentBuilder, px, relative, rgb,
};

use crate::theme::colors::text;

const BACKGROUND: u32 = 0x202020;
const BORDER_COLOR: u32 = 0x4d4d4d;

/// The space between the trigger and the arrow's tip.
const GAP: f32 = 4.;
/// The space between the trigger and the bubble, without an arrow.
const GAP_WITHOUT_ARROW: f32 = 6.;
/// Longer text wraps.
const MAX_WIDTH: Pixels = px(240.);
/// The bubble's border.
const BORDER: f32 = 2.;
/// How far the arrow sticks out from the bubble. Its base is twice as wide,
/// so its sides are at 45°.
const ARROW_DEPTH: f32 = 6.;
const ARROW_BASE: f32 = ARROW_DEPTH * 2.;

/// Which side of the trigger the tooltip appears on. It's centered along
/// that side.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum TooltipDirection {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    content: AnyElement,
    direction: TooltipDirection,
    open: bool,
    show_arrow: bool,
    /// The trigger: hovering these shows the tooltip.
    children: Vec<AnyElement>,
}

impl Tooltip {
    /// `content` is any element; a string becomes its text.
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            direction: TooltipDirection::default(),
            open: false,
            show_arrow: true,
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

    /// Whether the arrow pointing at the trigger is drawn. It is by default.
    pub fn arrow(mut self, show: bool) -> Self {
        self.show_arrow = show;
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
                // Drawn last, above everything else.
                d.child(deferred(
                    placement(self.direction, self.show_arrow).child(
                        div()
                            // Otherwise it would shrink to the strip, which
                            // is only as long as the trigger.
                            .flex_none()
                            .max_w(MAX_WIDTH)
                            // The arrow is positioned against the bubble.
                            .relative()
                            .child(bubble(self.content))
                            // After the bubble, so it's drawn over its border.
                            .when(self.show_arrow, |d| d.child(arrow(self.direction))),
                    ),
                ))
            })
    }
}

/// A strip along one side of the trigger, as long as that side, that centers
/// the tooltip on it. The tooltip may be longer than the strip: it then
/// overflows both ends evenly.
fn placement(direction: TooltipDirection, show_arrow: bool) -> Div {
    let strip = div().absolute().flex();
    let gap = px(if show_arrow {
        GAP + ARROW_DEPTH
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

fn bubble(content: AnyElement) -> Div {
    div()
        .px(px(8.))
        // The font sits high in its line: moved down 1px to look centered.
        .pt(px(5.))
        .pb(px(3.))
        .rounded_md()
        .border_2()
        .border_color(rgb(BORDER_COLOR))
        .bg(rgb(BACKGROUND))
        .shadow_md()
        .text_xs()
        .text_color(rgb(text::PRIMARY))
        .child(content)
}

/// A triangle on the bubble's side facing the trigger, pointing at it. It
/// reaches into the bubble's border, to cover it where they join.
fn arrow(direction: TooltipDirection) -> impl IntoElement {
    // Across the arrow's base, and from its tip to the bubble's inner edge.
    let (across, along) = (px(ARROW_BASE), px(ARROW_DEPTH + BORDER));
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
            move |bounds, _, window, _| paint_arrow(direction, bounds, window),
        )
        .size_full(),
    )
}

/// Draws the arrow's fill, then its border over it, as the bubble's are
/// drawn. Each is one shape, so they stay right if made translucent: where
/// shapes overlapped, they'd show darker.
fn paint_arrow(direction: TooltipDirection, bounds: Bounds<Pixels>, window: &mut Window) {
    let length = ARROW_DEPTH + BORDER;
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
    let inner_tip = BORDER * std::f32::consts::SQRT_2;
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
    // Between the outline and the inner edge; it meets the bubble's border.
    let border = shape(&[
        (center, 0.),
        (center + ARROW_DEPTH, ARROW_DEPTH),
        (center + inner_at_base, ARROW_DEPTH),
        (center, inner_tip),
        (center - inner_at_base, ARROW_DEPTH),
        (center - ARROW_DEPTH, ARROW_DEPTH),
    ]);
    if let Ok(path) = fill {
        window.paint_path(path, rgb(BACKGROUND));
    }
    if let Ok(path) = border {
        window.paint_path(path, rgb(BORDER_COLOR));
    }
}
