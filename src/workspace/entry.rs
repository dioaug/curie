use std::time::Instant;

use gpui::{AnyView, App, Entity, FocusHandle, Focusable, SharedString};

use super::views::board::BoardView;
use super::views::task_list::TaskListView;
use super::views::type_picker::TypePicker;
use crate::components::confirm_dialog::deletion_description;
use crate::layout::footer::Footer;
use crate::mode::WorkspaceMode;
use crate::project::file::Content;

/// One of the sidebar's items. Its title, icon and color are the user's to
/// pick, so they belong to it rather than to its kind of view.
pub struct Entry {
    pub id: u64,
    pub title: SharedString,
    /// An svg's asset path.
    pub icon: SharedString,
    pub color: Option<u32>,
    pub view: EntryView,
    /// When the user added it, for its flash; `None` for one restored from
    /// the project.
    pub added_at: Option<Instant>,
}

pub enum EntryView {
    /// Not given a type yet.
    None(Entity<TypePicker>),
    Tasks(Entity<TaskListView>),
    Board(Entity<BoardView>),
}

impl EntryView {
    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            EntryView::None(view) => view.focus_handle(cx),
            EntryView::Tasks(view) => view.focus_handle(cx),
            EntryView::Board(view) => view.focus_handle(cx),
        }
    }

    pub fn set_title(&self, title: SharedString, cx: &mut App) {
        match self {
            // It shows what it asks rather than the entry's title.
            EntryView::None(_) => {}
            EntryView::Tasks(view) => view.update(cx, |view, cx| view.set_title(title, cx)),
            EntryView::Board(view) => view.update(cx, |view, cx| view.set_title(title, cx)),
        }
    }

    pub fn set_workspace_mode(&self, mode: Option<WorkspaceMode>, cx: &mut App) {
        match self {
            EntryView::None(view) => view.update(cx, |view, cx| view.set_workspace_mode(mode, cx)),
            EntryView::Tasks(view) => view.update(cx, |view, cx| view.set_workspace_mode(mode, cx)),
            EntryView::Board(view) => view.update(cx, |view, cx| view.set_workspace_mode(mode, cx)),
        }
    }

    /// What's saved of it. What's being typed isn't, till its edit ends.
    pub fn content(&self, cx: &App) -> Content {
        match self {
            EntryView::None(_) => Content::None {},
            EntryView::Tasks(view) => Content::Tasks {
                tasks: view.read(cx).tasks().clone(),
            },
            EntryView::Board(view) => Content::Board(view.read(cx).board().clone()),
        }
    }

    /// For before its entry is deleted, which what's in it goes with.
    pub fn deletion_description(&self, cx: &App) -> String {
        match self {
            EntryView::None(_) => deletion_description(&[]),
            EntryView::Tasks(view) => {
                deletion_description(&[(view.read(cx).tasks().len(), "task")])
            }
            EntryView::Board(view) => {
                let columns = &view.read(cx).board().columns;
                let cards = columns.iter().map(|column| column.cards.len()).sum();
                deletion_description(&[(columns.len(), "column"), (cards, "card")])
            }
        }
    }

    /// Keeps what's being typed, as if its edit ended.
    pub fn stop_typing(&self, cx: &mut App) {
        match self {
            EntryView::None(_) => {}
            EntryView::Tasks(view) => view.update(cx, |view, cx| view.stop_typing(cx)),
            EntryView::Board(view) => view.update(cx, |view, cx| view.stop_typing(cx)),
        }
    }

    /// To be shown under it.
    pub fn footer(&self, cx: &mut App) -> Footer {
        match self {
            EntryView::None(view) => view.read(cx).footer(),
            EntryView::Tasks(view) => view.update(cx, |view, cx| view.footer(cx)),
            EntryView::Board(view) => view.update(cx, |view, cx| view.footer(cx)),
        }
    }

    pub fn to_any_view(&self) -> AnyView {
        match self {
            EntryView::None(view) => view.clone().into(),
            EntryView::Tasks(view) => view.clone().into(),
            EntryView::Board(view) => view.clone().into(),
        }
    }
}
