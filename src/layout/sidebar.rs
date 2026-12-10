use std::rc::Rc;

use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px, rgb, rgba, svg, transparent_black,
};

use super::main_content::ROOT_PADDING;
use crate::assets::PLACEHOLDER_ICON;
use crate::components::tooltip::{Tooltip, TooltipDirection};
use crate::theme::colors::{ACCENT, DANGER, NEW_MODE, VISUAL_MODE, selection, surface, text};

const SIDEBAR_WIDTH: Pixels = px(320.);

const ICON_BOX: Pixels = px(28.);
const ICON_SIZE: Pixels = px(16.);
/// Around the icon box.
const PADDING: Pixels = px(8.);

/// The sidebar's items: a label, and its icon's color (see `nav_button`).
pub const SIDEBAR_ITEMS: [(&str, Option<u32>); 4] = [
    ("Item1", None),
    ("Item2", Some(VISUAL_MODE)),
    ("Item3", Some(NEW_MODE)),
    ("Item4", Some(DANGER)),
];

/// The sidebar's width; `compact`, just wide enough for the icons.
pub fn sidebar_width(compact: bool) -> Pixels {
    if compact {
        // A nav button's icon box, padding and border, and the sidebar's padding.
        ICON_BOX + PADDING * 2. + px(2.) * 2. + ROOT_PADDING * 2.
    } else {
        SIDEBAR_WIDTH
    }
}

/// `selected` is the open item. `cursor` is the item Switch mode's keys
/// act on, while it has them. `compact` shows only the items' icons.
/// `on_select` gets the index of a clicked item.
pub fn sidebar(
    selected: usize,
    cursor: Option<usize>,
    compact: bool,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let on_select = Rc::new(on_select);
    div()
        .flex_none()
        .w(sidebar_width(compact))
        .h_full()
        .p(ROOT_PADDING)
        .flex()
        .flex_col()
        .gap_1()
        .bg(rgb(surface::SIDEBAR))
        .text_sm()
        .text_color(rgb(text::SECONDARY))
        .children(
            SIDEBAR_ITEMS
                .iter()
                .enumerate()
                .map(|(i, &(label, color))| {
                    nav_button(label, Some(PLACEHOLDER_ICON.into()), color, label)
                        .selected(i == selected)
                        .cursor(cursor == Some(i))
                        .focused(cursor.is_some())
                        .compact(compact)
                        .on_click({
                            let on_select = on_select.clone();
                            move |_, window, cx| on_select(i, window, cx)
                        })
                }),
        )
}

/// A button with a label and, at its left, a box for an icon (an svg's asset
/// path; the box is empty without one). It fills its parent's width. Its text
/// is Muted, white while hovered, selected or under the cursor. The icon and
/// its box are tinted with `color`, or without one, the label's color.
fn nav_button(
    id: impl Into<ElementId>,
    icon: Option<SharedString>,
    color: Option<u32>,
    label: impl Into<SharedString>,
) -> NavButton {
    NavButton {
        id: id.into(),
        icon,
        color,
        label: label.into(),
        selected: false,
        cursor: false,
        focused: false,
        compact: false,
        on_click: None,
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
struct NavButton {
    id: ElementId,
    icon: Option<SharedString>,
    color: Option<u32>,
    label: SharedString,
    selected: bool,
    cursor: bool,
    focused: bool,
    compact: bool,
    on_click: Option<ClickHandler>,
}

impl NavButton {
    /// The open item: it looks like a selection in the task list.
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Outlined, like the task list's cursor.
    fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }

    /// Whether its list has the keys. If not, a selection is muted, as the
    /// task list's is behind the command input.
    fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Only the icon, without the label.
    fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for NavButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // A hover style can't color the label: text takes its color when
        // it's laid out, before the pointer is checked. So the hover is kept
        // here, and the label colored by it on the next render.
        let hovered = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        let text_color = if self.selected || self.cursor || *hovered.read(cx) {
            text::STRONG
        } else {
            text::MUTED
        };
        let color = self.color.unwrap_or(text_color);
        let tooltip_id = ElementId::NamedChild(Box::new(self.id.clone()), "tooltip".into());
        let label = self.label.clone();
        let button = div()
            .id(self.id)
            .flex()
            .items_center()
            .gap(px(12.))
            .p(PADDING)
            .map(|d| {
                if self.compact {
                    d.justify_center()
                } else {
                    d.pr(px(16.))
                }
            })
            .rounded_xl()
            // Always there, so the selected border doesn't shift the layout.
            .border_2()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(text_color))
            // Already where it leads: nothing to click.
            .when(!self.selected, |d| d.cursor_pointer())
            .when_some(self.on_click, |d, handler| {
                d.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .on_hover(move |is_hovered, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = *is_hovered;
                    cx.notify();
                });
            })
            .border_color(if self.cursor {
                rgb(ACCENT).into()
            } else if self.selected && !self.focused {
                rgb(surface::BORDER_MUTED).into()
            } else {
                transparent_black()
            })
            .map(|d| {
                if self.selected {
                    d.bg(rgba(if self.focused {
                        selection::BG
                    } else {
                        selection::MUTED
                    }))
                } else {
                    d.hover(|style| style.bg(rgba(selection::MUTED)))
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
            .when(!self.compact, |d| d.child(self.label));

        // Compact hides the label, so it's shown on hover instead, and all
        // together in Switch mode.
        if self.compact {
            Tooltip::new(tooltip_id, label)
                .direction(TooltipDirection::Right)
                .open(self.focused)
                .child(button)
                .into_any_element()
        } else {
            button.into_any_element()
        }
    }
}
