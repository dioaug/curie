use std::time::Duration;

use gpui::{
    Animation, AnimationExt, ElementId, IntoElement, Pixels, Styled, Transformation, percentage,
    rgb, svg,
};

use crate::assets::SPINNER_ICON;

const TURN_DURATION: Duration = Duration::from_millis(800);

/// Something is being done, for as long as it's shown.
pub fn spinner(id: impl Into<ElementId>, size: Pixels, color: u32) -> impl IntoElement {
    svg()
        .flex_none()
        .path(SPINNER_ICON)
        .size(size)
        .text_color(rgb(color))
        .with_animation(
            id,
            Animation::new(TURN_DURATION).repeat(),
            |icon, turn| icon.with_transformation(Transformation::rotate(percentage(turn))),
        )
}
