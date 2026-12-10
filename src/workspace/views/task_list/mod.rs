mod box_select;
mod drag;
mod keys;
mod menus;
mod selection;
mod task_item;

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Corner, DragMoveEvent, Entity, FocusHandle,
    Focusable, FontWeight, Hsla, MouseButton, MouseDownEvent, Pixels, ScrollHandle, Subscription,
    Task as GpuiTask, Window, anchored, deferred, div, point, prelude::*, px, relative, rgb, rgba,
    transparent_black,
};

use crate::assets::ELLIPSIS_ICON;
use crate::components::button::{ButtonCommon, ButtonSize};
use crate::components::checkbox::{CHECK_DURATION, checkbox};
use crate::components::icon_button::IconButton;
use crate::components::key_hint::key_hint;
use crate::components::scroll_area::{ScrollArea, ScrollbarVisibility, scroll_y};
use crate::components::text_input::{Edited, Submit, TextInput};
use crate::layout::app_wrapper::app_wrapper;
use crate::layout::main_content::{
    CONTENT_MAX_WIDTH, ROOT_PADDING, in_column, main_content, main_content_footer,
    main_content_header, main_content_wrapper,
};
use crate::layout::sidebar::sidebar;
use crate::mode::Mode;
use crate::model::task::{Filter, Task, Tasks, sample_tasks};
use crate::theme::colors::{self, ACCENT, surface, text};
use box_select::{BoxSelect, box_select_listeners};
use drag::{Drag, DraggedTask, NoDragPreview};
use task_item::{drag_preview, group_drag_preview, new_task_item, task_item, task_text};

/// Hover group name for a task row; each row's delete button reacts only to
/// hovering its own row (the nearest ancestor with this name).
const TASK_ROW: &str = "task-row";

/// How long after a click a second one still makes a double-click; gpui's
/// own constant on Linux, which it doesn't export.
const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(400);

pub struct TaskListView {
    /// Focused in Normal and Visual mode, so the list receives key presses.
    focus_handle: FocusHandle,
    /// Shown in the ghost row (New mode).
    new_task_input: Entity<TextInput>,
    /// The floating input (Command mode). No commands exist yet.
    command_input: Entity<TextInput>,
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
    /// Command mode was entered from Visual mode, so the selection stays
    /// (shown muted, and for commands to act on).
    command_from_visual: bool,
    /// The cursor's outline shows only while the keyboard is in use (or a
    /// task is being edited); a mouse click hides it until the next key press.
    show_cursor: bool,
    /// The sidebar's open item, and the one Switch mode's keys act on.
    sidebar_selected: usize,
    sidebar_cursor: usize,
    /// The sidebar shows only its items' icons.
    sidebar_compact: bool,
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
    hovered_filter: Option<Filter>,
    drag: Option<Drag>,
    box_select: Option<BoxSelect>,
    _subscriptions: Vec<Subscription>,
}

impl TaskListView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let new_task_input = cx.new(|cx| TextInput::new("New task", cx).plain().wrap());
        let command_input = cx.new(|cx| TextInput::new("Type a command…", cx));
        let editor = cx.new(|cx| TextInput::new("Task", cx).plain().wrap());
        let new_task_focus = new_task_input.focus_handle(cx);
        let command_focus = command_input.focus_handle(cx);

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
            cx.subscribe_in(
                &command_input,
                window,
                |this, input, _: &Submit, window, cx| {
                    input.update(cx, |input, cx| input.clear(cx));
                    this.enter_mode(this.mode_after_typing(), window, cx);
                },
            ),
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
            cx.on_focus(&command_focus, window, |this, _, cx| {
                this.mode = Mode::Command;
                cx.notify();
            }),
            // Clicking outside a text field (on empty space) leaves Edit/New/
            // Command mode, keeping any edit.
            cx.on_focus(&focus_handle, window, |this, _, cx| {
                if this.mode.is_typing() {
                    this.save_edit(cx);
                    this.mode = this.mode_after_typing();
                    cx.notify();
                }
            }),
        ];

        window.focus(&focus_handle);
        Self {
            focus_handle,
            new_task_input,
            command_input,
            editor,
            tasks: sample_tasks(),
            mode: Mode::Normal,
            filter: Filter::All,
            cursor: 0,
            visual_anchor: 0,
            command_from_visual: false,
            show_cursor: true,
            sidebar_selected: 0,
            sidebar_cursor: 0,
            sidebar_compact: true,
            pinned: None,
            unpin_timer: None,
            editing: 0,
            list_scroll: ScrollHandle::new(),
            moved_at: None,
            new_task_index: 0,
            task_menu: None,
            hovered_filter: None,
            drag: None,
            box_select: None,
            _subscriptions,
        }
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
            Mode::Command => window.focus(&self.command_input.focus_handle(cx)),
            Mode::Normal | Mode::Visual => window.focus(&self.focus_handle),
            Mode::Switch => {
                window.focus(&self.focus_handle);
                self.sidebar_cursor = self.sidebar_selected;
            }
        }
        // Back from Command mode, the selection is still there.
        if mode == Mode::Visual && !self.in_visual_selection() {
            self.visual_anchor = self.cursor;
        }
        if mode == Mode::Command {
            self.command_from_visual = self.mode == Mode::Visual;
        }
        self.mode = mode;
        cx.notify();
    }

    /// Opens the sidebar's item `i`, and moves Switch mode's cursor to it. Its
    /// work done, Switch mode ends.
    fn select_sidebar_item(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_selected = i;
        self.sidebar_cursor = i;
        if self.mode == Mode::Switch {
            self.enter_mode(Mode::Normal, window, cx);
        }
        cx.notify();
    }

    /// Where Esc, Enter or a click elsewhere leads from a text field: back to
    /// Visual mode if Command mode was opened from it, otherwise Normal.
    fn mode_after_typing(&self) -> Mode {
        if self.mode == Mode::Command && self.command_from_visual {
            Mode::Visual
        } else {
            Mode::Normal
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
                let bounds = self.box_select_bounds(select, true, window);
                // The root sits at the window's origin, so window coordinates work.
                div()
                    .absolute()
                    .left(bounds.left())
                    .top(bounds.top())
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .rounded_sm()
                    .border_1()
                    .border_color(rgba(colors::selection::BOX_BORDER))
                    .bg(rgba(colors::selection::BOX))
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
            // The root sits at the window's origin, so window coordinates work.
            preview
                .absolute()
                .left(column.left())
                .top(top)
                .w(column.size.width)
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
                .child(checkbox(task.is_done(), just_completed(task), line_height))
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
                                if this.mode == Mode::Command {
                                    this.enter_mode(Mode::Visual, window, cx);
                                }
                                this.task_menu = Some(i);
                            } else {
                                // Like clicking the row: the menu's task gets
                                // the cursor.
                                if this.mode != Mode::Normal {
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
                if matches!(self.mode, Mode::Command | Mode::Switch) {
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
                    if self.mode == Mode::Command || muted {
                        d.bg(rgba(colors::selection::MUTED))
                    } else {
                        d.bg(rgba(colors::selection::BG))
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
                        d.hover(|style| style.bg(rgba(colors::selection::HOVER)))
                    } else {
                        d.hover(|style| style.bg(rgb(surface::RAISED1)))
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
                    if this.mode.is_typing() {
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

        let header = div()
            .text_xl()
            .font_weight(FontWeight::BOLD)
            .px_2()
            .child("Title");

        let empty_hint = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            // The same box as a task row, so the ghost row that replaces it
            // doesn't shift anything.
            .px_2()
            .py_1()
            .border_2()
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

        // Clicking outside the input focuses the app, which switches back to
        // Normal and hides it.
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

        let mode_indicator = div()
            .px_2()
            .h_6()
            .flex()
            .items_center()
            .justify_center()
            .pt(px(2.))
            .rounded_md()
            .bg(rgb(self.mode.color()))
            .text_color(rgb(self.mode.text_color()))
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .child(self.mode.label());
        let filter_tabs = div()
            .flex()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .children(Filter::ALL.map(|filter| {
                let active = filter == self.filter;
                let hovered = self.hovered_filter == Some(filter);
                let count = self.tasks.count(filter);
                // The mode indicator's box, so the two match.
                div()
                    .id(filter_label(filter))
                    .px_2()
                    .h_6()
                    .flex()
                    .items_center()
                    .justify_center()
                    .pt(px(2.))
                    .rounded_md()
                    .cursor_pointer()
                    .when(active, |d| d.bg(rgb(surface::RAISED1)))
                    .text_color(if active || hovered {
                        rgb(text::STRONG)
                    } else {
                        rgb(text::SECONDARY)
                    })
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.hovered_filter = Some(filter);
                        } else if this.hovered_filter == Some(filter) {
                            this.hovered_filter = None;
                        }
                        cx.notify();
                    }))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.set_filter(filter, window, cx)),
                    )
                    .gap_1()
                    .child(filter_label(filter))
                    .child(
                        div()
                            .text_color(rgb(text::SECONDARY))
                            .child(count.to_string()),
                    )
            }));

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .child(mode_indicator)
            .child(filter_tabs);

        app_wrapper()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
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
            // Any click, on a task or not, hides the cursor's outline and
            // leaves Visual and Switch mode; except a press on the selection,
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
                    if matches!(this.mode, Mode::Visual | Mode::Switch) {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    this.start_box_select(event.position);
                    cx.notify();
                }),
            )
            .child({
                let app = cx.entity();
                sidebar(
                    self.sidebar_selected,
                    (self.mode == Mode::Switch).then_some(self.sidebar_cursor),
                    self.sidebar_compact,
                    move |i, window, cx| {
                        app.update(cx, |this, cx| this.select_sidebar_item(i, window, cx))
                    },
                )
            })
            .child(
                main_content_wrapper()
                    .child(main_content_header(header, CONTENT_MAX_WIDTH))
                    .child(main_content(
                        // Spans the band, so the scrollbar is at the window's
                        // edge and the margins scroll the list too.
                        ScrollArea::new("tasks")
                            .track_scroll(&self.list_scroll)
                            .scrollbar_visibility(ScrollbarVisibility::Scrolling)
                            .reveal_scrollbar(self.moved_at)
                            .fade_edges(rgb(surface::BASE))
                            .flex_1()
                            .px(ROOT_PADDING)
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
                    .child(main_content_footer(footer, None)),
            )
            .children(drag_preview)
            .children(selection_box)
            .when(self.box_select.is_some(), |d| {
                d.child(box_select_listeners(cx.entity()))
            })
            // Last child, so it paints (and takes clicks) above everything else.
            .when(self.mode == Mode::Command, |d| d.child(command_area))
    }
}

/// Completed recently enough that its checkmark is still drawing in.
fn just_completed(task: &Task) -> bool {
    task.completed_at()
        .is_some_and(|at| at.elapsed() < CHECK_DURATION)
}

fn filter_label(filter: Filter) -> &'static str {
    match filter {
        Filter::All => "All",
        Filter::InProgress => "In Progress",
        Filter::Done => "Done",
    }
}
