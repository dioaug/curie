use gpui::{
    Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba, Styled, div,
    prelude::FluentBuilder, px, rgb, rgba,
};

use crate::components::scroll_area::ScrollArea;
use crate::model::command::Command;
use crate::theme::colors::{surface, text};

/// For showing a command's arguments while it's hovered.
const ITEM: &str = "command-item";

/// A ghost button's hover background, as in the dropdown menu.
const HIGHLIGHT: u32 = 0xffffff19;

/// Command mode's list, joined below its input: the commands under a header
/// for each group, in the order given. `selected` is highlighted.
pub fn command_list(commands: &[Command], selected: Option<usize>) -> Div {
    let mut items = Vec::new();
    let mut group = None;
    for (i, command) in commands.iter().enumerate() {
        if group != Some(command.group) {
            group = Some(command.group);
            items.push(
                group_header(command.group)
                    .when(i > 0, |d| d.mt_4())
                    .into_any_element(),
            );
        }
        items.push(command_item(i, command, selected == Some(i)).into_any_element());
    }
    div()
        // Shrinks to fit the panel, once there are more than fit; then the
        // commands scroll.
        .min_h_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        // Joined to the input above it.
        .rounded_b_lg()
        .border_2()
        // As the dropdown menu's.
        .border_color(rgb(surface::BORDER))
        .bg(rgb(surface::RAISED1))
        .child(
            ScrollArea::new("commands")
                .min_h_0()
                .p_2()
                .scrollbar_padding(px(12.))
                .flex()
                .flex_col()
                .children(items),
        )
}

fn group_header(name: &'static str) -> Div {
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
/// count of the optional ones, with its group at the right; its description
/// below.
fn command_item(i: usize, command: &Command, selected: bool) -> impl IntoElement {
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
    let group = div()
        .flex_none()
        .text_xs()
        .text_color(primary(0.4))
        .child(command.group);

    div()
        .id(("command", i))
        .group(ITEM)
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
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(title)
                .child(group),
        )
        .child(
            div()
                .text_xs()
                .text_color(primary(0.6))
                .child(command.description),
        )
}

/// The primary text color at `opacity` (0 to 1): the item's texts differ by
/// it rather than by size.
fn primary(opacity: f32) -> Rgba {
    rgba(text::PRIMARY << 8 | (opacity * 255.).round() as u32)
}
