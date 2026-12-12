mod box_select;
mod drag;
mod keys;
mod menus;
mod selection;
mod task_item;

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Corner, DragMoveEvent, Entity, FocusHandle,
    Focusable, FontWeight, Hsla, MouseButton, MouseDownEvent, Pixels, Point, ScrollHandle,
    SharedString, Subscription, Task as GpuiTask, Window, anchored, deferred, div, point,
    prelude::*, px, relative, rgb, rgba, transparent_black,
};

use crate::assets::ELLIPSIS_ICON;
use crate::components::button::{ButtonCommon, ButtonSize};
use crate::components::checkbox::{CHECK_DURATION, checkbox};
use crate::components::icon_button::IconButton;
use crate::components::key_hint::key_hint;
use crate::components::scroll_area::{EDGE_FADE, ScrollArea, ScrollbarVisibility, scroll_y};
use crate::components::text_input::{Edited, Submit, TextInput};
use crate::layout::main_content::{
    CONTENT_MAX_WIDTH, FOOTER_PADDING, ROOT_PADDING, WIDE_PADDING, in_column, main_content,
    main_content_footer, main_content_header, main_content_wrapper,
};
use crate::layout::mode_badge::mode_badge;
use crate::layout::view_tabs::{ViewTab, view_tabs};
use crate::mode::{Mode, WorkspaceMode};
use crate::model::task::{Filter, Task, Tasks};
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{self, ACCENT, surface, text};
use box_select::{BoxSelect, box_select_listeners};
use drag::{Drag, DraggedTask, NoDragPreview};
use task_item::{drag_preview, group_drag_preview, new_task_item, task_item, task_text};

pub use keys::{MoveTaskDown, MoveTaskUp, ToggleDone};

/// Hover group name for a task row; each row's delete button reacts only to
/// hovering its own row (the nearest ancestor with this name).
const TASK_ROW: &str = "task-row";

/// How long after a click a second one still makes a double-click; gpui's
/// own constant on Linux, which it doesn't export.
const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(400);

/// At the list's sides in a dialog, as the dialog's own content.
const DIALOG_PADDING: Pixels = px(20.);

pub struct TaskListView {
    /// Focused in Normal and Visual mode, so the list receives key presses.
    focus_handle: FocusHandle,
    /// Shown in the ghost row (New mode).
    new_task_input: Entity<TextInput>,
    /// The in-place editor shown in the cursor's row (Edit mode).
    editor: Entity<TextInput>,
    tasks: Tasks,
    mode: Mode,
    filter: Filter,
    /// `cursor`, `visual_anchor` and `new_task_index` are positions in the
    /// filtered list (see `visible`), not indexes into `tasks`.
    cursor: usize,
    /// Where the Visual selection started; it spans from here to `cursor`.
    visual_anchor: usize,
    /// Its sidebar entry's, which the workspace keeps.
    title: SharedString,
    /// Set while the workspace has the keys: the cursor and selection show
    /// muted, and the badge shows the workspace's mode.
    workspace_mode: Option<WorkspaceMode>,
    /// The cursor's outline shows only while the keyboard is in use (or a
    /// task is being edited); a mouse click hides it until the next key press.
    show_cursor: bool,
    /// A task toggled by mouse stays listed even if the filter now hides it,
    /// until a double-click could no longer follow (or the next key press or
    /// click elsewhere), so the second click lands on the same task.
    pinned: Option<usize>,
    /// Unpins `pinned` once the double-click window has passed; replacing it
    /// cancels the previous one.
    unpin_timer: Option<GpuiTask<()>>,
    /// Index into `tasks` of the task being edited. Kept apart from `cursor`
    /// because toggling another task while editing can shift positions in a
    /// filtered list.
    editing: usize,
    list_scroll: ScrollHandle,
    /// When j or k last moved through the list, to show its scrollbar.
    moved_at: Option<Instant>,
    /// Where the ghost row sits, and so where the next new task is inserted.
    new_task_index: usize,
    /// Index into `tasks` of the task whose menu is open.
    task_menu: Option<usize>,
    /// The filter tab under the pointer. Tracked by hand because gpui's
    /// `.hover()` can't change text color: text is laid out before hover state
    /// is known, so only paint-time styles (like the background) react to it.
    drag: Option<Drag>,
    box_select: Option<BoxSelect>,
    /// Shown in a dialog, under what the tasks belong to, rather than as a
    /// view of its own: see `in_dialog`.
    in_dialog: bool,
    _subscriptions: Vec<Subscription>,
}

impl TaskListView {
    pub fn new(tasks: Tasks, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let new_task_input = cx.new(|cx| TextInput::new("New task", cx).plain().wrap());
        let editor = cx.new(|cx| TextInput::new("Task", cx).plain().wrap());
        let new_task_focus = new_task_input.focus_handle(cx);

        let _subscriptions = vec![
            // Enter in the ghost row adds a task; the ghost stays so several
            // can be added in a row.
            cx.subscribe(&new_task_input, |this, input, Submit(text), cx| {
                let text = text.trim();
                if !text.is_empty() {
                    let visible = this.visible();
                    let position = this.new_task_index.min(visible.len());
                    // Before the task now at that position, or right after the
                    // last visible one (ahead of any hidden tasks after it).
                    let index = visible.get(position).copied().unwrap_or_else(|| {
                        visible.last().map_or(this.tasks.len(), |&last| last + 1)
                    });
                    this.tasks.insert(index, text);
                    this.cursor = position;
                    // The next one goes below this one, like Vim's o/O.
                    this.new_task_index = position + 1;
                    this.list_scroll.scroll_to_item(this.new_task_index);
                }
                input.update(cx, |input, cx| input.clear(cx));
                cx.notify();
            }),
            // Enter in the editor saves and goes back to Normal.
            cx.subscribe_in(&editor, window, |this, _, _: &Submit, window, cx| {
                this.enter_mode(Mode::Normal, window, cx);
            }),
            cx.subscribe(&new_task_input, |this, _, _: &Edited, cx| {
                this.scroll_to_input(cx)
            }),
            cx.subscribe(&editor, |this, _, _: &Edited, cx| this.scroll_to_input(cx)),
            cx.on_focus(&new_task_focus, window, |this, _, cx| {
                this.mode = Mode::New;
                cx.notify();
            }),
            // Clicking outside a text field leaves Edit or New mode, keeping
            // any edit: on the view's empty space, or anywhere outside it.
            cx.on_focus(&focus_handle, window, |this, _, cx| this.stop_typing(cx)),
            // It closes a task's menu too: the workspace's keys (ctrl+s, `:`)
            // take the focus away without this view hearing them. Not when the
            // window is deactivated, which gpui reports as focus leaving: the
            // keys come back to the same place.
            cx.on_focus_out(&focus_handle, window, |this, _, window, cx| {
                if window.is_window_active() {
                    this.task_menu = None;
                    this.stop_typing(cx);
                }
            }),
        ];

        Self {
            focus_handle,
            new_task_input,
            editor,
            tasks,
            mode: Mode::Normal,
            filter: Filter::All,
            cursor: 0,
            visual_anchor: 0,
            title: SharedString::default(),
            workspace_mode: None,
            show_cursor: true,
            pinned: None,
            unpin_timer: None,
            editing: 0,
            list_scroll: ScrollHandle::new(),
            moved_at: None,
            new_task_index: 0,
            task_menu: None,
            drag: None,
            box_select: None,
            in_dialog: false,
            _subscriptions,
        }
    }

    /// For a dialog, which shows what the tasks belong to above them: no
    /// title of its own, and the dialog's padding. Its footer, with the mode,
    /// is the dialog's. Esc with nothing to leave goes on to close it.
    pub fn in_dialog(mut self) -> Self {
        self.in_dialog = true;
        self
    }

    /// What the view is on: the window, or the dialog's raised panel.
    fn background(&self) -> u32 {
        if self.in_dialog { surface::RAISED1 } else { surface::BASE }
    }

    /// How far the list's ends fade: less in a dialog, which is short.
    fn edge_fade(&self) -> Pixels {
        if self.in_dialog { EDGE_FADE * 0.65 } else { EDGE_FADE }
    }

    /// A step lighter than `background`.
    fn hover_background(&self) -> u32 {
        if self.in_dialog { surface::RAISED2 } else { surface::RAISED1 }
    }

    pub fn tasks(&self) -> &Tasks {
        &self.tasks
    }

    fn enter_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving Edit mode, by any route, keeps the edit (like Vim).
        if mode != Mode::Edit {
            self.save_edit(cx);
        }
        match mode {
            Mode::Edit => {
                let Some(&index) = self.visible().get(self.cursor) else {
                    return;
                };
                self.editing = index;
                let text = self.tasks[index].text.clone();
                self.editor
                    .update(cx, |editor, cx| editor.set_text(text, cx));
                window.focus(&self.editor.focus_handle(cx));
            }
            Mode::New => {
                // Text left from last time is selected, so typing replaces it.
                self.new_task_input
                    .update(cx, |input, cx| input.select_all_text(cx));
                window.focus(&self.new_task_input.focus_handle(cx));
            }
            Mode::Normal | Mode::Visual => window.focus(&self.focus_handle),
        }
        // Back from the workspace's Command mode, the selection is still
        // there.
        if mode == Mode::Visual && !self.in_visual_selection() {
            self.visual_anchor = self.cursor;
        }
        self.mode = mode;
        cx.notify();
    }

    pub fn set_title(&mut self, title: SharedString, cx: &mut Context<Self>) {
        self.title = title;
        cx.notify();
    }

    pub fn set_workspace_mode(&mut self, mode: Option<WorkspaceMode>, cx: &mut Context<Self>) {
        self.workspace_mode = mode;
        cx.notify();
    }

    pub fn stop_typing(&mut self, cx: &mut Context<Self>) {
        if self.mode.is_typing() {
            self.save_edit(cx);
            self.mode = Mode::Normal;
            cx.notify();
        }
    }

    /// Emptying the text keeps the old text rather than deleting the task.
    /// Also puts the cursor back on the edited task.
    fn save_edit(&mut self, cx: &App) {
        if self.mode != Mode::Edit {
            return;
        }
        let text = self.editor.read(cx).text().trim();
        if let Some(task) = self.tasks.get_mut(self.editing)
            && !text.is_empty()
        {
            task.text = text.to_owned();
        }
        match self.visible().iter().position(|&i| i == self.editing) {
            Some(position) => self.cursor = position,
            None => self.clamp_cursor(),
        }
    }

    /// Indexes into `tasks` of the tasks the current filter shows, in order.
    fn visible(&self) -> Vec<usize> {
        (0..self.tasks.len())
            .filter(|&i| {
                self.filter.matches(&self.tasks[i])
                    || self.pinned == Some(i)
                    // Toggling the task being edited mustn't hide its editor.
                    || (self.mode == Mode::Edit && self.editing == i)
            })
            .collect()
    }

    /// Unpinning can remove a row, so keep the cursor and anchor on the same
    /// tasks (or the next ones still listed).
    fn unpin(&mut self) {
        if self.pinned.is_none() {
            return;
        }
        let before = self.visible();
        self.pinned = None;
        let after = self.visible();
        let remap = |position: usize| {
            before.get(position).map_or(after.len(), |&task| {
                after.iter().position(|&i| i >= task).unwrap_or(after.len())
            })
        };
        self.cursor = remap(self.cursor);
        self.visual_anchor = remap(self.visual_anchor);
        self.clamp_cursor();
    }

    /// Where each listed task's row is on screen, in list order. Item bounds
    /// don't include the scroll offset.
    fn row_bounds(&self) -> Vec<Bounds<Pixels>> {
        let scroll_y = scroll_y(&self.list_scroll);
        (0..self.visible().len())
            .filter_map(|position| self.list_scroll.bounds_for_item(position))
            .map(|mut bounds| {
                bounds.origin.y += scroll_y;
                bounds
            })
            .collect()
    }

    /// Brings the row being typed in (Edit or New mode) into view.
    fn scroll_to_input(&mut self, cx: &mut Context<Self>) {
        let position = match self.mode {
            Mode::Edit => self.visible().iter().position(|&i| i == self.editing),
            Mode::New => Some(self.new_task_index.min(self.visible().len())),
            _ => None,
        };
        if let Some(position) = position {
            self.list_scroll.scroll_to_item(position);
            cx.notify();
        }
    }

    /// Keeps the cursor on the same task if the new filter shows it, otherwise
    /// on the next one that it does show.
    fn set_filter(&mut self, filter: Filter, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode != Mode::Normal {
            self.enter_mode(Mode::Normal, window, cx);
        }
        let current = self.visible().get(self.cursor).copied();
        self.pinned = None;
        self.filter = filter;
        let visible = self.visible();
        self.cursor = current
            .and_then(|task| visible.iter().position(|&i| i >= task))
            .unwrap_or(visible.len());
        self.clamp_cursor();
        self.list_scroll.scroll_to_item(self.cursor);
        cx.notify();
    }
}

impl Render for TaskListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A drag released outside the window never reaches `on_drop`.
        if !cx.has_active_drag() {
            self.drag = None;
        }
        self.scroll_for_drag(window);
        self.scroll_for_box_select(window, cx);
        let line_height = window.line_height();
        let visible = self.visible();
        let selection = self.selection();
        let cursor_task = match self.mode {
            Mode::Edit => Some(self.editing),
            // A mouse selection still shows where its cursor end is.
            Mode::Visual => visible.get(self.cursor).copied(),
            _ if !self.show_cursor => None,
            Mode::New => None,
            _ => visible.get(self.cursor).copied(),
        };

        // Where the rows are on screen, for keeping a dragged row's copy
        // inside the list. Item bounds don't include the scroll offset.
        let list_bounds = self.list_scroll.bounds();
        let scroll_y = scroll_y(&self.list_scroll);
        let row_count = self.list_scroll.children_count();
        let (rows_top, rows_bottom) = match (
            self.list_scroll.bounds_for_item(0),
            row_count
                .checked_sub(1)
                .and_then(|last| self.list_scroll.bounds_for_item(last)),
        ) {
            (Some(first), Some(last)) => {
                let top = first.top() + scroll_y;
                let bottom = last.bottom() + scroll_y;
                (
                    if top > list_bounds.top() {
                        top
                    } else {
                        list_bounds.top()
                    },
                    if bottom < list_bounds.bottom() {
                        bottom
                    } else {
                        list_bounds.bottom()
                    },
                )
            }
            _ => (list_bounds.top(), list_bounds.bottom()),
        };

        // Kept within the list vertically, and on its left edge.
        let selection_box = self
            .box_select
            .as_ref()
            .filter(|select| select.active)
            .map(|select| {
                let bounds = self.box_select_bounds(select, true);
                at_window_point(
                    bounds.origin,
                    div()
                        .w(bounds.size.width)
                        .h(bounds.size.height)
                        .rounded_sm()
                        .border_1()
                        .border_color(rgba(colors::selection::BOX_BORDER))
                        .bg(rgba(colors::selection::BOX)),
                )
            });

        let drag_preview = self.drag.as_ref().map(|drag| {
            let mut top = drag.pointer.y - drag.grab_offset.y;
            if top + drag.height > rows_bottom {
                top = rows_bottom - drag.height;
            }
            if top < rows_top {
                top = rows_top;
            }
            // In the rows' column, which is narrower than the list.
            let column = self.list_scroll.bounds_for_item(0).unwrap_or(list_bounds);
            let preview = if drag.group.is_some() {
                group_drag_preview(
                    selection.clone().map(|p| &self.tasks[visible[p]]),
                    line_height,
                )
            } else {
                drag_preview(&self.tasks[drag.task], line_height)
            };
            at_window_point(point(column.left(), top), preview.w(column.size.width))
        });

        // Only the cursor's row then has a menu, for the whole selection.
        let selecting_many = self.selecting_many();
        // Mutes the selection, as the command input does: the menu acts on it.
        let selection_menu_open = selecting_many && self.task_menu.is_some();

        // `i` indexes `tasks`; `position` is the row's place in the list.
        let items = visible.iter().enumerate().map(|(position, &i)| {
            let task = &self.tasks[i];
            let editing = self.mode == Mode::Edit && i == self.editing;
            // Clicks are handled by the whole row below, except in the row
            // being edited, which ignores them (they're for the editor).
            let checkbox = div()
                .id(("checkbox", i))
                .child(checkbox(
                    task.is_done(),
                    just_completed(task),
                    self.workspace_mode == Some(WorkspaceMode::Switch),
                    line_height,
                ))
                .when(editing, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.tasks[i].toggle_done();
                        cx.notify();
                    }))
                });
            let label = if editing {
                self.editor.clone().into_any_element()
            } else {
                task_text(task.text.clone(), task.is_done()).into_any_element()
            };

            let menu_open = self.task_menu == Some(i);
            let selection_menu = selecting_many && cursor_task == Some(i);
            // Hidden (but still taking up space, so the row doesn't shift) until
            // the pointer is over its row, unless its menu is open; always while
            // the row is edited. While several tasks are selected, only the
            // cursor's row has one, always shown.
            let menu_trigger = div()
                .relative()
                .flex_none()
                // One text line tall, so it lines up with the first line of a
                // task that wraps.
                .h(line_height)
                .flex()
                .items_center()
                .when(!menu_open && !selection_menu, |d| d.invisible())
                .when(!editing && !selecting_many, |d| {
                    d.group_hover(TASK_ROW, |style| style.visible())
                })
                .child(
                    IconButton::new(("menu", i), ELLIPSIS_ICON)
                        .ghost(true)
                        .size(ButtonSize::Small)
                        .selected(menu_open)
                        .disabled(editing)
                        // Opens on press, like most menus. Stopping the press
                        // here keeps it from reaching the row (which would
                        // toggle the task) and the app (which closes menus).
                        .on_press(cx.listener(move |this, _, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            if this.task_menu == Some(i) {
                                this.task_menu = None;
                            } else if this.selecting_many() {
                                // Keep the selection the menu acts on.
                                if this.workspace_mode.is_some() {
                                    this.enter_mode(Mode::Visual, window, cx);
                                }
                                this.task_menu = Some(i);
                            } else {
                                // Like clicking the row: the menu's task gets
                                // the cursor.
                                if this.mode != Mode::Normal || this.workspace_mode.is_some() {
                                    this.enter_mode(Mode::Normal, window, cx);
                                }
                                if this.pinned != Some(i) {
                                    this.unpin();
                                }
                                this.move_cursor_to_task(i);
                                this.show_cursor = false;
                                this.task_menu = Some(i);
                            }
                            cx.notify();
                        })),
                )
                .when(menu_open, |d| {
                    // Hangs from the trigger's bottom-right corner; drawn last,
                    // above everything else.
                    d.child(
                        div().absolute().top(relative(1.)).right_0().child(deferred(
                            anchored()
                                .anchor(Corner::TopRight)
                                .offset(point(px(0.), px(4.)))
                                .child(self.task_menu(i, cx)),
                        )),
                    )
                });

            // Every row has a border so the cursor's outline doesn't shift layout.
            let border: Hsla = if menu_open {
                // Like a selection behind the command input: muted, so it
                // doesn't compete with the menu.
                rgb(surface::BORDER_MUTED).into()
            } else if cursor_task == Some(i) {
                // Muted while the command input or the sidebar has the keys,
                // so it doesn't compete with them.
                if self.workspace_mode.is_some() {
                    rgb(surface::BORDER_MUTED).into()
                } else {
                    rgb(ACCENT).into()
                }
            } else {
                transparent_black()
            };

            let selected = self.in_visual_selection() && selection.contains(&position);
            let muted = menu_open || (selected && selection_menu_open);
            let cursor_bar = !self.show_cursor
                && self.mode == Mode::Normal
                && position == self.cursor
                && !menu_open;
            task_item(checkbox, label)
                // A Visual selection reads as one block: only its outer
                // corners are rounded.
                .when(selected, |d| {
                    d.when(position != selection.start, |d| d.rounded_t_none())
                        .when(position + 1 != selection.end, |d| d.rounded_b_none())
                })
                .id(("task", i))
                .group(TASK_ROW)
                // Not the row being edited: dragging there selects text.
                .when(!editing, |d| {
                    let this = cx.entity();
                    d.on_drag(DraggedTask, move |_, grab_offset, window, cx| {
                        this.update(cx, |this, cx| this.start_drag(i, grab_offset, window, cx));
                        cx.new(|_| NoDragPreview)
                    })
                })
                // The dragged rows stay as faded placeholders.
                .when(
                    self.drag.as_ref().is_some_and(|drag| {
                        if drag.group.is_some() {
                            selected
                        } else {
                            drag.task == i
                        }
                    }),
                    |d| d.opacity(0.4),
                )
                .border_color(border)
                .when(selected, |d| {
                    if self.workspace_mode.is_some() || muted {
                        d.bg(rgba(colors::selection::MUTED))
                    } else {
                        d.bg(rgba(colors::selection::STRONG))
                    }
                })
                .cursor_pointer()
                .map(|d| {
                    if editing {
                        d.bg(rgb(surface::SUNKEN))
                    } else if muted {
                        d.bg(rgba(colors::selection::MUTED))
                            .hover(|style| style.bg(rgba(colors::selection::MUTED)))
                    } else if selected {
                        d.hover(|style| style.bg(rgba(colors::selection::STRONG_HOVER)))
                    } else {
                        d.hover(|style| style.bg(rgb(self.hover_background())))
                    }
                })
                // Stop the click from moving focus to the app, so clicking a
                // task doesn't change the mode.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    // Clicks inside the editor's row are for the editor.
                    if this.mode == Mode::Edit && i == this.editing {
                        return;
                    }
                    // A press on the selection keeps it, in case it's
                    // dragged; a click leaves it, as a click elsewhere does.
                    if this.mode == Mode::Visual {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    if this.mode.is_typing() || this.workspace_mode.is_some() {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    if this.pinned != Some(i) {
                        this.unpin();
                    }
                    match event.click_count() {
                        1 => {
                            this.tasks[i].toggle_done();
                            this.pinned = Some(i);
                            this.unpin_timer = Some(cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(DOUBLE_CLICK_INTERVAL).await;
                                this.update(cx, |this, cx| {
                                    this.unpin();
                                    cx.notify();
                                })
                                .ok();
                            }));
                            this.move_cursor_to_task(i);
                            this.show_cursor = false;
                        }
                        2 => {
                            // Undo the first click's toggle.
                            this.tasks[i].toggle_done();
                            this.unpin();
                            this.move_cursor_to_task(i);
                            this.enter_mode(Mode::Edit, window, cx);
                            this.editor
                                .update(cx, |editor, cx| editor.select_all_text(cx));
                        }
                        _ => {}
                    }
                    cx.notify();
                }))
                .relative()
                .when(cursor_bar, |d| {
                    // Absolutely positioned, so it doesn't move the row's content.
                    d.child(
                        div()
                            .absolute()
                            .top_3()
                            .h(px(11.))
                            .left_0()
                            .w_1()
                            .rounded_sm()
                            .bg(rgba(surface::BORDER_STRONG << 8 | 0x40)), // 25% opacity
                    )
                })
                .child(menu_trigger)
        });

        let mut rows: Vec<AnyElement> =
            items.map(|row| in_column(row).into_any_element()).collect();
        if self.mode == Mode::New {
            let ghost = new_task_item(self.new_task_input.clone(), line_height);
            rows.insert(
                self.new_task_index.min(rows.len()),
                in_column(ghost).into_any_element(),
            );
        }

        // The bands already have `ROOT_PADDING` at their sides.
        let header = div()
            .px(WIDE_PADDING - ROOT_PADDING)
            .text_xl()
            .font_weight(FontWeight::BOLD)
            .child(self.title.clone());

        let empty_hint = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            // The same box as a task row, so the ghost row that replaces it
            // doesn't shift anything.
            .px_2()
            .py_1()
            .border(BORDER_WIDTH)
            .border_color(transparent_black())
            .text_color(rgb(text::MUTED))
            .map(|d| {
                if self.tasks.is_empty() {
                    d.child("No tasks yet. Press")
                        .child(key_hint("O"))
                        .child("to add one.")
                } else {
                    d.child(match self.filter {
                        Filter::All => "",
                        Filter::InProgress => "Nothing in progress.",
                        Filter::Done => "Nothing done yet.",
                    })
                }
            });

        let mode_indicator = mode_badge(self.mode, self.workspace_mode);
        let view = cx.entity().downgrade();
        let filter_tabs = view_tabs(
            "filters",
            self.filter,
            |filter| self.tasks.count(filter),
            |_| false,
            move |filter, window, cx| {
                view.update(cx, |this, cx| this.set_filter(filter, window, cx))
                    .ok();
            },
        );

        let footer = div()
            .px(FOOTER_PADDING - ROOT_PADDING)
            .flex()
            .items_center()
            .justify_between()
            .child(mode_indicator)
            .child(filter_tabs);

        let in_dialog = self.in_dialog;
        self.on_actions(main_content_wrapper(), cx)
            // Under the dialog's other content: the height it leaves.
            .when(in_dialog, |d| d.h_auto().flex_1().min_h_0())
            .track_focus(&self.focus_handle)
            // Dropping anywhere ends a drag; the task has already moved.
            // Heard wherever the pointer is, even outside the list.
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedTask>, _, cx| {
                    this.drag_moved(event.event.position, cx)
                }),
            )
            .on_drop(cx.listener(|this, _: &DraggedTask, _, cx| {
                this.drag = None;
                cx.notify();
            }))
            // Any click in the view, on a task or not, hides the cursor's
            // outline and leaves Visual mode; except a press on the selection,
            // which may drag it.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.show_cursor = false;
                    this.task_menu = None;
                    if this.grabs_selection(event.position) {
                        cx.notify();
                        return;
                    }
                    if this.mode == Mode::Visual {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    this.start_box_select(event.position);
                    cx.notify();
                }),
            )
            // Its padding added, so it lines up with the rows.
            .when(!in_dialog, |d| {
                d.child(main_content_header(
                    header,
                    CONTENT_MAX_WIDTH + (WIDE_PADDING - ROOT_PADDING) * 2.,
                ))
            })
            .child(main_content(
                // Spans the band, so the scrollbar is at the window's
                // edge and the margins scroll the list too.
                ScrollArea::new("tasks")
                    .track_scroll(&self.list_scroll)
                    .scrollbar_visibility(ScrollbarVisibility::Scrolling)
                    .reveal_scrollbar(self.moved_at)
                    .fade_edges(rgb(self.background()), self.edge_fade())
                    .flex_1()
                    .px(if in_dialog { DIALOG_PADDING } else { WIDE_PADDING })
                    .py_3()
                    // Not a flex column: there, a row's height is
                    // measured at the width it has before `in_column`
                    // limits it, so wrapping text gets too few lines.
                    .block()
                    .children(rows)
                    .when(visible.is_empty() && self.mode != Mode::New, |d| {
                        d.child(in_column(empty_hint))
                    }),
            ))
            .child(main_content_footer(footer, None))
            .children(drag_preview)
            .children(selection_box)
            .when(self.box_select.is_some(), |d| {
                d.child(box_select_listeners(cx.entity()))
            })
    }
}

impl Focusable for TaskListView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Completed recently enough that its checkmark is still drawing in.
fn just_completed(task: &Task) -> bool {
    task.completed_at()
        .is_some_and(|at| at.elapsed() < CHECK_DURATION)
}

impl ViewTab for Filter {
    const ALL: &'static [Self] = &[Filter::All, Filter::InProgress, Filter::Done];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::InProgress => "In Progress",
            Filter::Done => "Done",
        }
    }
}

/// The view doesn't start at the window's origin (the sidebar is to its
/// left), so window coordinates need an anchored element. Deferred, it draws
/// above the rest of the window.
fn at_window_point(position: Point<Pixels>, element: impl IntoElement) -> impl IntoElement {
    deferred(anchored().position(position).child(element))
}
