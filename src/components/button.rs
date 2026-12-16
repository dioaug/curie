#![allow(dead_code, reason = "reusable component")]

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Pixels, RenderOnce, Rgba, Stateful,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, rgb, rgba,
};

use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{ACCENT, DANGER, surface, text};

/// Between a focused button and the outline around it.
const FOCUS_GAP: Pixels = px(2.);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    #[default]
    Secondary,
    /// Like Primary, in red, for destructive actions.
    Danger,
}

/// How a variant's color is applied: set by `outline` and `ghost`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fill {
    Filled,
    /// A visible border around a transparent background.
    Outline,
    /// No background or border until hovered.
    Ghost,
}

impl Fill {
    /// Ghost wins if both are set.
    fn new(outline: bool, ghost: bool) -> Self {
        if ghost {
            Fill::Ghost
        } else if outline {
            Fill::Outline
        } else {
            Fill::Filled
        }
    }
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
    pub fn text_color(self, outline: bool, ghost: bool) -> Rgba {
        self.colors(Fill::new(outline, ghost)).text
    }

    fn colors(self, fill: Fill) -> Colors {
        match self {
            ButtonVariant::Primary => Self::solid(ACCENT, fill),
            ButtonVariant::Danger => Self::solid(DANGER, fill),
            ButtonVariant::Secondary => Self::neutral(fill),
        }
    }

    /// A strong color. Filled, it fades as it's hovered and pressed; outlined
    /// and ghost, the text takes the color and the background fills in with it.
    fn solid(color: u32, fill: Fill) -> Colors {
        let transparent = rgba(0x00000000);
        match fill {
            Fill::Filled => Colors {
                background: rgb(color),
                hover: rgba(color << 8 | 0xd9),   // 85% opacity
                pressed: rgba(color << 8 | 0xb3), // 70% opacity
                border: transparent,
                text: rgb(surface::BASE),
            },
            Fill::Outline => Colors {
                background: transparent,
                hover: rgba(color << 8 | 0x26),   // 15% opacity
                pressed: rgba(color << 8 | 0x40), // 25% opacity
                border: rgba(color << 8 | 0x40),  // 25% opacity
                text: rgb(color),
            },
            Fill::Ghost => Colors {
                background: transparent,
                hover: rgba(color << 8 | 0x26),   // 15% opacity
                pressed: rgba(color << 8 | 0x40), // 25% opacity
                border: transparent,
                text: rgb(color),
            },
        }
    }

    /// Greys: filled, it lightens as it's hovered and pressed; outlined and
    /// ghost, the background fills in.
    fn neutral(fill: Fill) -> Colors {
        let transparent = rgba(0x00000000);
        match fill {
            Fill::Filled => Colors {
                background: rgb(surface::RAISED1),
                hover: rgb(surface::RAISED2),
                pressed: rgb(surface::BORDER),
                border: transparent,
                text: rgb(text::PRIMARY),
            },
            Fill::Outline => Colors {
                background: transparent,
                hover: rgb(surface::RAISED1),
                pressed: rgba(surface::BORDER_MUTED << 8 | 0x99), // 60% opacity
                border: rgb(surface::RAISED1),
                text: rgb(text::PRIMARY),
            },
            Fill::Ghost => Colors {
                background: transparent,
                // Translucent white, so it lightens whatever it's on (the page,
                // a menu, a hovered row) by the same amount.
                hover: rgba(surface::RAISED1_OVERLAY),
                pressed: rgba(0xffffff0f), // 6% opacity
                border: transparent,
                text: rgb(text::PRIMARY),
            },
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type PressHandler = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// What every kind of button has, whatever it shows.
pub struct ButtonBase {
    id: ElementId,
    variant: ButtonVariant,
    size: ButtonSize,
    outline: bool,
    ghost: bool,
    disabled: bool,
    selected: bool,
    focused: bool,
    on_click: Option<ClickHandler>,
    on_press: Option<PressHandler>,
}

impl ButtonBase {
    pub(super) fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            outline: false,
            ghost: false,
            disabled: false,
            selected: false,
            focused: false,
            on_click: None,
            on_press: None,
        }
    }

    pub(super) fn size(&self) -> ButtonSize {
        self.size
    }

    pub(super) fn text_color(&self) -> Rgba {
        self.variant.text_color(self.outline, self.ghost)
    }

    /// The button's box: its height, colors, border, corners and how it
    /// reacts to the pointer. Callers set the width and add the content.
    pub(super) fn render(self) -> Stateful<Div> {
        let colors = self.variant.colors(Fill::new(self.outline, self.ghost));
        let on_click = self.on_click;
        let on_press = self.on_press;
        div()
            .id(self.id)
            // The focus outline is positioned against it.
            .relative()
            .flex_none()
            .h(self.size.metrics().height)
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .border(BORDER_WIDTH)
            .border_color(colors.border)
            .bg(if self.selected {
                colors.hover
            } else {
                colors.background
            })
            .text_color(colors.text)
            .when(self.focused, |d| d.child(focus_outline()))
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
                        .when_some(on_press, |d, handler| {
                            d.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                                handler(event, window, cx)
                            })
                        })
                }
            })
    }
}

/// Around the button, a little apart: it shows whatever the button's color,
/// and takes no space.
fn focus_outline() -> Div {
    // From inside the button's border.
    let outside = -(BORDER_WIDTH * 2. + FOCUS_GAP);
    div()
        .absolute()
        .top(outside)
        .bottom(outside)
        .left(outside)
        .right(outside)
        // The button's, and as much further out.
        .rounded(px(6.) + BORDER_WIDTH + FOCUS_GAP)
        .border(BORDER_WIDTH)
        .border_color(rgb(ACCENT))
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

    /// No background or border until hovered. Wins over `outline`.
    fn ghost(mut self, ghost: bool) -> Self {
        self.base().ghost = ghost;
        self
    }

    /// Faded, and ignores the pointer: no hover and no clicks.
    fn disabled(mut self, disabled: bool) -> Self {
        self.base().disabled = disabled;
        self
    }

    /// Keeps the hover color, e.g. while the menu it opens is open.
    fn selected(mut self, selected: bool) -> Self {
        self.base().selected = selected;
        self
    }

    /// Outlined, as the one the keys act on. Only its look: whoever has the
    /// keys presses it.
    fn focused(mut self, focused: bool) -> Self {
        self.base().focused = focused;
        self
    }

    fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.base().on_click = Some(Box::new(handler));
        self
    }

    /// Runs as soon as the button is pressed, before it's released; menus
    /// usually open this way.
    fn on_press(
        mut self,
        handler: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.base().on_press = Some(Box::new(handler));
        self
    }
}

#[derive(IntoElement)]
pub struct Button {
    base: ButtonBase,
    content: AnyElement,
    left: Option<AnyElement>,
    right: Option<AnyElement>,
    full_width: bool,
}

impl Button {
    /// `content` is any element; a string becomes its text.
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            base: ButtonBase::new(id),
            content: content.into_any_element(),
            left: None,
            right: None,
            full_width: false,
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

    /// Fills its container's width, with the content at the start, e.g. for
    /// the items of a menu.
    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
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
            full_width,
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
            .when(full_width, |d| d.w_full().justify_start())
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
