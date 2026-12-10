mod command_input;
mod command_list;
mod entry;
pub mod views;

use gpui::{
    BoxShadow, Context, Entity, FocusHandle, Focusable, KeyContext, MouseButton, SharedString,
    Subscription, Window, actions, div, hsla, point, prelude::*, px, rgba,
};

use crate::actions::{
    Cancel, Edit, EditAtStart, MoveDown, MoveToBottom, MoveToTop, MoveUp, NewAbove, NewBelow,
};
use crate::assets::PLACEHOLDER_ICON;
use crate::components::text_input::{Submit, TextInput};
use crate::layout::app_wrapper::app_wrapper;
use crate::layout::sidebar::{SidebarItem, sidebar};
use crate::mode::WorkspaceMode;
use crate::model::command::{Command, sample_commands};
use crate::model::task::{Tasks, sample_tasks};
use command_input::{CommandInput, Dismiss};
use command_list::command_list;
use entry::{Entry, EntryView};
use views::board::BoardView;
use views::task_list::TaskListView;

actions!(
    workspace,
    [
        ToggleSwitchMode,
        CommandMode,
        /// Opens the sidebar's item under the Switch mode cursor.
        OpenEntry,
    ]
);

pub struct Workspace {
    /// Has the keys in Switch mode.
    focus_handle: FocusHandle,
    command_input: Entity<CommandInput>,
    commands: Vec<Command>,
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
    entries: Vec<Entry>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let command_input = cx.new(CommandInput::new);
        let command_focus = command_input.focus_handle(cx);
        let title_editor = cx.new(|cx| TextInput::new("Title", cx).plain());
        let title_focus = title_editor.focus_handle(cx);
        let entries = vec![
            Entry {
                id: 0,
                title: "Tasks".into(),
                icon: PLACEHOLDER_ICON.into(),
                color: None,
                view: EntryView::Tasks(cx.new(|cx| TaskListView::new(sample_tasks(), window, cx))),
            },
            Entry {
                id: 1,
                title: "Board".into(),
                icon: PLACEHOLDER_ICON.into(),
                color: None,
                view: EntryView::Board(cx.new(BoardView::new)),
            },
        ];
        for entry in &entries {
            entry.view.set_title(entry.title.clone(), cx);
        }
        window.focus(&entries[0].view.focus_handle(cx));
        let next_id = entries.len() as u64;

        let _subscriptions = vec![
            cx.subscribe_in(&command_input, window, |this, _, _: &Submit, window, cx| {
                this.set_mode(None, window, cx);
            }),
            cx.subscribe_in(
                &command_input,
                window,
                |this, _, _: &Dismiss, window, cx| {
                    this.set_mode(None, window, cx);
                },
            ),
            cx.subscribe_in(&title_editor, window, |this, _, _: &Submit, window, cx| {
                this.finish_title(window, cx);
            }),
            // However the keys leave (Esc, Enter, a click elsewhere), the mode
            // that had them ends; but not when the window is deactivated,
            // which gpui reports as a blur too: the keys come back to it.
            cx.on_blur(&command_focus, window, |this, window, cx| {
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
            cx.on_blur(&focus_handle, window, |this, window, cx| {
                if window.is_window_active() && this.mode == Some(WorkspaceMode::Switch) {
                    this.mode_ended(cx);
                }
            }),
            // A click outside the view and its inputs (e.g. on the sidebar)
            // lands here: outside Switch mode, the keys belong to the view.
            cx.on_focus(&focus_handle, window, |this, window, cx| {
                if this.mode != Some(WorkspaceMode::Switch) {
                    window.focus(&this.open_view().focus_handle(cx));
                }
            }),
        ];

        Self {
            focus_handle,
            command_input,
            commands: sample_commands(),
            title_editor,
            editing: 0,
            after_edit: None,
            next_id,
            mode: None,
            sidebar_selected: 0,
            sidebar_cursor: 0,
            sidebar_compact: true,
            entries,
            _subscriptions,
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
            Some(WorkspaceMode::Command) => window.focus(&self.command_input.focus_handle(cx)),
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
    }

    /// A new, empty task list, at `editing`, opened.
    fn add_entry(&mut self, title: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.editing.min(self.entries.len());
        let view =
            EntryView::Tasks(cx.new(|cx| TaskListView::new(Tasks::new(Vec::new()), window, cx)));
        view.set_title(title.clone(), cx);
        self.entries.insert(
            index,
            Entry {
                id: self.next_id,
                title,
                icon: PLACEHOLDER_ICON.into(),
                color: None,
                view,
            },
        );
        self.next_id += 1;
        self.sidebar_selected = index;
        self.sidebar_cursor = index;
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
        }
    }

    fn command_mode(&mut self, _: &CommandMode, window: &mut Window, cx: &mut Context<Self>) {
        self.command_input.update(cx, |input, cx| input.reset(cx));
        self.set_mode(Some(WorkspaceMode::Command), window, cx);
    }

    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing_title() {
            self.finish_title(window, cx);
        } else {
            self.set_mode(None, window, cx);
        }
    }

    fn move_sidebar_cursor(&mut self, to: usize, cx: &mut Context<Self>) {
        self.sidebar_cursor = to.min(self.entries.len() - 1);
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The first is the one Enter will run, once commands run.
        let commands = command_list(&self.commands, Some(0));
        let command_area = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .right_0()
            // Black at 20%, over the whole window.
            .bg(rgba(0x00000033))
            // Keeps the pointer from what's under it.
            .occlude()
            // Clicking outside the panel leaves Command mode and hides it.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.set_mode(None, window, cx)),
            )
            .p_4()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size_full()
                    // 480×530 content plus the padding on each side.
                    .max_w(px(480. + 32.))
                    .max_h(px(530.))
                    .p_4()
                    .py_0()
                    // Not a block: there, the panel's `max_h_full` is ignored
                    // and it grows past the bottom with its list.
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .max_h_full()
                            .flex()
                            .flex_col()
                            .p_0p5()
                            .rounded_xl()
                            // Black at 80%.
                            .bg(rgba(0x000000cc))
                            .shadow(vec![BoxShadow {
                                color: hsla(0., 0., 0., 0.7),
                                offset: point(px(0.), px(8.)),
                                blur_radius: px(20.),
                                spread_radius: px(-6.),
                            }])
                            // Keeps the focus in the input, so clicking the
                            // panel doesn't end Command mode.
                            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                            })
                            .child(self.command_input.clone())
                            .child(commands),
                    ),
            );

        app_wrapper()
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
            .on_action(cx.listener(|this, _: &OpenEntry, window, cx| {
                this.select_sidebar_item(this.sidebar_cursor, window, cx)
            }))
            // Any click leaves Switch mode.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if this.mode == Some(WorkspaceMode::Switch) {
                        this.set_mode(None, window, cx);
                    }
                }),
            )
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
                    })
                    .collect();
                let on_select = cx.entity();
                let on_edit = cx.entity();
                sidebar(
                    items,
                    self.sidebar_selected,
                    (self.mode == Some(WorkspaceMode::Switch)).then_some(self.sidebar_cursor),
                    self.sidebar_compact,
                    (self.mode == Some(WorkspaceMode::New))
                        .then(|| (self.editing, self.title_editor.clone().into_any_element())),
                    move |i, window, cx| {
                        on_select.update(cx, |this, cx| this.select_sidebar_item(i, window, cx))
                    },
                    move |i, window, cx| {
                        on_edit.update(cx, |this, cx| this.edit_entry(i, true, window, cx))
                    },
                )
            })
            .child(self.open_view().to_any_view())
            // Last child, so it paints (and takes clicks) above everything else.
            .when(self.mode == Some(WorkspaceMode::Command), |d| {
                d.child(command_area)
            })
    }
}
