use gpui::{
    App, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px, rgb, rgba, svg, transparent_black,
};

use super::main_content::ROOT_PADDING;
use crate::PLACEHOLDER_ICON;
use crate::theme::colors::{ACCENT, DANGER, NEW_MODE, VISUAL_MODE, selection, surface, text};

pub const SIDEBAR_WIDTH: Pixels = px(320.);

const ICON_BOX: Pixels = px(28.);
const ICON_SIZE: Pixels = px(16.);
/// Around the icon box.
const PADDING: Pixels = px(8.);

pub fn sidebar() -> Div {
    div()
        .flex_none()
        .w(SIDEBAR_WIDTH)
        .h_full()
        .p(ROOT_PADDING)
        .flex()
        .flex_col()
        .gap_1()
        .bg(rgb(surface::SIDEBAR))
        .text_sm()
        .text_color(rgb(text::SECONDARY))
        .children(
            [
                ("Item1", ACCENT),
                ("Item2", VISUAL_MODE),
                ("Item3", NEW_MODE),
                ("Item4", DANGER),
            ]
            .map(|(label, color)| {
                nav_button(
                    label,
                    Some(PLACEHOLDER_ICON.into()),
                    color,
                    label,
                    label == "Item1",
                )
            }),
        )
}

/// A button with a label and, at its left, a box for an icon (an svg's asset
/// path; the box is empty without one), tinted with `color`. Selected, it
/// looks like a muted selection in the task list. Its text is Muted, white
/// while hovered or selected. It fills its parent's width.
fn nav_button(
    id: impl Into<ElementId>,
    icon: Option<SharedString>,
    color: u32,
    label: impl Into<SharedString>,
    selected: bool,
) -> NavButton {
    NavButton {
        id: id.into(),
        icon,
        color,
        label: label.into(),
        selected,
    }
}

#[derive(IntoElement)]
struct NavButton {
    id: ElementId,
    icon: Option<SharedString>,
    color: u32,
    label: SharedString,
    selected: bool,
}

impl RenderOnce for NavButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // A hover style can't color the label: text takes its color when
        // it's laid out, before the pointer is checked. So the hover is kept
        // here, and the label colored by it on the next render.
        let hovered = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        let text_color = if self.selected || *hovered.read(cx) {
            text::STRONG
        } else {
            text::MUTED
        };
        let color = self.color;
        div()
            .id(self.id)
            .flex()
            .items_center()
            .gap(px(12.))
            .p(PADDING)
            .pr(px(16.))
            .rounded_xl()
            // Always there, so the selected border doesn't shift the layout.
            .border_2()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(text_color))
            // Already where it leads: nothing to click.
            .when(!self.selected, |d| d.cursor_pointer())
            .on_hover(move |is_hovered, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = *is_hovered;
                    cx.notify();
                });
            })
            .map(|d| {
                if self.selected {
                    d.bg(rgba(selection::MUTED))
                        .border_color(rgb(surface::BORDER_MUTED))
                } else {
                    d.border_color(transparent_black())
                        .hover(|style| style.bg(rgba(selection::MUTED)))
                        // About half its opacity.
                        .active(|style| style.bg(rgba(selection::MUTED & !0xff | 0x07)))
                }
            })
            .child(
                div()
                    .flex_none()
                    .size(ICON_BOX)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    // 15% opacity: translucent, so it shows the same as the
                    // button is hovered and pressed.
                    .bg(rgba(color << 8 | 0x26))
                    .when_some(self.icon, |d, icon| {
                        // svgs don't inherit the text color.
                        d.child(svg().path(icon).size(ICON_SIZE).text_color(rgb(color)))
                    }),
            )
            .child(self.label)
    }
}
