use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Div, IntoElement, ParentElement, Pixels, Styled, div,
    ease_out_quint, prelude::FluentBuilder, pulsating_between, px, rgb, rgba, svg,
};

use crate::assets::CHECK_ICON;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{self, ACCENT, surface};

/// How long the checkmark takes to draw itself.
const DRAW_DURATION: Duration = Duration::from_millis(250);
/// How long the ripple takes to spread and fade.
const RIPPLE_DURATION: Duration = Duration::from_millis(1000);
/// How long checking a box animates for, all effects included.
pub const CHECK_DURATION: Duration = RIPPLE_DURATION;

/// The box's side; `size_5`.
const BOX_SIZE: f32 = 20.;
/// The box's corner radius; `rounded_sm`.
const BOX_RADIUS: f32 = 4.;
/// How far the ripple spreads from the box's edge.
const RIPPLE_SPREAD: f32 = 8.;

/// `animate` plays the checking effects, for a task that was just completed:
/// a ripple spreads from the box and the checkmark draws in. `muted` fills a
/// checked box with the unchecked border's color instead of the accent.
pub fn checkbox(done: bool, animate: bool, muted: bool, line_height: Pixels) -> impl IntoElement {
    let check_box = check_box().map(|d| {
        if done {
            d.bg(rgb(if muted {
                surface::BORDER_STRONG
            } else {
                ACCENT
            }))
            .child(check_mark(animate))
        } else {
            d.border(BORDER_WIDTH).border_color(rgb(surface::BORDER_STRONG))
        }
    });
    if !(done && animate) {
        return line_box(line_height, check_box);
    }
    line_box(
        line_height,
        // The ripple is positioned against the box.
        div().relative().child(ripple()).child(check_box),
    )
}

/// A ring that spreads out from the box and fades.
fn ripple() -> impl IntoElement {
    div()
        .absolute()
        .border_3()
        .border_color(rgb(ACCENT))
        .with_animation(
            "check-ripple",
            Animation::new(RIPPLE_DURATION).with_easing(ease_out_quint()),
            |ring, t| {
                let spread = RIPPLE_SPREAD * t;
                ring.size(px(BOX_SIZE + 2. * spread))
                    .left(px(-spread))
                    .top(px(-spread))
                    // An outline's corners curve around the box's, so they
                    // round more the further out it is.
                    .rounded(px(BOX_RADIUS + spread))
                    .opacity(0.6 * (1. - t))
            },
        )
}

/// The new task's checkbox: faded, with a pulsing square inside.
pub fn pending_checkbox(line_height: Pixels) -> impl IntoElement {
    line_box(
        line_height,
        check_box()
            .border(BORDER_WIDTH)
            .border_color(rgba(surface::BORDER_STRONG << 8 | 0x66))
            .child(pending_square(px(10.))),
    )
}

/// A square in New mode's color, pulsing: something being added.
pub fn pending_square(size: Pixels) -> impl IntoElement {
    div()
        .size(size)
        .rounded_xs()
        .bg(rgb(colors::NEW_MODE))
        .with_animation(
            "adding-todo-pulse",
            Animation::new(Duration::from_millis(1500))
                .repeat()
                .with_easing(pulsating_between(0.2, 1.0)),
            |square, alpha| square.opacity(alpha),
        )
}

fn check_mark(animate: bool) -> AnyElement {
    let mark = svg()
        .flex_none()
        .path(CHECK_ICON)
        .size_4()
        .text_color(rgb(surface::BASE));
    if !animate {
        return mark.into_any_element();
    }
    // Drawn from left to right: a window over the mark widens to show it.
    div()
        .relative()
        .size_4()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .overflow_hidden()
                .child(mark)
                .with_animation(
                    "check-mark",
                    Animation::new(DRAW_DURATION).with_easing(ease_out_quint()),
                    |reveal, delta| reveal.w(px(16.) * delta),
                ),
        )
        .into_any_element()
}

fn check_box() -> Div {
    div()
        .size_5()
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
}

/// One text line tall, so the checkbox lines up with the first line of a task
/// that wraps.
fn line_box(line_height: Pixels, checkbox: impl IntoElement) -> Div {
    div()
        .flex_none()
        .h(line_height)
        .flex()
        .items_center()
        .child(checkbox)
}
