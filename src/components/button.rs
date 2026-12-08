#![allow(dead_code, reason = "reusable component")]

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Rgba, Stateful, StatefulInteractiveElement, Styled, Window,
    div, prelude::FluentBuilder, px, rgb, rgba,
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
pub(super) struct Metrics {
    pub(super) height: Pixels,
    /// Horizontal padding on a side with only text
    pub(super) padding: Pixels,
    /// Horizontal padding on a side with extra content
    pub(super) slot_padding: Pixels,
    pub(super) gap: Pixels,
    /// How far the content is moved down
    pub(super) text_offset: Pixels,
    /// An icon button's icon
    pub(super) icon_size: Pixels,
}

impl ButtonSize {
    pub(super) fn metrics(self) -> Metrics {
        match self {
            ButtonSize::Small => Metrics {
                height: px(24.),
                padding: px(8.),
                slot_padding: px(6.),
                gap: px(6.),
                text_offset: px(1.),
                icon_size: px(14.),
            },
            ButtonSize::Medium => Metrics {
                height: px(32.),
                padding: px(12.),
                slot_padding: px(8.),
                gap: px(8.),
                text_offset: px(0.),
                icon_size: px(16.),
            },
            ButtonSize::Large => Metrics {
                height: px(40.),
                padding: px(16.),
                slot_padding: px(12.),
                gap: px(8.),
                text_offset: px(1.),
                icon_size: px(20.),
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

/// What every kind of button has, whatever it shows.
pub struct ButtonBase {
    id: ElementId,
    variant: ButtonVariant,
    size: ButtonSize,
    outline: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl ButtonBase {
    pub(super) fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            outline: false,
            disabled: false,
            on_click: None,
        }
    }

    pub(super) fn size(&self) -> ButtonSize {
        self.size
    }

    pub(super) fn text_color(&self) -> Rgba {
        self.variant.text_color(self.outline)
    }

    /// The button's box: its height, colors, border, corners and how it
    /// reacts to the pointer. Callers set the width and add the content.
    pub(super) fn render(self) -> Stateful<Div> {
        let colors = self.variant.colors(self.outline);
        let on_click = self.on_click;
        div()
            .id(self.id)
            .flex_none()
            .h(self.size.metrics().height)
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .border_2()
            .border_color(colors.border)
            .bg(colors.background)
            .text_color(colors.text)
            .map(|d| {
                if self.disabled {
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
    }
}

/// The options every kind of button takes. Import it to call them.
pub trait ButtonCommon: Sized {
    fn base(&mut self) -> &mut ButtonBase;

    fn variant(mut self, variant: ButtonVariant) -> Self {
        self.base().variant = variant;
        self
    }

    fn size(mut self, size: ButtonSize) -> Self {
        self.base().size = size;
        self
    }

    /// A visible border around a transparent background.
    fn outline(mut self, outline: bool) -> Self {
        self.base().outline = outline;
        self
    }

    /// Faded, and ignores the pointer: no hover and no clicks.
    fn disabled(mut self, disabled: bool) -> Self {
        self.base().disabled = disabled;
        self
    }

    fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.base().on_click = Some(Box::new(handler));
        self
    }
}

#[derive(IntoElement)]
pub struct Button {
    base: ButtonBase,
    content: AnyElement,
    left: Option<AnyElement>,
    right: Option<AnyElement>,
}

impl Button {
    /// `content` is any element; a string becomes its text.
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            base: ButtonBase::new(id),
            content: content.into_any_element(),
            left: None,
            right: None,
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
}

impl ButtonCommon for Button {
    fn base(&mut self) -> &mut ButtonBase {
        &mut self.base
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            base,
            content,
            left,
            right,
        } = self;
        let size = base.size();
        let metrics = size.metrics();
        let side_padding = |has_content: bool| {
            if has_content {
                metrics.slot_padding
            } else {
                metrics.padding
            }
        };

        base.render()
            .pl(side_padding(left.is_some()))
            .pr(side_padding(right.is_some()))
            .gap(metrics.gap)
            .map(|d| match size {
                ButtonSize::Small => d.text_xs(),
                ButtonSize::Medium => d.text_sm(),
                ButtonSize::Large => d.text_base(),
            })
            .font_weight(FontWeight::BOLD)
            .children(left)
            .child(div().relative().top(metrics.text_offset).child(content))
            .children(right)
    }
}
