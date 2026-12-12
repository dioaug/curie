use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Div, ElementId, Entity, FontWeight, IntoElement,
    ParentElement, Styled, div, ease_out_quint, prelude::FluentBuilder, relative, rgb, rgba,
    transparent_black,
};

use crate::components::text_input::TextInput;
use crate::model::board::{Card, Priority};
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{ACCENT, NEW_MODE, priority, surface, text};

/// The text inputs that take the place of a card's title and description
/// while it's edited.
pub struct CardEditors<'a> {
    pub title: &'a Entity<TextInput>,
    pub description: &'a Entity<TextInput>,
}

/// How long a progress bar takes to slide to a new value.
const PROGRESS_SLIDE_DURATION: Duration = Duration::from_millis(400);

/// How long a progress bar waits before it moves: time to undo what changed
/// it, as a task ticked or unticked by mistake, without the bar moving.
const PROGRESS_DELAY: Duration = Duration::from_millis(500);

/// A card's progress bar sliding from `from` to its progress, after
/// `PROGRESS_DELAY`.
#[derive(Clone, Copy)]
pub struct ProgressSlide {
    pub from: f32,
    /// New for each slide, so a slide begun during another starts over.
    pub id: usize,
}

impl ProgressSlide {
    pub fn duration(&self) -> Duration {
        PROGRESS_DELAY + PROGRESS_SLIDE_DURATION
    }

    /// How far the bar has gone from `from`, 0 to 1, `elapsed` after the
    /// slide began.
    pub fn eased(&self, elapsed: Duration) -> f32 {
        let sliding = elapsed.saturating_sub(PROGRESS_DELAY).as_secs_f32();
        ease_out_quint()((sliding / PROGRESS_SLIDE_DURATION.as_secs_f32()).min(1.))
    }
}

/// A card on the board: its priority, title, description and progress. The
/// caller sets its border's color, for the cursor. With `editors`, they stand
/// in for the title and description, in the same text style, on the sunken
/// background, as a new card's; the description's is there even when it has
/// none, to add one. With `slide`, the bar slides to its progress.
pub fn card(card: &Card, editors: Option<CardEditors>, slide: Option<ProgressSlide>) -> Div {
    let editing = editors.is_some();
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
        .map(|d| {
            if editing {
                d.bg(rgb(surface::SUNKEN))
            } else {
                // Translucent white, as a ghost button's: it lightens its
                // column, whatever its color, by the same amount. 6%, as one
                // pressed.
                d.bg(rgba(0xffffff0f))
            }
        })
        .when_some(card.priority, |d, level| {
            d.child(div().flex().child(priority_badge(level)))
        })
        .child(fields(title, description_text))
        .child(progress(card.progress(), slide))
}

/// A card not added yet, as the sidebar's: in New mode's color, on the
/// sunken background. Its title and description are typed where they'll
/// show.
pub fn new_card(title: &Entity<TextInput>, description: &Entity<TextInput>) -> Div {
    frame()
        .border_color(rgb(NEW_MODE))
        .bg(rgb(surface::SUNKEN))
        .child(fields(title.clone(), Some(description.clone())))
        .child(progress(0., None))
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

fn fields(title: impl IntoElement, description_text: Option<impl IntoElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(text::STRONG))
                .child(title),
        )
        .children(description_text.map(description))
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

/// `done`, 0 to 1, as a bar and a percentage; with `slide`, both on their
/// way to it.
fn progress(done: f32, slide: Option<ProgressSlide>) -> AnyElement {
    let Some(slide) = slide else {
        return progress_at(done).into_any_element();
    };
    let duration = slide.duration();
    div()
        .with_animation(
            ElementId::NamedInteger("progress-slide".into(), slide.id as u64),
            Animation::new(duration).with_easing(move |t| slide.eased(duration.mul_f32(t))),
            move |d, t| d.child(progress_at(slide.from + (done - slide.from) * t)),
        )
        .into_any_element()
}

fn progress_at(done: f32) -> Div {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_holds_still_for_its_delay_then_gets_there() {
        let slide = ProgressSlide { from: 1., id: 0 };
        assert_eq!(slide.eased(Duration::ZERO), 0.);
        assert_eq!(slide.eased(PROGRESS_DELAY), 0.);
        assert!(slide.eased(PROGRESS_DELAY + PROGRESS_SLIDE_DURATION / 2) > 0.);
        assert_eq!(slide.eased(slide.duration()), 1.);
        assert_eq!(slide.eased(slide.duration() * 2), 1.);
    }
}
