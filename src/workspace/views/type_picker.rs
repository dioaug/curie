use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, Pixels, Window, actions, div,
    prelude::*, px, rgb,
};

use crate::actions::{MoveDown, MoveToBottom, MoveToTop, MoveUp};
use crate::assets::PLACEHOLDER_ICON;
use crate::components::dialogs;
use crate::layout::main_content::{
    FOOTER_PADDING, ROOT_PADDING, faded_in_switch_mode, main_content, main_content_footer,
    main_content_header, main_content_wrapper,
};
use crate::layout::mode_badge::mode_badge;
use crate::layout::sidebar::nav_button;
use crate::mode::{Mode, WorkspaceMode};
use crate::theme::colors::text;

actions!(
    type_picker,
    [
        /// Picks the view type under the cursor.
        PickType,
    ]
);

const LIST_WIDTH: Pixels = px(440.);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewType {
    Tasks,
    Board,
}

impl ViewType {
    const ALL: [ViewType; 2] = [ViewType::Tasks, ViewType::Board];

    fn label(self) -> &'static str {
        match self {
            ViewType::Tasks => "Task list",
            ViewType::Board => "Board",
        }
    }
}

pub struct Picked(pub ViewType);

/// A new entry's view, until a type is picked: the workspace then replaces
/// it with a view of that type.
pub struct TypePicker {
    focus_handle: FocusHandle,
    cursor: usize,
    workspace_mode: Option<WorkspaceMode>,
}

impl EventEmitter<Picked> for TypePicker {}

impl TypePicker {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            cursor: 0,
            workspace_mode: None,
        }
    }

    pub fn set_workspace_mode(&mut self, mode: Option<WorkspaceMode>, cx: &mut Context<Self>) {
        self.workspace_mode = mode;
        cx.notify();
    }

    fn move_cursor(&mut self, to: usize, cx: &mut Context<Self>) {
        self.cursor = to.min(ViewType::ALL.len() - 1);
        cx.notify();
    }
}

impl Focusable for TypePicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TypePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = dialogs::is_muted(self.workspace_mode, None, cx);
        let buttons = ViewType::ALL.into_iter().enumerate().map(|(i, view_type)| {
            nav_button(
                ("view-type", i),
                Some(PLACEHOLDER_ICON.into()),
                None,
                view_type.label(),
            )
            .cursor(!muted && i == self.cursor)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Picked(view_type))))
        });
        let header = div()
            .flex()
            .justify_center()
            .text_base()
            .font_weight(FontWeight::BOLD)
            .child("Select the view type");
        let footer = div()
            .px(FOOTER_PADDING - ROOT_PADDING)
            .flex()
            .items_center()
            .child(mode_badge(Mode::Normal, self.workspace_mode));

        main_content_wrapper()
            .key_context("TypePicker")
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|this, _: &MoveDown, _, cx| this.move_cursor(this.cursor + 1, cx)),
            )
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_cursor(this.cursor.saturating_sub(1), cx)
            }))
            .on_action(cx.listener(|this, _: &MoveToTop, _, cx| this.move_cursor(0, cx)))
            .on_action(
                cx.listener(|this, _: &MoveToBottom, _, cx| this.move_cursor(usize::MAX, cx)),
            )
            .on_action(
                cx.listener(|this, _: &PickType, _, cx| {
                    cx.emit(Picked(ViewType::ALL[this.cursor]))
                }),
            )
            .child(faded_in_switch_mode(
                main_content_header(header, None),
                self.workspace_mode,
            ))
            .child(faded_in_switch_mode(
                main_content(
                    div().flex_1().flex().justify_center().py_3().child(
                        div()
                            .w(LIST_WIDTH)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .text_sm()
                            .text_color(rgb(text::SECONDARY))
                            .children(buttons),
                    ),
                ),
                self.workspace_mode,
            ))
            .child(main_content_footer(footer, None))
    }
}
