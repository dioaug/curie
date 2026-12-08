#![allow(dead_code, reason = "reusable component")]

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Rgba, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px, rgb, rgba,
};

use crate::colors::{ACCENT, surface};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    #[default]
    Secondary,
    /// No background or border until hovered; ignores `outline`.
    Ghost,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Clone, Copy)]
struct Metrics {
    height: Pixels,
    /// Horizontal padding on a side with only text
    padding: Pixels,
    /// Horizontal padding on a side with extra content
    slot_padding: Pixels,
    gap: Pixels,
    /// How far the content is moved down
    text_offset: Pixels,
}

impl ButtonSize {
    fn metrics(self) -> Metrics {
        match self {
            ButtonSize::Small => Metrics {
                height: px(24.),
                padding: px(8.),
                slot_padding: px(6.),
                gap: px(6.),
                text_offset: px(1.),
            },
            ButtonSize::Medium => Metrics {
                height: px(32.),
                padding: px(12.),
                slot_padding: px(8.),
                gap: px(8.),
                text_offset: px(0.),
            },
            ButtonSize::Large => Metrics {
                height: px(40.),
                padding: px(16.),
                slot_padding: px(12.),
                gap: px(8.),
                text_offset: px(1.),
            },
        }
    }
}

#[derive(Clone, Copy)]
struct Colors {
    background: Rgba,
    hover: Rgba,
    pressed: Rgba,
    border: Rgba,
    text: Rgba,
}

impl ButtonVariant {
    /// For icons in the button: svgs don't inherit the text color.
    pub fn text_color(self, outline: bool) -> Rgba {
        self.colors(outline).text
    }

    /// Filled buttons fade (Primary) or lighten (Secondary) as they're hovered
    /// and pressed; outlined and ghost ones fill in.
    fn colors(self, outline: bool) -> Colors {
        let transparent = rgba(0x00000000);
        match (self, outline) {
            (ButtonVariant::Primary, false) => Colors {
                background: rgb(ACCENT),
                hover: rgba(ACCENT << 8 | 0xd9),   // 85% opacity
                pressed: rgba(ACCENT << 8 | 0xb3), // 70% opacity
                border: transparent,
                text: rgb(surface::BASE),
            },
            (ButtonVariant::Primary, true) => Colors {
                background: transparent,
                hover: rgba(ACCENT << 8 | 0x26),   // 15% opacity
                pressed: rgba(ACCENT << 8 | 0x40), // 25% opacity
                border: rgba(ACCENT << 8 | 0x40),  // 25% opacity
                text: rgb(ACCENT),
            },
            (ButtonVariant::Secondary, false) => Colors {
                background: rgb(surface::RAISED1),
                hover: rgb(surface::RAISED2),
                pressed: rgb(surface::BORDER),
                border: transparent,
                text: rgb(0xe6e6e6),
            },
            (ButtonVariant::Secondary, true) => Colors {
                background: transparent,
                hover: rgb(surface::RAISED1),
                pressed: rgba(surface::BORDER_MUTED << 8 | 0x99), // 60% opacity
                border: rgb(surface::RAISED1),
                text: rgb(0xe6e6e6),
            },
            (ButtonVariant::Ghost, _) => Colors {
                background: transparent,
                hover: rgb(surface::RAISED1),
                pressed: rgba(surface::BORDER_MUTED << 8 | 0x99), // 60% opacity
                border: transparent,
                text: rgb(0xe6e6e6),
            },
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    content: AnyElement,
    left: Option<AnyElement>,
    right: Option<AnyElement>,
    variant: ButtonVariant,
    size: ButtonSize,
    outline: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    /// `content` is any element; a string becomes its text.
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            left: None,
            right: None,
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            outline: false,
            disabled: false,
            on_click: None,
        }
    }

    /// Shown before the content, e.g. an icon.
    pub fn left(mut self, element: impl IntoElement) -> Self {
        self.left = Some(element.into_any_element());
        self
    }

    /// Shown after the content, e.g. a key hint.
    pub fn right(mut self, element: impl IntoElement) -> Self {
        self.right = Some(element.into_any_element());
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// A visible border around a transparent background.
    pub fn outline(mut self, outline: bool) -> Self {
        self.outline = outline;
        self
    }

    /// Faded, and ignores the pointer: no hover and no clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            id,
            content,
            left,
            right,
            variant,
            size,
            outline,
            disabled,
            on_click,
        } = self;
        let colors = variant.colors(outline);
        let metrics = size.metrics();
        let side_padding = |has_content: bool| {
            if has_content {
                metrics.slot_padding
            } else {
                metrics.padding
            }
        };

        div()
            .id(id)
            .flex_none()
            .h(metrics.height)
            .pl(side_padding(left.is_some()))
            .pr(side_padding(right.is_some()))
            .flex()
            .items_center()
            .justify_center()
            .gap(metrics.gap)
            .rounded_md()
            .border_2()
            .border_color(colors.border)
            .bg(colors.background)
            .text_color(colors.text)
            .map(|d| match size {
                ButtonSize::Small => d.text_xs(),
                ButtonSize::Medium => d.text_sm(),
                ButtonSize::Large => d.text_base(),
            })
            .font_weight(FontWeight::BOLD)
            .map(|d| {
                if disabled {
                    d.opacity(0.5).cursor_not_allowed()
                } else {
                    d.cursor_pointer()
                        .hover(move |style| style.bg(colors.hover))
                        .active(move |style| style.bg(colors.pressed))
                        .when_some(on_click, |d, handler| {
                            d.on_click(move |event, window, cx| handler(event, window, cx))
                        })
                }
            })
            .children(left)
            .child(div().relative().top(metrics.text_offset).child(content))
            .children(right)
    }
}
