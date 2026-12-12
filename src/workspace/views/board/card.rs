use gpui::{
    Div, Entity, FontWeight, Hsla, IntoElement, ParentElement, Pixels, Styled, div,
    prelude::FluentBuilder, px, relative, rgb, rgba, transparent_black,
};

use crate::components::text_input::TextInput;
use crate::model::board::{Card, Priority};
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{ACCENT, NEW_MODE, priority, surface, text};

/// Around each field's text, inside the box's border.
const FIELD_PADDING_X: Pixels = px(8.);
const TITLE_PADDING_Y: Pixels = px(1.);
const DESCRIPTION_PADDING_Y: Pixels = px(2.);

/// The text inputs that take the place of a card's title and description
/// while it's edited.
pub struct CardEditors<'a> {
    pub title: &'a Entity<TextInput>,
    pub description: &'a Entity<TextInput>,
    /// Otherwise the title's has the keys.
    pub description_focused: bool,
}

/// A card on the board: its priority, title, description and progress. The
/// caller sets its border's color, for the cursor. With `editors`, they stand
/// in for the title and description, in the same text style, each in a box
/// like the task editor's row; the description's is there even when it has
/// none, to add one.
pub fn card(card: &Card, editors: Option<CardEditors>) -> Div {
    let focus = editors.as_ref().map(|editors| {
        if editors.description_focused {
            Focus::Description
        } else {
            Focus::Title
        }
    });
    let (title, description_text) = match editors {
        Some(editors) => (
            editors.title.clone().into_any_element(),
            Some(editors.description.clone().into_any_element()),
        ),
        None => (
            card.title.clone().into_any_element(),
            card.description.clone().map(IntoElement::into_any_element),
        ),
    };
    frame()
        .border_color(transparent_black())
        // Translucent white, as a ghost button's: it lightens its column,
        // whatever its color, by the same amount. 6%, as one pressed.
        .bg(rgba(0xffffff0f))
        .when_some(card.priority, |d, level| {
            d.child(div().flex().child(priority_badge(level)))
        })
        .child(fields(title, description_text, focus))
        .child(progress(card.progress()))
}

/// A card not added yet, as the sidebar's: in New mode's color, on the
/// sunken background. Its title and description are typed where they'll
/// show, without the boxes Edit mode puts them in, as a new card has them.
pub fn new_card(title: &Entity<TextInput>, description: &Entity<TextInput>) -> Div {
    frame()
        .border_color(rgb(NEW_MODE))
        .bg(rgb(surface::SUNKEN))
        .child(fields(title.clone(), Some(description.clone()), None))
        .child(progress(0.))
}

fn frame() -> Div {
    div()
        .p_5()
        .rounded_lg()
        // Always there, so the cursor's doesn't shift the layout.
        .border(BORDER_WIDTH)
        .flex()
        .flex_col()
        .gap_3()
}

/// Which field being edited has the keys.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Title,
    Description,
}

/// The title and description, each in a box glued to the other's: the
/// focused one's border in the accent, the other's in the usual color. The
/// edge between them is the focused one's, so it's in the accent too. Without
/// `focus` the boxes are there unseen, so editing shifts nothing; they're
/// pulled out by their padding and border, so the text lines up with the
/// card's other parts and the boxes don't push them away.
fn fields(
    title: impl IntoElement,
    description_text: Option<impl IntoElement>,
    focus: Option<Focus>,
) -> Div {
    let editing = focus.is_some();
    let has_description = description_text.is_some();
    let border = |field: Focus| -> Hsla {
        match focus {
            Some(focused) if focused == field => rgb(ACCENT).into(),
            Some(_) => rgb(surface::BORDER).into(),
            None => transparent_black(),
        }
    };
    let field = |padding_y: Pixels, which: Focus| {
        div()
            .mx(-(FIELD_PADDING_X + BORDER_WIDTH))
            .px(FIELD_PADDING_X)
            .py(padding_y)
            .border(BORDER_WIDTH)
            .border_color(border(which))
            .when(editing, |d| d.bg(rgb(surface::SUNKEN)))
    };
    let bottom_padding = if has_description {
        DESCRIPTION_PADDING_Y
    } else {
        TITLE_PADDING_Y
    };
    div()
        .flex()
        .flex_col()
        .mt(-(TITLE_PADDING_Y + BORDER_WIDTH))
        .mb(-(bottom_padding + BORDER_WIDTH))
        .child(
            field(TITLE_PADDING_Y, Focus::Title)
                .map(|d| {
                    if has_description {
                        d.border_b_0().rounded_t_lg()
                    } else {
                        d.rounded_lg()
                    }
                })
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(text::STRONG))
                .child(title),
        )
        .children(description_text.map(|text| {
            div()
                // The edge between the boxes, as wide as both.
                .child(
                    div()
                        .mx(-(FIELD_PADDING_X + BORDER_WIDTH))
                        .h(BORDER_WIDTH)
                        .when(editing, |d| d.bg(rgb(ACCENT))),
                )
                .child(
                    field(DESCRIPTION_PADDING_Y, Focus::Description)
                        .border_t_0()
                        .rounded_b_lg()
                        .child(description(text)),
                )
        }))
}

pub fn description(content: impl IntoElement) -> Div {
    div()
        .text_sm()
        .text_color(rgb(text::SECONDARY))
        .child(content)
}

pub fn priority_badge(level: Priority) -> Div {
    let (label, color) = match level {
        Priority::Low => ("Low", priority::LOW),
        Priority::Medium => ("Medium", priority::MEDIUM),
        Priority::High => ("High", priority::HIGH),
    };
    div()
        .px_1p5()
        .rounded_md()
        // Its color at 15%.
        .bg(rgba(color << 8 | 0x26))
        .text_color(rgb(color))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

/// `done`, 0 to 1, as a bar and a percentage.
fn progress(done: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .text_xs()
        .text_color(rgb(text::SECONDARY))
        .child(
            div()
                .flex()
                .justify_between()
                .child("Progress")
                .child(format!("{}%", (done * 100.).round())),
        )
        .child(
            div()
                .h_1p5()
                .rounded_full()
                // White at 8%.
                .bg(rgba(0xffffff14))
                .child(
                    div()
                        .h_full()
                        .w(relative(done))
                        .rounded_full()
                        .bg(rgb(ACCENT)),
                ),
        )
}
