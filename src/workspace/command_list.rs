use gpui::{
    AnyElement, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    ScrollHandle, Stateful, Styled, div, prelude::FluentBuilder, px, rgb, rgba, svg,
};

use crate::assets::CHEVRON_RIGHT_ICON;
use crate::components::scroll_area::ScrollArea;
use crate::model::command::{Arg, ArgKind, Command, ListedGroup};
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{surface, text};

/// For showing a command's arguments while it's hovered.
const ITEM: &str = "command-item";

/// A ghost button's hover background, as in the dropdown menu.
const HIGHLIGHT: u32 = 0xffffff19;

/// Command mode's list, joined below its input. `rows` are the scroll
/// handle's items, in order.
pub fn list_box(scroll: &ScrollHandle, rows: Vec<AnyElement>) -> Div {
    div()
        // Shrinks to fit the panel, once there are more than fit; then the
        // rows scroll.
        .min_h_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        // Joined to the input above it.
        .rounded_b_xl()
        .border(BORDER_WIDTH)
        // As the dropdown menu's.
        .border_color(rgb(surface::BORDER))
        .bg(rgb(surface::RAISED1))
        .child(
            ScrollArea::new("commands")
                .track_scroll(scroll)
                .min_h_0()
                .p_2()
                .scrollbar_padding(px(12.))
                .flex()
                .flex_col()
                .children(rows),
        )
}

pub fn section_header(name: &'static str) -> Div {
    div()
        .px_3()
        .pt_1()
        .pb_0p5()
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(text::SECONDARY))
        .child(name)
}

/// Like a Discord slash command: its name, then the arguments it needs and a
/// count of the optional ones, with its section at the right; its
/// description below.
pub fn command_item(id: impl Into<ElementId>, command: &Command, selected: bool) -> Stateful<Div> {
    let optional = command.optional_count();
    let title = div()
        .min_w_0()
        .flex()
        .items_center()
        .gap_1p5()
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(text::PRIMARY))
                .child(command.name),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                // Still taking up their space while hidden, so the row
                // doesn't change as the pointer moves over it.
                .when(!selected, |d| {
                    d.opacity(0.).group_hover(ITEM, |style| style.opacity(1.))
                })
                .children(command.required_args().map(|arg| {
                    div()
                        .px_1()
                        .rounded_sm()
                        // 50% opacity.
                        .bg(rgba(surface::BASE << 8 | 0x80))
                        .text_xs()
                        .text_color(primary(0.8))
                        .child(arg.name)
                }))
                .when(optional > 0, |d| {
                    d.child(div().w(px(2.)).h(px(10.)).bg(primary(0.2))).child(
                        div()
                            .text_xs()
                            .text_color(primary(0.5))
                            .child(format!("+{optional} optional")),
                    )
                }),
        );

    item(id, selected)
        .group(ITEM)
        .child(title_line(title, command.section.unwrap_or("")))
        .child(description_below(command.description))
}

/// Its name, with a mark that it holds more, and its section at the right;
/// its description below.
pub fn group_item(id: impl Into<ElementId>, group: &ListedGroup, selected: bool) -> Stateful<Div> {
    let title = div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(text::PRIMARY))
                .child(group.name),
        )
        .child(
            svg()
                .path(CHEVRON_RIGHT_ICON)
                .flex_none()
                .size(px(12.))
                // Its own blank side, besides the gap.
                .ml(px(-3.))
                // Level with the middle of the name's letters.
                .relative()
                .top(px(1.))
                .text_color(primary(0.5)),
        );
    item(id, selected)
        .child(title_line(title, group.section.unwrap_or("")))
        .child(description_below(group.description))
}

/// An argument to add: its name, what it takes and its description.
pub fn arg_item(id: impl Into<ElementId>, arg: &Arg, selected: bool) -> Stateful<Div> {
    item(id, selected).child(arg_details(arg))
}

/// About the argument being typed, when there's nothing to pick for it: on
/// one line, its description after its name.
pub fn info_item(arg: &Arg) -> Div {
    let title = div()
        .min_w_0()
        .flex()
        .items_baseline()
        .gap_2()
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(text::PRIMARY))
                .child(arg.name),
        )
        .child(description(arg.description).min_w_0().truncate());
    div()
        .text_sm()
        .px_3()
        .py_0()
        .child(title_line(title, kind_label(&arg.kind)))
}

pub fn choice_item(
    id: impl Into<ElementId>,
    choice: &'static str,
    selected: bool,
) -> Stateful<Div> {
    item(id, selected)
        .text_color(rgb(text::PRIMARY))
        .child(choice)
}

fn item(id: impl Into<ElementId>, selected: bool) -> Stateful<Div> {
    div()
        .id(id)
        // A medium button's.
        .text_sm()
        .flex()
        .flex_col()
        .px_3()
        .py_1p5()
        .rounded_md()
        .map(|d| {
            if selected {
                d.bg(rgba(HIGHLIGHT))
            } else {
                d.hover(|style| style.bg(rgba(HIGHLIGHT)))
            }
        })
}

fn arg_details(arg: &Arg) -> Div {
    let name = div()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(text::PRIMARY))
        .child(arg.name);
    div()
        .flex()
        .flex_col()
        .child(title_line(name, kind_label(&arg.kind)))
        .child(description_below(arg.description))
}

/// `title` with `label` at the right.
fn title_line(title: impl IntoElement, label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(title)
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(primary(0.4))
                .child(label),
        )
}

fn description(description: &'static str) -> Div {
    div().text_xs().text_color(primary(0.6)).child(description)
}

/// For under a title: closer to it than their line heights leave it.
fn description_below(text: &'static str) -> Div {
    description(text).mt(px(-4.))
}

fn kind_label(kind: &ArgKind) -> &'static str {
    match kind {
        ArgKind::Text => "text",
        ArgKind::Number => "number",
        ArgKind::Choice(_) => "choice",
    }
}

/// The primary text color at `opacity` (0 to 1): the item's texts differ by
/// it rather than by size.
pub fn primary(opacity: f32) -> Rgba {
    rgba(text::PRIMARY << 8 | (opacity * 255.).round() as u32)
}
