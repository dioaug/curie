pub mod views;

use gpui::{
    Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, Subscription, Window, div,
    prelude::*, px,
};

use crate::components::text_input::{Submit, TextInput};
use crate::layout::app_wrapper::app_wrapper;
use crate::layout::sidebar::{SIDEBAR_ITEMS, sidebar};
use crate::mode::WorkspaceMode;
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
    task_list: Entity<TaskListView>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let command_input = cx.new(|cx| TextInput::new("Type a command…", cx));
        let command_focus = command_input.focus_handle(cx);
        let task_list = cx.new(|cx| TaskListView::new(window, cx));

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
                    window.focus(&this.task_list.focus_handle(cx));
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
            task_list,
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
            None => window.focus(&self.task_list.focus_handle(cx)),
        }
        self.task_list
            .update(cx, |list, cx| list.set_workspace_mode(mode, cx));
        cx.notify();
    }

    /// For when the keys have already moved on.
    fn mode_ended(&mut self, cx: &mut Context<Self>) {
        self.mode = None;
        self.task_list
            .update(cx, |list, cx| list.set_workspace_mode(None, cx));
        cx.notify();
    }

    /// Opens the sidebar's item `i`, and moves Switch mode's cursor to it. Its
    /// work done, Switch mode ends.
    fn select_sidebar_item(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_selected = i;
        self.sidebar_cursor = i;
        if self.mode == Some(WorkspaceMode::Switch) {
            self.set_mode(None, window, cx);
        }
        cx.notify();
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
                let last = SIDEBAR_ITEMS.len() - 1;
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
                if key != ":" || self.task_list.read(cx).is_typing() {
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
                sidebar(
                    self.sidebar_selected,
                    (self.mode == Some(WorkspaceMode::Switch)).then_some(self.sidebar_cursor),
                    self.sidebar_compact,
                    move |i, window, cx| {
                        workspace.update(cx, |this, cx| this.select_sidebar_item(i, window, cx))
                    },
                )
            })
            .child(self.task_list.clone())
            // Last child, so it paints (and takes clicks) above everything else.
            .when(self.mode == Some(WorkspaceMode::Command), |d| {
                d.child(command_area)
            })
    }
}
