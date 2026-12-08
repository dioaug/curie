#![allow(dead_code, reason = "reusable component")]

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, svg,
};

use super::button::{ButtonBase, ButtonCommon};

/// A square button showing only an icon, colored to match its variant.
#[derive(IntoElement)]
pub struct IconButton {
    base: ButtonBase,
    /// The svg's asset path.
    icon: SharedString,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: impl Into<SharedString>) -> Self {
        Self {
            base: ButtonBase::new(id),
            icon: icon.into(),
        }
    }
}

impl ButtonCommon for IconButton {
    fn base(&mut self) -> &mut ButtonBase {
        &mut self.base
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let metrics = self.base.size().metrics();
        // svgs don't inherit the text color.
        let color = self.base.text_color();
        self.base.render().w(metrics.height).child(
            svg()
                .path(self.icon)
                .size(metrics.icon_size)
                .text_color(color),
        )
    }
}
