use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window, deferred, div, prelude::FluentBuilder, px, rgb,
    rgba, svg, transparent_black,
};

use super::main_content::ROOT_PADDING;
use super::title_bar::traffic_lights_center;
use crate::components::checkbox::pending_square;
use crate::components::flash::flash;
use crate::components::scroll_area::{
    EDGE_FADE, ScrollArea, ScrollbarVisibility, opacity_under_fades,
};
use crate::components::tooltip::{Tooltip, TooltipDirection};
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{ACCENT, NEW_MODE, SWITCH_MODE, selection, surface, text};

const SIDEBAR_WIDTH: Pixels = px(320.);

const ICON_BOX: Pixels = px(28.);
const ICON_SIZE: Pixels = px(16.);
/// Between the items.
pub const ITEM_GAP: Pixels = px(4.);
/// Around the icon box.
const PADDING: Pixels = px(8.);

pub struct SidebarItem {
    pub id: ElementId,
    pub label: SharedString,
    /// An svg's asset path.
    pub icon: SharedString,
    /// See `nav_button`.
    pub color: Option<u32>,
    /// Shown in place of the label while the title is edited.
    pub editor: Option<AnyElement>,
    /// See `NavButton::added_at`.
    pub added_at: Option<Instant>,
}

/// The item Switch mode's keys act on.
pub struct SidebarCursor {
    pub index: usize,
    /// While a dialog has the keys.
    pub muted: bool,
}

/// The sidebar's width; `compact`, just wide enough for the icons.
pub fn sidebar_width(compact: bool) -> Pixels {
    if compact {
        compact_button_size() + compact_padding() * 2.
    } else {
        SIDEBAR_WIDTH
    }
}

/// At the compact sidebar's sides: lines its buttons up under the middle
/// traffic light, where there are some.
fn compact_padding() -> Pixels {
    match traffic_lights_center() {
        Some(center) => center - compact_button_size() / 2.,
        None => ROOT_PADDING,
    }
}

/// A compact nav button is square: its icon box, padding and border.
fn compact_button_size() -> Pixels {
    ICON_BOX + PADDING * 2. + BORDER_WIDTH * 2.
}

/// `selected` is the open item. `cursor` is there in Switch mode. `compact`
/// shows only the items' icons.
/// `new_item` is an item being added: where it goes among `items`, and the
/// editor for its title. `on_select` gets the index of a clicked item, and
/// `on_edit` of a double-clicked one. The items, with the new one among them,
/// are `scroll`'s.
#[allow(clippy::too_many_arguments, reason = "each is its own thing")]
pub fn sidebar(
    items: Vec<SidebarItem>,
    selected: usize,
    cursor: Option<SidebarCursor>,
    compact: bool,
    new_item: Option<(usize, AnyElement)>,
    scroll: &ScrollHandle,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
    on_edit: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> ScrollArea {
    let has_keys = cursor.as_ref().is_some_and(|cursor| !cursor.muted);
    let cursor = cursor.map(|cursor| cursor.index);
    let on_select = Rc::new(on_select);
    let on_edit = Rc::new(on_edit);
    let mut buttons: Vec<NavButton> = items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            nav_button(item.id, Some(item.icon), item.color, item.label)
                .selected(i == selected)
                .cursor(cursor == Some(i))
                .focused(has_keys)
                .accent(if has_keys { SWITCH_MODE } else { surface::BORDER_MUTED })
                .muted(true)
                .compact(compact)
                .editor(item.editor)
                .added_at(item.added_at)
                .on_click({
                    let on_select = on_select.clone();
                    let on_edit = on_edit.clone();
                    move |event, window, cx| {
                        if event.click_count() == 2 {
                            on_edit(i, window, cx)
                        } else {
                            on_select(i, window, cx)
                        }
                    }
                })
        })
        .collect();
    if let Some((index, editor)) = new_item {
        let button = nav_button("new-item", None, Some(NEW_MODE), "")
            .compact(compact)
            .editor(Some(editor))
            .pending(true);
        buttons.insert(index.min(buttons.len()), button);
    }
    let buttons = buttons.into_iter().enumerate().map(|(i, button)| {
        button.tooltip_opacity(opacity_under_fades(scroll, i, EDGE_FADE))
    });
    ScrollArea::new("sidebar")
        .track_scroll(scroll)
        .scrollbar_visibility(if compact {
            // It would be against the buttons.
            ScrollbarVisibility::Hidden
        } else {
            ScrollbarVisibility::Scrolling
        })
        .fade_edges(rgb(surface::SIDEBAR), EDGE_FADE)
        .flex_none()
        .w(sidebar_width(compact))
        .h_full()
        .p(ROOT_PADDING)
        .when(compact, |d| d.px(compact_padding()))
        .flex()
        .flex_col()
        .gap(ITEM_GAP)
        .bg(rgb(surface::SIDEBAR))
        .text_sm()
        .text_color(rgb(text::SECONDARY))
        .children(buttons)
}

/// A button with a label and, at its left, a box for an icon (an svg's asset
/// path; the box is empty without one). It fills its parent's width. Its text
/// is white; if it's `muted`, only while hovered, selected or under the
/// cursor. The icon and its box are tinted with `color`; without one, its
/// accent while selected and its list has the keys, or else the label's color.
pub fn nav_button(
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
        accent: ACCENT,
        muted: false,
        compact: false,
        tooltip_opacity: 1.,
        editor: None,
        pending: false,
        added_at: None,
        on_click: None,
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct NavButton {
    id: ElementId,
    icon: Option<SharedString>,
    color: Option<u32>,
    label: SharedString,
    selected: bool,
    cursor: bool,
    focused: bool,
    accent: u32,
    muted: bool,
    compact: bool,
    tooltip_opacity: f32,
    editor: Option<AnyElement>,
    pending: bool,
    added_at: Option<Instant>,
    on_click: Option<ClickHandler>,
}

impl NavButton {
    /// The open item: it looks like a selection in the task list.
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Outlined, like the task list's cursor.
    pub fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }

    /// Whether its list has the keys. If not, a selection is muted, as the
    /// task list's is behind the command input.
    fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// The color of its cursor, and of its selection while its list has the
    /// keys; `ACCENT` by default.
    fn accent(mut self, accent: u32) -> Self {
        self.accent = accent;
        self
    }

    /// Its text, and its icon if it has no color, are Muted rather than white
    /// until it's hovered, selected or under the cursor.
    fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// Only the icon, without the label.
    fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Of the label's tooltip, when it's compact.
    fn tooltip_opacity(mut self, opacity: f32) -> Self {
        self.tooltip_opacity = opacity;
        self
    }

    /// Shows `editor` in place of the label, in a box like the task list's
    /// editor. A compact button floats out over the view at full width.
    fn editor(mut self, editor: Option<AnyElement>) -> Self {
        self.editor = editor;
        self
    }

    /// An item not added yet: drawn with New mode's color, and a pulsing
    /// square in place of its icon.
    fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// When its item was added: it flashes for a moment after.
    fn added_at(mut self, added_at: Option<Instant>) -> Self {
        self.added_at = added_at;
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

impl RenderOnce for NavButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // A hover style can't color the label: text takes its color when
        // it's laid out, before the pointer is checked. So the hover is kept
        // here, and the label colored by it on the next render.
        let hovered = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        let text_color = if !self.muted || self.selected || self.cursor || *hovered.read(cx) {
            text::STRONG
        } else {
            text::MUTED
        };
        let color = match self.color {
            Some(color) => color,
            None if self.selected && self.focused => self.accent,
            None => text_color,
        };
        let tooltip_id = ElementId::NamedChild(Box::new(self.id.clone()), "tooltip".into());
        let label = self.label.clone();
        let editing = self.editor.is_some();
        let compact_layout = self.compact && !editing;
        // Not while editing: a compact button's editor is positioned itself.
        let flash = flash(self.added_at, window).filter(|_| !editing);
        let button = div()
            .id(self.id)
            .flex()
            .items_center()
            .gap(px(12.))
            .p(PADDING)
            .map(|d| {
                if compact_layout {
                    d.justify_center()
                } else {
                    d.pr(px(16.))
                }
            })
            .rounded_xl()
            // Always there, so the selected border doesn't shift the layout.
            .border(BORDER_WIDTH)
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(text_color))
            // Already where it leads: nothing to click.
            .when(!self.selected && !editing, |d| d.cursor_pointer())
            // Clicks while editing are for the editor.
            .when_some(self.on_click.filter(|_| !editing), |d, handler| {
                d.on_click(move |event, window, cx| handler(event, window, cx))
            })
            // Keep focus in the editor when clicking around it.
            .when(editing, |d| {
                d.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            })
            .on_hover(move |is_hovered, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = *is_hovered;
                    cx.notify();
                });
            })
            .border_color(if self.pending {
                rgb(NEW_MODE).into()
            } else if self.cursor {
                rgb(self.accent).into()
            } else if editing {
                rgb(ACCENT).into()
            } else if self.selected && !self.focused {
                rgb(surface::BORDER_MUTED).into()
            } else {
                transparent_black()
            })
            .map(|d| {
                if editing {
                    d.bg(rgb(surface::SUNKEN))
                } else if self.selected {
                    d.bg(rgba(if self.focused {
                        self.accent << 8 | selection::BG & 0xff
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
                    })
                    .when(self.pending, |d| d.child(pending_square(ICON_SIZE))),
            )
            .map(|d| match self.editor {
                Some(editor) => d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(text::PRIMARY))
                        .child(editor),
                ),
                None => d.when(!self.compact, |d| d.child(self.label)),
            })
            // Last, so it's over the button's background and text alike.
            .when_some(flash, |d, flash| d.relative().child(flash.rounded_xl()));

        if self.compact && editing {
            // The compact button's place stays, empty, under it.
            div()
                .relative()
                .flex_none()
                .h(compact_button_size())
                .child(deferred(
                    button
                        .absolute()
                        .top_0()
                        .left_0()
                        .w(SIDEBAR_WIDTH - ROOT_PADDING * 2.)
                        .shadow_lg(),
                ))
                .into_any_element()
        } else if self.compact {
            // Compact hides the label, so it's shown on hover instead, and all
            // together in Switch mode.
            let tooltip = Tooltip::new(tooltip_id, label)
                .direction(TooltipDirection::Right)
                .arrow(false)
                .opacity(self.tooltip_opacity)
                .open(self.focused);
            let tooltip = if self.cursor {
                tooltip.color(self.accent)
            } else {
                tooltip
            };
            tooltip.child(button).into_any_element()
        } else {
            button.into_any_element()
        }
    }
}
