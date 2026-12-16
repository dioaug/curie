use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement, Pixels, RenderOnce, Styled,
    Window, div, px, rgb,
};

use super::mode_badge::mode_badge;
use crate::mode::{Mode, WorkspaceMode};
use crate::theme::colors::{UNSAVED, text};

const HEIGHT: Pixels = px(50.);
const PADDING: Pixels = px(24.);

/// The command input's height, while it's on one line.
pub const COMMAND_HEIGHT: Pixels = px(38.);
const COMMAND_WIDTH: Pixels = px(480.);
/// Squeezed no further: it pushes the tabs out instead.
const COMMAND_MIN_WIDTH: Pixels = px(320.);

/// Under a view: the mode at the left, or in Command mode the command input in
/// its place, and the view's tabs at the right, after a mark that the project
/// is unsaved.
#[derive(IntoElement)]
pub struct Footer {
    mode: Mode,
    workspace_mode: Option<WorkspaceMode>,
    command: Option<AnyElement>,
    unsaved: bool,
    tabs: Option<AnyElement>,
}

impl Footer {
    pub fn new(mode: Mode, workspace_mode: Option<WorkspaceMode>) -> Self {
        Self {
            mode,
            workspace_mode,
            command: None,
            unsaved: false,
            tabs: None,
        }
    }

    /// Placed absolutely, at the bottom of the space it's given, so it can
    /// grow up over the view.
    pub fn command(mut self, command: impl IntoElement) -> Self {
        self.command = Some(command.into_any_element());
        self
    }

    pub fn unsaved(mut self, unsaved: bool) -> Self {
        self.unsaved = unsaved;
        self
    }

    pub fn tabs(mut self, tabs: impl IntoElement) -> Self {
        self.tabs = Some(tabs.into_any_element());
        self
    }
}

impl RenderOnce for Footer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .h(HEIGHT)
            .flex_none()
            .px(PADDING)
            .flex()
            .items_center()
            .gap_3()
            // As wide as it can be, rather than an auto margin on the tabs:
            // with a gap too, that's laid out short of the end.
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .child(match self.command {
                        Some(command) => div()
                            .relative()
                            .flex_1()
                            .min_w(COMMAND_MIN_WIDTH)
                            .max_w(COMMAND_WIDTH)
                            .h(COMMAND_HEIGHT)
                            .child(command),
                        None => mode_badge(self.mode, self.workspace_mode).flex_none(),
                    }),
            )
            .children(self.unsaved.then(unsaved_mark))
            .children(self.tabs.map(|tabs| div().flex_none().child(tabs)))
    }
}

fn unsaved_mark() -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .child(div().size(px(6.)).rounded_full().bg(rgb(UNSAVED)))
        .child(
            div()
                // The font sits high in its line, as in the tabs.
                .pt(px(2.))
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(text::SECONDARY))
                .child("Unsaved"),
        )
}
