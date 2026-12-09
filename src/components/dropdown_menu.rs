//! A floating panel for a menu's content, e.g. opened from a "more" button.
//! It only draws the panel: where it appears, and when it opens and closes,
//! is up to the caller.

#![allow(dead_code, reason = "reusable component")]

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, Styled, Window, div, px, rgb,
};

use crate::theme::colors::surface;

#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    children: Vec<AnyElement>,
}

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for DropdownMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            // Covers what's under it: no hover or clicks get through.
            .occlude()
            // A press inside isn't a press outside (which callers use to close
            // the menu), and doesn't move focus.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .min_w(px(160.))
            .p_1()
            .flex()
            .flex_col()
            .rounded_lg()
            .border_2()
            .border_color(rgb(surface::BORDER))
            .bg(rgb(surface::RAISED1))
            .shadow_lg()
            .children(self.children)
    }
}
