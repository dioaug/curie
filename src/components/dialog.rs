#![allow(dead_code, reason = "reusable component")]

use gpui::{
    AnyElement, App, BoxShadow, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, RenderOnce, Styled, Window, div, hsla, point, prelude::FluentBuilder,
    px, rgba,
};

type OnDismiss = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// Content in a panel over everything, the window dimmed behind it. By
/// default it's shown as the command palette is: near the top, so it stays
/// put as it grows. To be drawn last, so it's on top and takes the clicks.
#[derive(IntoElement)]
pub struct Dialog {
    content: AnyElement,
    on_dismiss: Option<OnDismiss>,
    centered: bool,
    width: Pixels,
    max_height: Pixels,
    height: Option<Pixels>,
    dims_window: bool,
}

impl Dialog {
    pub fn new(content: impl IntoElement) -> Self {
        Self {
            content: content.into_any_element(),
            on_dismiss: None,
            centered: false,
            width: px(480.),
            max_height: px(530.),
            height: None,
            dims_window: true,
        }
    }

    /// For a click outside the panel.
    pub fn on_dismiss(
        mut self,
        listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Box::new(listener));
        self
    }

    /// In the middle of the window, rather than near the top.
    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /// The content's, at most: a narrower window squeezes it.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    pub fn max_height(mut self, max_height: Pixels) -> Self {
        self.max_height = max_height;
        self
    }

    /// Leaves the window behind undimmed. It still can't be clicked.
    pub fn undimmed(mut self) -> Self {
        self.dims_window = false;
        self
    }

    /// The panel's, whatever its content: a shorter window squeezes it.
    /// The content fills it with `flex_1`.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self.max_height = self.max_height.max(height);
        self
    }
}

impl RenderOnce for Dialog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let panel = div()
            .w_full()
            .when_some(self.height, |d, height| d.h(height))
            .max_h_full()
            .flex()
            .flex_col()
            .p_0p5()
            // A step rounder than its content, which is `rounded_xl`.
            .rounded_2xl()
            // Black at 80%.
            .bg(rgba(0x000000cc))
            .shadow(vec![BoxShadow {
                color: hsla(0., 0., 0., 0.95),
                offset: point(px(0.), px(8.)),
                blur_radius: px(20.),
                spread_radius: px(-6.),
            }])
            // Keeps the keys where they are inside, rather than giving them
            // to whatever is focusable behind.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .child(self.content);

        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .right_0()
            // Black at 50%, over the whole window.
            .when(self.dims_window, |d| d.bg(rgba(0x00000080)))
            // Keeps the pointer from what's under it.
            .occlude()
            .when_some(self.on_dismiss, |d, on_dismiss| {
                d.on_mouse_down(MouseButton::Left, on_dismiss)
            })
            .p_4()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w_full()
                    // The padding on each side, besides.
                    .max_w(self.width + px(32.))
                    .max_h(self.max_height)
                    .px_4()
                    // Not a block: there, the panel's `max_h_full` is ignored
                    // and it grows past the bottom with its content.
                    .flex()
                    .flex_col()
                    // Near the top: as tall as it can be, the panel at its
                    // top. Centered, as tall as the panel.
                    .when(!self.centered, |d| d.h_full())
                    .child(panel),
            )
    }
}
