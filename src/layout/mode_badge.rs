use gpui::{Div, FontWeight, ParentElement, Styled, div, px, rgb};

use crate::mode::{Mode, WorkspaceMode};

/// Shows the workspace's mode while it has one, otherwise the view's.
pub fn mode_badge(mode: Mode, workspace_mode: Option<WorkspaceMode>) -> Div {
    let (label, color, text_color) = match workspace_mode {
        Some(mode) => (mode.label(), mode.color(), mode.text_color()),
        None => (mode.label(), mode.color(), mode.text_color()),
    };
    div()
        .px_2()
        .h_6()
        .flex()
        .items_center()
        .justify_center()
        .pt(px(2.))
        .rounded_md()
        .bg(rgb(color))
        .text_color(rgb(text_color))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .child(label)
}
