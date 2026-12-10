mod entry;
pub mod views;

use gpui::{
    Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, Subscription, Window, div,
    prelude::*, px,
};

use crate::assets::PLACEHOLDER_ICON;
use crate::components::text_input::{Submit, TextInput};
use crate::layout::app_wrapper::app_wrapper;
use crate::layout::sidebar::{SidebarItem, sidebar};
use crate::mode::WorkspaceMode;
use entry::{Entry, EntryView};
use views::board::BoardView;
use views::task_list::TaskListView;

pub struct Workspace {
    /// Has the keys in Switch mode.
    focus_handle: FocusHandle,
    /// No commands exist yet.
    command_input: Entity<TextInput>,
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
        let command_input = cx.new(|cx| TextInput::new("Type a command…", cx));
        let command_focus = command_input.focus_handle(cx);
        let entries = vec![
            Entry {
                id: 0,
                title: "Tasks".into(),
                icon: PLACEHOLDER_ICON.into(),
                color: None,
                view: EntryView::Tasks(cx.new(|cx| TaskListView::new(window, cx))),
            },
            Entry {
                id: 1,
                title: "Board".into(),
                icon: PLACEHOLDER_ICON.into(),
                color: None,
                view: EntryView::Board(cx.new(BoardView::new)),
            },
            Entry {
                id: 2,
                title: "Board".into(),
                icon: PLACEHOLDER_ICON.into(),
                color: None,
                view: EntryView::Board(cx.new(BoardView::new)),
            },
        ];

        let _subscriptions = vec![
            cx.subscribe_in(
                &command_input,
                window,
                |this, input, _: &Submit, window, cx| {
                    input.update(cx, |input, cx| input.clear(cx));
                    this.set_mode(None, window, cx);
                },
            ),
            // However the keys leave (Esc, Enter, a click elsewhere), the mode
            // that had them ends.
            cx.on_blur(&command_focus, window, |this, _, cx| {
                if this.mode == Some(WorkspaceMode::Command) {
                    this.mode_ended(cx);
                }
            }),
            cx.on_blur(&focus_handle, window, |this, _, cx| {
                if this.mode == Some(WorkspaceMode::Switch) {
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
        // Set first: moving focus away from a mode's input calls `mode_ended`.
        self.mode = mode;
        match mode {
            Some(WorkspaceMode::Switch) => {
                self.sidebar_cursor = self.sidebar_selected;
                window.focus(&self.focus_handle);
            }
            Some(WorkspaceMode::Command) => window.focus(&self.command_input.focus_handle(cx)),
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

    /// Opens the sidebar's item `i`, which takes the keys: that ends Switch
    /// mode, its work done.
    fn select_sidebar_item(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_selected = i;
        self.sidebar_cursor = i;
        self.set_mode(None, window, cx);
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let key = ks.key.as_str();
        let modifiers = &ks.modifiers;
        let only_ctrl =
            modifiers.control && !modifiers.shift && !modifiers.alt && !modifiers.platform;
        if only_ctrl && key == "s" {
            let mode = if self.mode == Some(WorkspaceMode::Switch) {
                None
            } else {
                Some(WorkspaceMode::Switch)
            };
            self.set_mode(mode, window, cx);
            cx.stop_propagation();
            return;
        }
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }

        match self.mode {
            Some(WorkspaceMode::Switch) => {
                let last = self.entries.len() - 1;
                match (key, modifiers.shift) {
                    ("j" | "down", false) => {
                        self.sidebar_cursor = (self.sidebar_cursor + 1).min(last)
                    }
                    ("k" | "up", false) => {
                        self.sidebar_cursor = self.sidebar_cursor.saturating_sub(1)
                    }
                    ("g", false) => self.sidebar_cursor = 0,
                    ("g", true) => self.sidebar_cursor = last,
                    ("enter" | "space", false) => {
                        self.select_sidebar_item(self.sidebar_cursor, window, cx)
                    }
                    ("escape", _) => self.set_mode(None, window, cx),
                    _ => return,
                }
            }
            // Other keys are typed into the input.
            Some(WorkspaceMode::Command) => {
                if key != "escape" {
                    return;
                }
                self.set_mode(None, window, cx);
            }
            None => {
                if key != ":" || self.open_view().is_typing(cx) {
                    return;
                }
                self.set_mode(Some(WorkspaceMode::Command), window, cx);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Clicking outside the input leaves Command mode and hides it.
        let command_area = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .right_0()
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
                    .child(
                        div()
                            .rounded_lg()
                            .shadow_lg()
                            .child(self.command_input.clone()),
                    ),
            );

        app_wrapper()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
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
                let workspace = cx.entity();
                let items = self
                    .entries
                    .iter()
                    .map(|entry| SidebarItem {
                        id: ("entry", entry.id).into(),
                        label: entry.title.clone(),
                        icon: entry.icon.clone(),
                        color: entry.color,
                    })
                    .collect();
                sidebar(
                    items,
                    self.sidebar_selected,
                    (self.mode == Some(WorkspaceMode::Switch)).then_some(self.sidebar_cursor),
                    self.sidebar_compact,
                    move |i, window, cx| {
                        workspace.update(cx, |this, cx| this.select_sidebar_item(i, window, cx))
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
