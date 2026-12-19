mod closing;
mod command_list;
pub mod command_palette;
mod entry;
mod file_picker;
mod opening;
mod saving;
mod saving_as;
pub mod views;

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Axis, Context, DismissEvent, Div, Entity, EntityId, FocusHandle, Focusable, KeyContext,
    ManagedView, MouseButton, ScrollHandle, SharedString, Subscription, Task, Window, actions,
    prelude::*,
};

use crate::actions::{
    Cancel, Delete, Edit, EditAtStart, MoveDown, MoveToBottom, MoveToTop, MoveUp, NewAbove,
    NewBelow,
};
use crate::assets::{PLACEHOLDER_ICON, entry_icon_path};
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::dialogs::{self, Closed, Dialogs};
use crate::components::notice::{Notice, Notices};
use crate::components::scroll_area::{new_item_bounds, reveal};
use crate::components::text_input::{Edited, Submit, TextInput};
use crate::layout::app_wrapper::{app_body, app_wrapper, view_area};
use crate::layout::sidebar::{ITEM_GAP, SidebarCursor, SidebarItem, sidebar};
use crate::layout::title_bar::{self, title_bar};
use crate::layout::window_frame::window_frame;
use crate::mode::WorkspaceMode;
use crate::model::board::Board;
use crate::model::command::{Run, catalog};
use crate::model::task::Tasks;
use crate::project::Opened;
use crate::project::file::{Content, ProjectInfo, SavedEntry};
use crate::project::state;
use crate::project::store::{Saver, to_bytes};
pub use closing::{can_close, close_window};
use command_palette::{CommandPalette, RunCommand};
use entry::{Entry, EntryView};
pub use opening::window_title;
use saving::SaveState;
use views::board::card_dialog::CardDialog;
use views::board::{BoardView, ConfirmDelete, ShowCard};
use views::task_list::TaskListView;
use views::type_picker::{Picked, TypePicker, ViewType};

actions!(
    workspace,
    [
        ToggleSwitchMode,
        CommandMode,
        /// Opens the sidebar's item under the Switch mode cursor.
        OpenEntry,
        /// Moves the entry under the Switch mode cursor past its neighbour.
        MoveEntryDown,
        MoveEntryUp,
    ]
);

pub struct Workspace {
    /// Has the keys in Switch mode.
    focus_handle: FocusHandle,
    command_palette: Entity<CommandPalette>,
    /// Edits a sidebar item's title, in place, or a new one's.
    title_editor: Entity<TextInput>,
    /// The entry whose title is edited, in Edit mode; in New mode, where the
    /// new one goes.
    editing: usize,
    /// Where Edit and New mode go back to: Switch mode, if they began there.
    after_edit: Option<WorkspaceMode>,
    /// The next new entry's id.
    next_id: u64,
    mode: Option<WorkspaceMode>,
    sidebar_selected: usize,
    sidebar_cursor: usize,
    sidebar_compact: bool,
    sidebar_scroll: ScrollHandle,
    /// When the keys last moved through the sidebar, to show its scrollbar.
    sidebar_moved_at: Option<Instant>,
    entries: Vec<Entry>,
    /// Over everything.
    dialogs: Entity<Dialogs>,
    /// The last to ask before closing the window, so closing it again doesn't
    /// open another over it.
    close_dialog: Option<EntityId>,
    notices: Entity<Notices>,
    /// Kept as it was given, but for `modified_at`, which follows the saves.
    project: ProjectInfo,
    /// `None` till the user saves the project to a file: it's nowhere else.
    saver: Option<Arc<Saver>>,
    /// What was last written, or opened, to tell whether there's anything new to save.
    last_written: Option<Vec<u8>>,
    save_state: SaveState,
    /// How many saves have been made: each save's number.
    saves: u64,
    /// The save waiting for changes to stop; dropping it cancels it.
    pending_save: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(opened: Opened, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Opened {
            file,
            saver,
            error,
        } = opened;
        let focus_handle = cx.focus_handle();
        let command_palette = cx.new(|cx| CommandPalette::new(catalog(), window, cx));
        let command_focus = command_palette.focus_handle(cx);
        let dialogs = cx.new(Dialogs::new);
        let title_editor = cx.new(|cx| TextInput::new("Title", cx).plain());
        let title_focus = title_editor.focus_handle(cx);
        let _subscriptions = vec![
            cx.subscribe_in(
                &command_palette,
                window,
                |this, _, command: &RunCommand, window, cx| {
                    this.set_mode(None, window, cx);
                    match command.run {
                        Run::NewProject => this.replace_or_ask(Opened::new(), window, cx),
                        Run::OpenProject => this.pick_project(window, cx),
                        Run::SaveProjectAs => this.pick_save_path(window, cx),
                        Run::CompactSidebar => {
                            let compact =
                                command.value("enabled").is_some_and(|value| value == "true");
                            this.set_sidebar_compact(compact, cx);
                        }
                    }
                },
            ),
            cx.subscribe_in(&command_palette, window, |this, _, _: &DismissEvent, window, cx| {
                this.set_mode(None, window, cx)
            }),
            cx.subscribe_in(&dialogs, window, |this, _, _: &Closed, window, cx| {
                this.dialog_closed(window, cx)
            }),
            cx.subscribe_in(&title_editor, window, |this, _, _: &Submit, window, cx| {
                this.finish_title(window, cx);
            }),
            // It may have been scrolled out of view.
            cx.subscribe(&title_editor, |this, _, _: &Edited, cx| {
                if this.typing_title() {
                    this.reveal_sidebar_item(this.editing);
                    cx.notify();
                }
            }),
            // However the keys leave (Esc, Enter, a click elsewhere), the mode
            // that had them ends; but not when the window is deactivated,
            // which gpui reports as a blur too: the keys come back to it.
            cx.on_focus_out(&command_focus, window, |this, _, window, cx| {
                if window.is_window_active() && this.mode == Some(WorkspaceMode::Command) {
                    this.mode_ended(cx);
                }
            }),
            cx.on_blur(&title_focus, window, |this, window, cx| {
                if window.is_window_active() && this.typing_title() {
                    let count = this.entries.len();
                    this.save_title(window, cx);
                    this.mode_ended(cx);
                    // The view the click went to is no longer open.
                    if this.entries.len() > count {
                        window.focus(&this.open_view().focus_handle(cx));
                    }
                }
            }),
            // Under a dialog, Switch mode goes on once it's closed.
            cx.on_blur(&focus_handle, window, |this, window, cx| {
                if window.is_window_active()
                    && this.mode == Some(WorkspaceMode::Switch)
                    && !dialogs::is_open(cx)
                {
                    this.mode_ended(cx);
                }
            }),
            // A click outside the view and its inputs (e.g. on the sidebar)
            // lands here: the keys belong to the dialog on top, or without one,
            // outside Switch mode, to the view.
            cx.on_focus(&focus_handle, window, |this, window, cx| {
                if !this.dialogs.read(cx).focus_top(window)
                    && this.mode != Some(WorkspaceMode::Switch)
                {
                    window.focus(&this.open_view().focus_handle(cx));
                }
            }),
            cx.on_app_quit(|this, cx| {
                this.save_before_closing(cx);
                async {}
            }),
        ];
        // Closing the last window releases the workspace before the app
        // quits, so the quit above would find it gone.
        cx.on_release(|this, cx| this.save_before_closing(cx))
            .detach();

        let mut this = Self {
            focus_handle,
            command_palette,
            title_editor,
            editing: 0,
            after_edit: None,
            next_id: file.next_id,
            mode: None,
            sidebar_selected: 0,
            sidebar_cursor: 0,
            sidebar_compact: state::compact_sidebar(),
            sidebar_scroll: ScrollHandle::new(),
            sidebar_moved_at: None,
            entries: Vec::new(),
            dialogs,
            close_dialog: None,
            notices: cx.new(|_| Notices::new()),
            project: file.project,
            saver,
            last_written: None,
            save_state: SaveState::Saved,
            saves: 0,
            pending_save: None,
            _subscriptions,
        };
        for saved in file.entries {
            let entry = this.restore_entry(saved, window, cx);
            this.entries.push(entry);
        }
        // A file edited by hand can leave the ids out of step.
        let past_ids = this.entries.iter().map(|entry| entry.id + 1).max();
        this.next_id = this.next_id.max(past_ids.unwrap_or(0));
        if this.entries.is_empty() {
            this.editing = 0;
            this.add_entry("Untitled".into(), window, cx);
        }
        window.focus(&this.open_view().focus_handle(cx));
        // A new project counts too: there's nothing in it to lose yet.
        this.last_written = Some(to_bytes(&this.snapshot(cx)));
        if let Some(error) = error {
            this.show_notice(Notice::error(error.title).detail(error.detail), cx);
        }
        this
    }

    fn restore_entry(
        &mut self,
        saved: SavedEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entry {
        let title: SharedString = saved.title.into();
        let view = self.make_view(saved.content, window, cx);
        view.set_title(title.clone(), cx);
        Entry {
            id: saved.id,
            title,
            icon: entry_icon_path(&saved.icon).into(),
            color: saved.color,
            view,
            added_at: None,
        }
    }

    fn make_view(
        &mut self,
        content: Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> EntryView {
        match content {
            Content::None {} => {
                let picker = cx.new(TypePicker::new);
                self._subscriptions.push(cx.subscribe_in(
                    &picker,
                    window,
                    |this, picker, &Picked(view_type), window, cx| {
                        this.give_type(picker, view_type, window, cx)
                    },
                ));
                EntryView::None(picker)
            }
            Content::Tasks { tasks } => {
                let tasks = cx.new(|cx| TaskListView::new(tasks, window, cx));
                self._subscriptions.push(cx.observe(&tasks, |this, _, cx| this.save_soon(cx)));
                EntryView::Tasks(tasks)
            }
            Content::Board(board) => {
                let board = cx.new(|cx| BoardView::new(board, window, cx));
                self._subscriptions.push(Self::show_cards(&board, window, cx));
                self._subscriptions.push(Self::confirm_deletes(&board, window, cx));
                self._subscriptions.push(cx.observe(&board, |this, _, cx| this.save_soon(cx)));
                EntryView::Board(board)
            }
        }
    }

    fn show_cards(
        board: &Entity<BoardView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(board, window, |this, board, card: &ShowCard, window, cx| {
            let (board, column, card) = (board.clone(), card.column, card.card);
            let dialog = cx.new(|cx| CardDialog::new(board, column, card, window, cx));
            this.open_dialog(dialog, window, cx);
        })
    }

    fn confirm_deletes(
        board: &Entity<BoardView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(board, window, |this, board, ask: &ConfirmDelete, window, cx| {
            let (title, description) = (ask.title.clone(), ask.description.clone());
            let board = board.clone();
            let delete = move |window: &mut Window, cx: &mut App| {
                board.update(cx, |board, cx| board.delete_selection(window, cx))
            };
            let dialog =
                cx.new(|cx| ConfirmDialog::new(title, description, delete, cx).danger());
            this.open_dialog(dialog, window, cx);
        })
    }

    /// `dialogs::open`, leaving any mode first.
    pub fn open_dialog<V: ManagedView>(
        &mut self,
        view: Entity<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode.is_some() {
            self.set_mode(None, window, cx);
        }
        dialogs::open(view, window, cx);
    }

    pub fn show_notice(&self, notice: Notice, cx: &mut Context<Self>) {
        self.notices.update(cx, |notices, cx| notices.show(notice, cx));
    }

    /// With no dialog left, the keys go back to Switch mode, if it was on
    /// under them, or to the open view.
    fn dialog_closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if dialogs::is_open(cx) {
            return;
        }
        // Confirming may have put another project in this one's place, which
        // has the keys already.
        let shown = window.root::<Self>().flatten();
        if shown.is_none_or(|shown| shown.entity_id() != cx.entity_id()) {
            return;
        }
        match self.mode {
            None => window.focus(&self.open_view().focus_handle(cx)),
            Some(WorkspaceMode::Switch) => window.focus(&self.focus_handle),
            // Their inputs have them.
            Some(WorkspaceMode::Command | WorkspaceMode::Edit | WorkspaceMode::New) => {}
        }
    }

    fn set_mode(
        &mut self,
        mode: Option<WorkspaceMode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Leaving Edit or New mode, by any route, keeps what was typed.
        if self.typing_title() {
            self.save_title(window, cx);
        }
        // Set first: moving focus away from a mode's input calls `mode_ended`.
        self.mode = mode;
        match mode {
            Some(WorkspaceMode::Switch) => window.focus(&self.focus_handle),
            Some(WorkspaceMode::Command) => self
                .command_palette
                .update(cx, |palette, cx| palette.reset(window, cx)),
            Some(WorkspaceMode::Edit | WorkspaceMode::New) => {
                window.focus(&self.title_editor.focus_handle(cx))
            }
            None => window.focus(&self.open_view().focus_handle(cx)),
        }
        self.tell_views(mode, cx);
        cx.notify();
    }

    /// For when the keys have already moved on.
    fn mode_ended(&mut self, cx: &mut Context<Self>) {
        self.mode = None;
        self.tell_views(None, cx);
        cx.notify();
    }

    /// All of them, so one opened later doesn't show a mode that's over.
    fn tell_views(&self, mode: Option<WorkspaceMode>, cx: &mut Context<Self>) {
        for entry in &self.entries {
            entry.view.set_workspace_mode(mode, cx);
        }
    }

    fn open_view(&self) -> &EntryView {
        &self.entries[self.sidebar_selected].view
    }

    /// Edits entry `i`'s title; `select_all` selects it, so typing replaces
    /// it.
    fn edit_entry(
        &mut self,
        i: usize,
        select_all: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.after_edit = self.mode.filter(|&mode| mode == WorkspaceMode::Switch);
        self.editing = i;
        self.sidebar_cursor = i;
        let title = self.entries[i].title.clone();
        self.title_editor.update(cx, |editor, cx| {
            editor.set_text(title, cx);
            if select_all {
                editor.select_all_text(cx);
            }
        });
        self.set_mode(Some(WorkspaceMode::Edit), window, cx);
        self.reveal_sidebar_item(i);
    }

    /// Starts adding an entry below the sidebar's cursor, or above it. It's
    /// added once its title is typed: see `save_title`.
    fn new_entry(&mut self, above: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.after_edit = self.mode.filter(|&mode| mode == WorkspaceMode::Switch);
        self.editing = if above {
            self.sidebar_cursor
        } else {
            self.sidebar_cursor + 1
        };
        self.title_editor.update(cx, |editor, cx| editor.clear(cx));
        self.set_mode(Some(WorkspaceMode::New), window, cx);
        self.reveal_sidebar_item(self.editing);
    }

    fn typing_title(&self) -> bool {
        matches!(self.mode, Some(WorkspaceMode::Edit | WorkspaceMode::New))
    }

    /// Enter and Esc go back to where Edit or New mode began; but a new entry
    /// opens, and takes the keys.
    fn finish_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.entries.len();
        self.save_title(window, cx);
        let mode = if self.entries.len() > count {
            None
        } else {
            self.after_edit
        };
        // Already saved: `set_mode` would save it again.
        self.mode = None;
        self.set_mode(mode, window, cx);
    }

    /// An empty title keeps the old one, or adds nothing.
    fn save_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.title_editor.read(cx).text().trim();
        if title.is_empty() {
            return;
        }
        let title: SharedString = title.to_owned().into();
        if self.mode == Some(WorkspaceMode::New) {
            self.add_entry(title, window, cx);
        } else {
            let entry = &mut self.entries[self.editing];
            entry.title = title.clone();
            entry.view.set_title(title, cx);
        }
        self.save_soon(cx);
    }

    /// A new entry, at `editing`, opened, which asks for its view's type.
    fn add_entry(&mut self, title: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.editing.min(self.entries.len());
        let view = self.make_view(Content::None {}, window, cx);
        self.entries.insert(
            index,
            Entry {
                id: self.next_id,
                title,
                icon: PLACEHOLDER_ICON.into(),
                color: None,
                view,
                added_at: Some(Instant::now()),
            },
        );
        self.next_id += 1;
        self.sidebar_selected = index;
        self.sidebar_cursor = index;
    }

    /// Asks before deleting the entry under the sidebar's cursor. Switch mode
    /// stays on under the dialog, to go on after.
    fn confirm_delete_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entry = &self.entries[self.sidebar_cursor];
        let id = entry.id;
        let title = format!("Delete \"{}\"?", entry.title);
        let description = entry.view.deletion_description(cx);
        // Weak: the workspace holds the dialog, which holds this.
        let this = cx.weak_entity();
        let delete = move |window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.delete_entry(id, window, cx))
                .ok();
        };
        let dialog = cx.new(|cx| ConfirmDialog::new(title, description, delete, cx).danger());
        dialogs::open(dialog, window, cx);
    }

    /// Deleting the open one opens the one that takes its place. There's
    /// always one: deleting the last leaves a new one, as a new project has.
    fn delete_entry(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.entries.iter().position(|entry| entry.id == id) else {
            return;
        };
        self.entries.remove(i);
        if self.entries.is_empty() {
            self.editing = 0;
            self.add_entry("Untitled".into(), window, cx);
            self.tell_views(self.mode, cx);
        } else {
            let last = self.entries.len() - 1;
            if i < self.sidebar_selected {
                self.sidebar_selected -= 1;
            }
            self.sidebar_selected = self.sidebar_selected.min(last);
            self.sidebar_cursor = i.min(last);
        }
        self.save_soon(cx);
        cx.notify();
    }

    /// Replaces `picker`'s entry's view with an empty one of `view_type`.
    fn give_type(
        &mut self,
        picker: &Entity<TypePicker>,
        view_type: ViewType,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(i) = self
            .entries
            .iter()
            .position(|entry| matches!(&entry.view, EntryView::None(view) if view == picker))
        else {
            return;
        };
        let content = match view_type {
            ViewType::Tasks => Content::Tasks {
                tasks: Tasks::default(),
            },
            ViewType::Board => Content::Board(Board::starter()),
        };
        let view = self.make_view(content, window, cx);
        view.set_title(self.entries[i].title.clone(), cx);
        view.set_workspace_mode(self.mode, cx);
        // The picker had the keys: the new view takes them.
        if i == self.sidebar_selected && self.mode.is_none() {
            window.focus(&view.focus_handle(cx));
        }
        self.entries[i].view = view;
        self.save_soon(cx);
        cx.notify();
    }

    /// Opens the sidebar's item `i`, which takes the keys: that ends Switch
    /// mode, its work done.
    fn select_sidebar_item(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_selected = i;
        self.sidebar_cursor = i;
        self.set_mode(None, window, cx);
    }

    fn toggle_switch_mode(
        &mut self,
        _: &ToggleSwitchMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode == Some(WorkspaceMode::Switch) {
            self.set_mode(None, window, cx);
        } else {
            self.sidebar_cursor = self.sidebar_selected;
            self.set_mode(Some(WorkspaceMode::Switch), window, cx);
            self.reveal_sidebar_item(self.sidebar_cursor);
        }
    }

    fn command_mode(&mut self, _: &CommandMode, window: &mut Window, cx: &mut Context<Self>) {
        self.set_mode(Some(WorkspaceMode::Command), window, cx);
    }

    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing_title() {
            self.finish_title(window, cx);
        } else {
            self.set_mode(None, window, cx);
        }
    }

    /// Kept for the next run, and for the next project opened.
    fn set_sidebar_compact(&mut self, compact: bool, cx: &mut Context<Self>) {
        self.sidebar_compact = compact;
        state::remember_compact_sidebar(compact);
        cx.notify();
    }

    fn move_sidebar_cursor(&mut self, to: usize, cx: &mut Context<Self>) {
        self.sidebar_cursor = to.min(self.entries.len() - 1);
        self.reveal_sidebar_item(self.sidebar_cursor);
        self.sidebar_moved_at = Some(Instant::now());
        cx.notify();
    }

    /// Scrolls the sidebar to item `i` clear of its faded ends, as the task
    /// list does. It may be a new one, not laid out yet.
    fn reveal_sidebar_item(&self, i: usize) {
        let scroll = &self.sidebar_scroll;
        let bounds = new_item_bounds(scroll, i, ITEM_GAP, Axis::Vertical);
        reveal(scroll, i, bounds, Axis::Vertical);
    }

    /// The cursor goes with the entry, and so does the selection if it was
    /// the open one.
    fn move_entry(&mut self, down: bool, cx: &mut Context<Self>) {
        let from = self.sidebar_cursor;
        let to = if down {
            from + 1
        } else {
            let Some(to) = from.checked_sub(1) else {
                return;
            };
            to
        };
        if to >= self.entries.len() {
            return;
        }
        self.entries.swap(from, to);
        if self.sidebar_selected == from {
            self.sidebar_selected = to;
        } else if self.sidebar_selected == to {
            self.sidebar_selected = from;
        }
        self.sidebar_cursor = to;
        // The items are all as tall, so it's where its neighbour was.
        self.reveal_sidebar_item(to);
        self.sidebar_moved_at = Some(Instant::now());
        self.save_soon(cx);
        cx.notify();
    }

    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        context.add("Workspace");
        if let Some(mode) = self.mode {
            context.set("mode", mode.context_name());
        }
        context
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_title_bar = title_bar::shown(window);
        let content = app_wrapper(window)
            .key_context(self.key_context())
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::toggle_switch_mode))
            .on_action(cx.listener(Self::command_mode))
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.move_sidebar_cursor(this.sidebar_cursor + 1, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_sidebar_cursor(this.sidebar_cursor.saturating_sub(1), cx)
            }))
            .on_action(cx.listener(|this, _: &MoveToTop, _, cx| this.move_sidebar_cursor(0, cx)))
            .on_action(
                cx.listener(|this, _: &MoveToBottom, _, cx| {
                    this.move_sidebar_cursor(usize::MAX, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &Edit, window, cx| {
                this.edit_entry(this.sidebar_cursor, false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &EditAtStart, window, cx| {
                this.edit_entry(this.sidebar_cursor, false, window, cx);
                this.title_editor
                    .update(cx, |editor, cx| editor.move_to(0, cx));
            }))
            .on_action(
                cx.listener(|this, _: &NewBelow, window, cx| this.new_entry(false, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &NewAbove, window, cx| this.new_entry(true, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &Delete, window, cx| this.confirm_delete_entry(window, cx)),
            )
            .on_action(cx.listener(|this, _: &OpenEntry, window, cx| {
                this.select_sidebar_item(this.sidebar_cursor, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveEntryDown, _, cx| this.move_entry(true, cx)))
            .on_action(cx.listener(|this, _: &MoveEntryUp, _, cx| this.move_entry(false, cx)))
            // Any click leaves Switch mode, but for those under a dialog.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if this.mode == Some(WorkspaceMode::Switch) && !dialogs::is_open(cx) {
                        this.set_mode(None, window, cx);
                    }
                }),
            )
            .when(has_title_bar, |d| {
                // The window's own title, with the app's name, is for the
                // taskbar.
                d.child(title_bar(self.project.name.clone()))
            })
            .child(self.render_body(has_title_bar, cx));
        window_frame(window, content)
    }
}

impl Workspace {
    /// The sidebar and the open view, with what lies over them.
    fn render_body(&self, has_title_bar: bool, cx: &mut Context<Self>) -> Div {
        app_body(has_title_bar)
            .child({
                let editing = (self.mode == Some(WorkspaceMode::Edit)).then_some(self.editing);
                let items = self
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, entry)| SidebarItem {
                        id: ("entry", entry.id).into(),
                        label: entry.title.clone(),
                        icon: entry.icon.clone(),
                        color: entry.color,
                        editor: (editing == Some(i))
                            .then(|| self.title_editor.clone().into_any_element()),
                        added_at: entry.added_at,
                    })
                    .collect();
                let on_select = cx.entity();
                let on_edit = cx.entity();
                sidebar(
                    items,
                    self.sidebar_selected,
                    (self.mode == Some(WorkspaceMode::Switch)).then(|| SidebarCursor {
                        index: self.sidebar_cursor,
                        muted: dialogs::is_open(cx),
                    }),
                    self.sidebar_compact,
                    (self.mode == Some(WorkspaceMode::New))
                        .then(|| (self.editing, self.title_editor.clone().into_any_element())),
                    &self.sidebar_scroll,
                    move |i, window, cx| {
                        on_select.update(cx, |this, cx| this.select_sidebar_item(i, window, cx))
                    },
                    move |i, window, cx| {
                        on_edit.update(cx, |this, cx| this.edit_entry(i, true, window, cx))
                    },
                )
                .reveal_scrollbar(self.sidebar_moved_at)
            })
            .child(
                view_area(has_title_bar)
                    .child(self.open_view().to_any_view())
                    // Outside the view, so its keys aren't the view's too.
                    .child(
                        self.open_view()
                            .footer(cx)
                            .save_mark(self.save_mark())
                            .when(self.mode == Some(WorkspaceMode::Command), |footer| {
                                footer.command(self.command_palette.clone())
                            }),
                    ),
            )
            // Last, so they paint (and take clicks) above everything else.
            .child(self.dialogs.clone())
            .child(self.notices.clone())
    }
}
