use gpui::{
    App, Context, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Window, div, rgb,
};

use crate::layout::main_content::{
    CONTENT_MAX_WIDTH, ROOT_PADDING, in_column, main_content, main_content_footer,
    main_content_header, main_content_wrapper,
};
use crate::layout::mode_badge::mode_badge;
use crate::mode::{Mode, WorkspaceMode};
use crate::theme::colors::text;

/// A placeholder until the kanban board is built.
pub struct BoardView {
    focus_handle: FocusHandle,
    /// Its sidebar entry's, which the workspace keeps.
    title: SharedString,
    workspace_mode: Option<WorkspaceMode>,
}

impl BoardView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            title: SharedString::default(),
            workspace_mode: None,
        }
    }

    pub fn set_title(&mut self, title: SharedString, cx: &mut Context<Self>) {
        self.title = title;
        cx.notify();
    }

    pub fn set_workspace_mode(&mut self, mode: Option<WorkspaceMode>, cx: &mut Context<Self>) {
        self.workspace_mode = mode;
        cx.notify();
    }
}

impl Focusable for BoardView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for BoardView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .text_xl()
            .font_weight(FontWeight::BOLD)
            .px_2()
            .child(self.title.clone());
        let hint = div()
            .px_2()
            .py_1()
            .text_color(rgb(text::MUTED))
            .child("Nothing here yet.");

        main_content_wrapper()
            .key_context("Board")
            .track_focus(&self.focus_handle)
            .child(main_content_header(header, CONTENT_MAX_WIDTH))
            .child(main_content(
                div()
                    .flex_1()
                    .px(ROOT_PADDING)
                    .py_3()
                    .child(in_column(hint)),
            ))
            .child(main_content_footer(
                div()
                    .flex()
                    .child(mode_badge(Mode::Normal, self.workspace_mode)),
                None,
            ))
    }
}
