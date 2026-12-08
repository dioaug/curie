mod colors;
mod text_input;

use std::borrow::Cow;
use std::ops::Range;
use std::time::Duration;

use colors::{ACCENT, selection, surface};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Application, AssetSource, Bounds, ClickEvent,
    Context, DispatchPhase, Div, DragMoveEvent, Entity, FocusHandle, Focusable, FontWeight, Hsla,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    ScrollHandle, SharedString, Subscription, TitlebarOptions, Window, WindowBounds, WindowOptions,
    canvas, div, prelude::*, pulsating_between, px, rgb, rgba, size, svg, transparent_black,
};
use text_input::{Submit, TextInput};

const APP_TITLE: &str = "Curie";

const CONTENT_MAX_WIDTH: Pixels = px(720.);
const SIDEBAR_WIDTH: Pixels = px(280.);
const HEADER_HEIGHT: Pixels = px(58.);
const FOOTER_HEIGHT: Pixels = px(50.);

const FONT_FAMILY: &str = "Roboto";
const FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/Roboto-Regular.ttf"),
    include_bytes!("../assets/fonts/Roboto-Bold.ttf"),
];

const CHECK_ICON: &str = "check.svg";

/// Serves the SVGs that `svg().path(...)` loads, embedded in the binary.
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            CHECK_ICON => Some(Cow::Borrowed(include_bytes!("../assets/check.svg"))),
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![CHECK_ICON.into()])
    }
}

/// Hover group name for a task row; each row's delete button reacts only to
/// hovering its own row (the nearest ancestor with this name).
const TASK_ROW: &str = "task-row";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    Edit,
    Visual,
    New,
    Command,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Edit => "EDIT",
            Mode::Visual => "VISUAL",
            Mode::New => "NEW",
            Mode::Command => "COMMAND",
        }
    }

    fn color(self) -> u32 {
        match self {
            Mode::Normal => colors::NORMAL_MODE,
            Mode::Edit => colors::EDIT_MODE,
            Mode::Visual => colors::VISUAL_MODE,
            Mode::New => colors::NEW_MODE,
            Mode::Command => colors::COMMAND_MODE,
        }
    }

    fn text_color(self) -> u32 {
        match self {
            Mode::Normal | Mode::Command => 0xe6e6e6,
            _ => surface::BASE,
        }
    }

    fn is_typing(self) -> bool {
        matches!(self, Mode::Edit | Mode::New | Mode::Command)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    InProgress,
    Done,
}

impl Filter {
    const ALL: [Filter; 3] = [Filter::All, Filter::InProgress, Filter::Done];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::InProgress => "In Progress",
            Filter::Done => "Done",
        }
    }

    fn matches(self, task: &Task) -> bool {
        match self {
            Filter::All => true,
            Filter::InProgress => !task.done,
            Filter::Done => task.done,
        }
    }
}

struct Task {
    text: String,
    done: bool,
}

/// The value gpui carries while a task row is dragged. Which task it is lives
/// in `TodoApp::drag`, since the task's index changes as it moves.
struct DraggedTask;

/// gpui's own drag preview, left empty: the app draws the dragged row itself.
/// gpui puts its preview at the exact (fractional) pointer position, so
/// keeping it in the list by correcting that position jittered by a pixel.
struct NoDragPreview;

impl Render for NoDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A selection box being drawn with the mouse.
struct BoxSelect {
    start: Point<Pixels>,
    current: Point<Pixels>,
    /// Set once the pointer has moved far enough, so a plain click on empty
    /// space doesn't select anything.
    active: bool,
}

/// How far the pointer has to move before a press becomes a selection box.
const BOX_SELECT_THRESHOLD: f32 = 4.;

const ROOT_PADDING: Pixels = px(16.);

fn clamp_px(value: Pixels, low: Pixels, high: Pixels) -> Pixels {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// Window-level listeners for a selection box drag. Unlike an element's
/// listeners, these keep hearing the pointer after it leaves the window: while
/// the button is held, the window still gets its moves and the release.
fn box_select_listeners(app: Entity<TodoApp>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let on_move = app.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    on_move.update(cx, |this, cx| this.box_select_moved(event, window, cx));
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    app.update(cx, |this, cx| {
                        if this.box_select.take().is_some() {
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .absolute()
    .size_0()
}

struct Drag {
    /// Index of the dragged task. It moves through the list as the pointer
    /// passes other rows, so this follows it.
    task: usize,
    /// Where in the row it was grabbed.
    grab_offset: Point<Pixels>,
    pointer: Point<Pixels>,
    /// The row's height, for keeping its copy above the list's bottom.
    height: Pixels,
}

/// The copy of a dragged task's row that follows the pointer.
fn drag_preview(task: &Task, line_height: Pixels) -> Div {
    div()
        .flex()
        .items_start()
        .gap_3()
        .px_2()
        .py_1()
        .border_2()
        .border_color(rgb(ACCENT))
        .rounded_lg()
        .bg(rgb(surface::RAISED))
        .shadow_lg()
        .child(checkbox(task.done, line_height))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(task.done, |d| d.line_through().text_color(rgb(0x7a7a7a)))
                .child(task.text.clone()),
        )
}

struct TodoApp {
    /// Focused in Normal and Visual mode, so the list receives key presses.
    focus_handle: FocusHandle,
    /// Shown in the ghost row (New mode).
    new_task_input: Entity<TextInput>,
    /// The floating input (Command mode). No commands exist yet.
    command_input: Entity<TextInput>,
    /// The in-place editor shown in the cursor's row (Edit mode).
    editor: Entity<TextInput>,
    tasks: Vec<Task>,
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
    /// A task toggled by mouse stays listed even if the filter now hides it,
    /// until the next key press or click elsewhere, so the second click of a
    /// double-click lands on the same task.
    pinned: Option<usize>,
    /// Index into `tasks` of the task being edited. Kept apart from `cursor`
    /// because toggling another task while editing can shift positions in a
    /// filtered list.
    editing: usize,
    list_scroll: ScrollHandle,
    /// Where the ghost row sits, and so where the next new task is inserted.
    new_task_index: usize,
    /// Index of the task whose delete button is under the pointer. Tracked by
    /// hand because gpui's `.hover()` can't change text color: text is laid out
    /// before hover state is known, so only paint-time styles (like the
    /// background) react to it.
    hovered_delete: Option<usize>,
    /// Same reason as `hovered_delete`.
    hovered_filter: Option<Filter>,
    drag: Option<Drag>,
    box_select: Option<BoxSelect>,
    _subscriptions: Vec<Subscription>,
}

impl TodoApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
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
                    this.tasks.insert(
                        index,
                        Task {
                            text: text.to_owned(),
                            done: false,
                        },
                    );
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
            tasks: Vec::new(),
            mode: Mode::Normal,
            filter: Filter::All,
            cursor: 0,
            visual_anchor: 0,
            command_from_visual: false,
            show_cursor: true,
            pinned: None,
            editing: 0,
            list_scroll: ScrollHandle::new(),
            new_task_index: 0,
            hovered_delete: None,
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

    /// Where Esc, Enter or a click elsewhere leads from a text field: back to
    /// Visual mode if Command mode was opened from it, otherwise Normal.
    fn mode_after_typing(&self) -> Mode {
        if self.mode == Mode::Command && self.command_from_visual {
            Mode::Visual
        } else {
            Mode::Normal
        }
    }

    fn in_visual_selection(&self) -> bool {
        self.mode == Mode::Visual || (self.mode == Mode::Command && self.command_from_visual)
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

    fn move_cursor_to_task(&mut self, task: usize) {
        if let Some(position) = self.visible().iter().position(|&i| i == task) {
            self.cursor = position;
        }
    }

    /// Positions in the filtered list that Normal/Visual commands act on.
    fn selection(&self) -> Range<usize> {
        if self.visible().is_empty() {
            return 0..0;
        }
        if self.in_visual_selection() {
            self.cursor.min(self.visual_anchor)..self.cursor.max(self.visual_anchor) + 1
        } else {
            self.cursor..self.cursor + 1
        }
    }

    /// Indexes into `tasks` of the selection.
    fn selected_tasks(&self) -> Vec<usize> {
        self.visible()[self.selection()].to_vec()
    }

    fn move_cursor(&mut self, position: usize) {
        self.cursor = position.min(self.visible().len().saturating_sub(1));
        self.list_scroll.scroll_to_item(self.cursor);
    }

    fn clamp_cursor(&mut self) {
        let last = self.visible().len().saturating_sub(1);
        self.cursor = self.cursor.min(last);
        self.visual_anchor = self.visual_anchor.min(last);
    }

    /// Marks the selected tasks done, or undone if they all already are.
    fn toggle_selection(&mut self) {
        let selected = self.selected_tasks();
        let all_done = selected.iter().all(|&i| self.tasks[i].done);
        for i in selected {
            self.tasks[i].done = !all_done;
        }
        // Toggled tasks may have left the filtered list.
        self.clamp_cursor();
    }

    fn delete_selection(&mut self) {
        let selected = self.selected_tasks();
        self.cursor = self.selection().start;
        for i in selected.into_iter().rev() {
            self.tasks.remove(i);
        }
        self.clamp_cursor();
    }

    /// Where each listed task's row is on screen, in list order. Item bounds
    /// don't include the scroll offset.
    fn row_bounds(&self) -> Vec<Bounds<Pixels>> {
        let scroll_y = self.list_scroll.offset().y;
        (0..self.visible().len())
            .filter_map(|position| self.list_scroll.bounds_for_item(position))
            .map(|mut bounds| {
                bounds.origin.y += scroll_y;
                bounds
            })
            .collect()
    }

    /// The selection box, kept inside the main band: the full-width band
    /// around the list. The list fills the band's height.
    fn box_select_bounds(&self, select: &BoxSelect, window: &Window) -> Bounds<Pixels> {
        let list = self.list_scroll.bounds();
        let (left, right) = (SIDEBAR_WIDTH, window.viewport_size().width);
        let (top, bottom) = (list.top(), list.bottom());
        let clamp = |point: Point<Pixels>| {
            Point::new(
                clamp_px(point.x, left, right),
                clamp_px(point.y, top, bottom),
            )
        };
        let (a, b) = (clamp(select.start), clamp(select.current));
        Bounds::from_corners(
            Point::new(
                if a.x < b.x { a.x } else { b.x },
                if a.y < b.y { a.y } else { b.y },
            ),
            Point::new(
                if a.x > b.x { a.x } else { b.x },
                if a.y > b.y { a.y } else { b.y },
            ),
        )
    }

    fn start_box_select(&mut self, position: Point<Pixels>) {
        // Only from empty space next to or below the tasks: pressing on a
        // task toggles or drags it.
        let list = self.list_scroll.bounds();
        let in_list_band =
            position.x >= SIDEBAR_WIDTH && position.y >= list.top() && position.y <= list.bottom();
        let on_row = self.row_bounds().iter().any(|row| row.contains(&position));
        if self.mode == Mode::Normal && self.drag.is_none() && in_list_band && !on_row {
            self.box_select = Some(BoxSelect {
                start: position,
                current: position,
                active: false,
            });
        }
    }

    /// Selects (in Visual mode) the rows the box overlaps, anchored at the
    /// side the box started from.
    fn update_box_select(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(select) = self.box_select.as_mut() else {
            return;
        };
        select.current = position;
        if !select.active {
            let moved = select.current - select.start;
            if f32::from(moved.x.abs()).max(f32::from(moved.y.abs())) < BOX_SELECT_THRESHOLD {
                return;
            }
            select.active = true;
        }
        let downward = select.current.y >= select.start.y;
        let bounds = self.box_select_bounds(self.box_select.as_ref().unwrap(), window);
        let touched: Vec<usize> = self
            .row_bounds()
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                row.left() <= bounds.right()
                    && row.right() >= bounds.left()
                    && row.top() <= bounds.bottom()
                    && row.bottom() >= bounds.top()
            })
            .map(|(position, _)| position)
            .collect();
        match (touched.first(), touched.last()) {
            (Some(&first), Some(&last)) => {
                if self.mode != Mode::Visual {
                    self.enter_mode(Mode::Visual, window, cx);
                }
                (self.visual_anchor, self.cursor) = if downward {
                    (first, last)
                } else {
                    (last, first)
                };
            }
            _ => {
                if self.mode == Mode::Visual {
                    self.enter_mode(Mode::Normal, window, cx);
                }
            }
        }
        self.show_cursor = false;
        cx.notify();
    }

    fn box_select_moved(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.box_select.is_none() {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            // Released somewhere we didn't hear about.
            self.box_select = None;
            cx.notify();
            return;
        }
        self.update_box_select(event.position, window, cx);
    }

    fn start_drag(&mut self, drag: Drag, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode != Mode::Normal {
            self.enter_mode(Mode::Normal, window, cx);
        }
        self.unpin();
        let task = drag.task;
        self.drag = Some(drag);
        self.move_cursor_to_task(task);
        self.show_cursor = false;
        cx.notify();
    }

    /// Moves the dragged task into `task`'s place once the pointer is past the
    /// middle of `task`'s row. Waiting for the middle keeps rows of different
    /// heights from swapping back and forth under the pointer.
    fn drag_over(
        &mut self,
        task: usize,
        event: &DragMoveEvent<DraggedTask>,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        // Every row gets each move event, so this runs a few times per move.
        drag.pointer = event.event.position;
        cx.notify();
        let dragged = drag.task;
        let pointer = event.event.position;
        if task == dragged || !event.bounds.contains(&pointer) {
            return;
        }
        let visible = self.visible();
        let (Some(from), Some(to)) = (
            visible.iter().position(|&i| i == dragged),
            visible.iter().position(|&i| i == task),
        ) else {
            return;
        };
        let middle = event.bounds.center().y;
        if (to > from && pointer.y < middle) || (to < from && pointer.y > middle) {
            return;
        }
        // Removing first shifts the tasks after `dragged`, so inserting at
        // `task` lands after it when moving down and before it when moving up.
        let moved = self.tasks.remove(dragged);
        self.tasks.insert(task, moved);
        if let Some(drag) = self.drag.as_mut() {
            drag.task = task;
        }
        self.cursor = to;
        self.hovered_delete = None;
        cx.notify();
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

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.unpin();
        let ks = &event.keystroke;
        let key = ks.key.as_str();

        let only_ctrl = ks.modifiers.control
            && !ks.modifiers.shift
            && !ks.modifiers.alt
            && !ks.modifiers.platform;
        if self.mode == Mode::New && only_ctrl && matches!(key, "j" | "k") {
            let len = self.visible().len();
            let index = self.new_task_index.min(len);
            self.new_task_index = if key == "j" {
                (index + 1).min(len)
            } else {
                index.saturating_sub(1)
            };
            self.list_scroll.scroll_to_item(self.new_task_index);
            cx.stop_propagation();
            cx.notify();
            return;
        }

        // Moves the cursor's task past its neighbour in the list; with a
        // filter on, any hidden tasks between them stay where they are.
        if self.mode == Mode::Normal && only_ctrl && matches!(key, "j" | "k") {
            let visible = self.visible();
            let target = if key == "j" {
                Some(self.cursor + 1)
            } else {
                self.cursor.checked_sub(1)
            };
            if let (Some(&from), Some((target, &to))) = (
                visible.get(self.cursor),
                target.and_then(|t| visible.get(t).map(|task| (t, task))),
            ) {
                self.tasks.swap(from, to);
                self.cursor = target;
                self.list_scroll.scroll_to_item(self.cursor);
            }
            self.show_cursor = true;
            cx.stop_propagation();
            cx.notify();
            return;
        }

        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }

        // While typing, keys go to the text field; only Esc is ours.
        if self.mode.is_typing() {
            if key == "escape" {
                self.enter_mode(self.mode_after_typing(), window, cx);
                cx.stop_propagation();
            }
            return;
        }

        let has_tasks = !self.visible().is_empty();
        match (key, ks.modifiers.shift) {
            ("j" | "down", false) => self.move_cursor(self.cursor + 1),
            ("k" | "up", false) => self.move_cursor(self.cursor.saturating_sub(1)),
            ("g", false) => self.move_cursor(0),
            ("g", true) => self.move_cursor(usize::MAX),
            ("i" | "a", false) if has_tasks && self.mode == Mode::Normal => {
                self.enter_mode(Mode::Edit, window, cx)
            }
            ("i", true) if has_tasks && self.mode == Mode::Normal => {
                self.enter_mode(Mode::Edit, window, cx);
                self.editor.update(cx, |editor, cx| editor.move_to(0, cx));
            }
            ("o", shift) => {
                // A new task isn't done, so it would vanish from this view.
                if self.filter == Filter::Done {
                    self.set_filter(Filter::All, window, cx);
                }
                let has_tasks = !self.visible().is_empty();
                self.new_task_index = match (has_tasks, shift) {
                    (false, _) => 0,
                    (true, true) => self.cursor,
                    (true, false) => self.cursor + 1,
                };
                self.list_scroll.scroll_to_item(self.new_task_index);
                self.enter_mode(Mode::New, window, cx);
            }
            (":", _) => self.enter_mode(Mode::Command, window, cx),
            ("v", _) if self.mode == Mode::Visual => self.enter_mode(Mode::Normal, window, cx),
            ("v", _) if has_tasks => self.enter_mode(Mode::Visual, window, cx),
            ("escape", _) => self.enter_mode(Mode::Normal, window, cx),
            ("x" | "space" | "enter", false) if has_tasks => {
                self.toggle_selection();
                self.enter_mode(Mode::Normal, window, cx);
            }
            ("d", false) if has_tasks => {
                self.delete_selection();
                self.enter_mode(Mode::Normal, window, cx);
            }
            _ => return,
        }
        self.show_cursor = true;
        // Mark the key as handled, so e.g. the `i` that switches to Edit mode
        // isn't also typed into the editor.
        cx.stop_propagation();
        cx.notify();
    }
}

fn key_hint(key: &'static str) -> impl IntoElement {
    div()
        .px_1p5()
        .h_5()
        .flex()
        .items_center()
        .justify_center()
        .pt(px(1.))
        .rounded_md()
        .border_2()
        .font_weight(FontWeight::BOLD)
        .border_color(rgb(surface::BORDER))
        .bg(rgb(surface::RAISED))
        .text_color(rgb(0xe6e6e6))
        .text_sm()
        .child(key)
}

fn checkbox(done: bool, line_height: Pixels) -> impl IntoElement {
    let checkbox = div()
        .size_5()
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .map(|d| {
            if done {
                d.bg(rgb(ACCENT)).child(
                    svg()
                        .path(CHECK_ICON)
                        .size_4()
                        .text_color(rgb(surface::BASE)),
                )
            } else {
                d.border_2().border_color(rgb(surface::BORDER_STRONG))
            }
        });
    // One text line tall, so the checkbox lines up with the first line of a
    // task that wraps.
    div()
        .flex_none()
        .h(line_height)
        .flex()
        .items_center()
        .child(checkbox)
}

impl Render for TodoApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A drag released outside the window never reaches `on_drop`.
        if !cx.has_active_drag() {
            self.drag = None;
        }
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
        let scroll_y = self.list_scroll.offset().y;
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
                let bounds = self.box_select_bounds(select, window);
                // The root sits at the window's origin, so window coordinates work.
                div()
                    .absolute()
                    .left(bounds.left())
                    .top(bounds.top())
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .rounded_sm()
                    .border_1()
                    .border_color(rgba(selection::BOX_BORDER))
                    .bg(rgba(selection::BOX))
            });

        let drag_preview = self.drag.as_ref().map(|drag| {
            let mut top = drag.pointer.y - drag.grab_offset.y;
            if top + drag.height > rows_bottom {
                top = rows_bottom - drag.height;
            }
            if top < rows_top {
                top = rows_top;
            }
            // The root sits at the window's origin, so window coordinates work.
            drag_preview(&self.tasks[drag.task], line_height)
                .absolute()
                .left(list_bounds.left())
                .top(top)
                .w(list_bounds.size.width)
        });

        // `i` indexes `tasks`; `position` is the row's place in the list.
        let items = visible.iter().enumerate().map(|(position, &i)| {
            let task = &self.tasks[i];
            let editing = self.mode == Mode::Edit && i == self.editing;
            // Clicks are handled by the whole row below, except in the row
            // being edited, which ignores them (they're for the editor).
            let checkbox = div()
                .id(("checkbox", i))
                .child(checkbox(task.done, line_height))
                .when(editing, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.tasks[i].done = !this.tasks[i].done;
                        cx.notify();
                    }))
                });
            let label = div()
                .flex_1()
                // Let the label shrink below its text width, so long tasks wrap.
                .min_w_0()
                .map(|d| {
                    if editing {
                        d.child(self.editor.clone())
                    } else {
                        d.child(task.text.clone())
                            .when(task.done, |d| d.line_through().text_color(rgb(0x7a7a7a)))
                    }
                });

            let delete = div()
                .id(("delete", i))
                .px_2()
                .rounded_md()
                .text_color(if self.hovered_delete == Some(i) {
                    rgb(0xe06c75)
                } else {
                    rgb(0xffffff)
                })
                // Hidden (but still taking up space, so the row doesn't shift)
                // until the pointer is over its row; always while it's edited.
                .invisible()
                .flex_none()
                .child("✕")
                .when(!editing, |d| {
                    d.group_hover(TASK_ROW, |style| style.visible())
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(0x4a2a2e)))
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            if *hovered {
                                this.hovered_delete = Some(i);
                            } else if this.hovered_delete == Some(i) {
                                this.hovered_delete = None;
                            }
                            cx.notify();
                        }))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            // Don't let the click reach the row, which would
                            // toggle the (now removed) task.
                            cx.stop_propagation();
                            // Finish any edit first: removing a task shifts the
                            // indexes.
                            if this.mode == Mode::Edit {
                                this.enter_mode(Mode::Normal, window, cx);
                            }
                            this.unpin();
                            this.tasks.remove(i);
                            this.clamp_cursor();
                            // The next task slides under the pointer; let its
                            // hover event decide whether it's highlighted.
                            this.hovered_delete = None;
                            cx.notify();
                        }))
                });

            // Every row has a border so the cursor's outline doesn't shift layout.
            let border: Hsla = if cursor_task == Some(i) {
                // Muted behind the command input, so it doesn't compete with it.
                if self.mode == Mode::Command {
                    rgb(surface::BORDER_MUTED).into()
                } else {
                    rgb(ACCENT).into()
                }
            } else {
                transparent_black()
            };

            let selected = self.in_visual_selection() && selection.contains(&position);
            let cursor_bar =
                !self.show_cursor && self.mode == Mode::Normal && position == self.cursor;
            div()
                // A Visual selection reads as one block: only its outer
                // corners are rounded.
                .map(|d| {
                    if selected {
                        d.when(position == selection.start, |d| d.rounded_t_lg())
                            .when(position + 1 == selection.end, |d| d.rounded_b_lg())
                    } else {
                        d.rounded_lg()
                    }
                })
                .id(("task", i))
                .group(TASK_ROW)
                // Not the row being edited: dragging there selects text.
                .when(!editing, |d| {
                    let this = cx.entity();
                    let height = self
                        .list_scroll
                        .bounds_for_item(position)
                        .map_or(line_height, |row| row.size.height);
                    d.on_drag(DraggedTask, move |_, grab_offset, window, cx| {
                        let drag = Drag {
                            task: i,
                            grab_offset,
                            pointer: window.mouse_position(),
                            height,
                        };
                        this.update(cx, |this, cx| this.start_drag(drag, window, cx));
                        cx.new(|_| NoDragPreview)
                    })
                })
                .on_drag_move(cx.listener(move |this, event, _, cx| this.drag_over(i, event, cx)))
                // The dragged task's own row stays as a faded placeholder.
                .when(self.drag.as_ref().is_some_and(|drag| drag.task == i), |d| {
                    d.opacity(0.4)
                })
                .flex()
                .items_start()
                .gap_3()
                .px_2()
                .py_1()
                .border_2()
                .border_color(border)
                .when(selected, |d| {
                    if self.mode == Mode::Command {
                        d.bg(rgba(selection::MUTED))
                    } else {
                        d.bg(rgba(selection::BG))
                    }
                })
                .cursor_pointer()
                .map(|d| {
                    if editing {
                        d.bg(rgb(surface::SUNKEN))
                    } else if selected {
                        d.hover(|style| style.bg(rgba(selection::HOVER)))
                    } else {
                        d.hover(|style| style.bg(rgb(surface::RAISED)))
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
                    if this.mode.is_typing() {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    if this.pinned != Some(i) {
                        this.unpin();
                    }
                    match event.click_count() {
                        1 => {
                            this.tasks[i].done = !this.tasks[i].done;
                            this.pinned = Some(i);
                            this.move_cursor_to_task(i);
                            this.show_cursor = false;
                        }
                        2 => {
                            // Undo the first click's toggle.
                            this.tasks[i].done = !this.tasks[i].done;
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
                .child(checkbox)
                .child(label)
                .child(delete)
        });

        let mut rows: Vec<AnyElement> = items.map(IntoElement::into_any_element).collect();
        if self.mode == Mode::New {
            let ghost_checkbox = div()
                .flex_none()
                .h(line_height)
                .flex()
                .items_center()
                .child(
                    div()
                        .size_5()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_sm()
                        .border_2()
                        .border_color(rgba(surface::BORDER_STRONG << 8 | 0x66))
                        .child(
                            div()
                                .size_2p5()
                                .rounded_xs()
                                .bg(rgb(ACCENT))
                                .with_animation(
                                    "adding-todo-pulse",
                                    Animation::new(Duration::from_millis(1500))
                                        .repeat()
                                        .with_easing(pulsating_between(0.2, 1.0)),
                                    |square, alpha| square.opacity(alpha),
                                ),
                        ),
                );
            let ghost = div()
                .rounded_lg()
                .flex()
                .items_start()
                .gap_3()
                .px_2()
                .py_1()
                .border_2()
                .border_color(transparent_black())
                // Keep focus in the input when clicking elsewhere on the row.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .child(ghost_checkbox)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        // 55% opacity.
                        .text_color(rgba(0xe6e6e68c))
                        .child(self.new_task_input.clone()),
                );
            rows.insert(
                self.new_task_index.min(rows.len()),
                ghost.into_any_element(),
            );
        }

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .px_2()
                    .child(APP_TITLE),
            )
            .child(
                div()
                    .flex()
                    .p_0p5()
                    .rounded_lg()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .children(Filter::ALL.map(|filter| {
                        let active = filter == self.filter;
                        let hovered = self.hovered_filter == Some(filter);
                        div()
                            .id(filter.label())
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .when(active, |d| d.bg(rgb(surface::RAISED)))
                            .text_color(if active || hovered {
                                rgb(0xffffff)
                            } else {
                                rgb(0x9a9a9a)
                            })
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.hovered_filter = Some(filter);
                                } else if this.hovered_filter == Some(filter) {
                                    this.hovered_filter = None;
                                }
                                cx.notify();
                            }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_filter(filter, window, cx)
                            }))
                            .child(filter.label())
                    })),
            );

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
            .text_color(rgb(0x7a7a7a))
            .map(|d| {
                if self.tasks.is_empty() {
                    d.child("No tasks yet. Press")
                        .child(key_hint("o"))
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
        let footer = div().flex().child(mode_indicator);

        let sidebar = div()
            .flex_none()
            .w(SIDEBAR_WIDTH)
            .h_full()
            .p(ROOT_PADDING)
            .flex()
            .flex_col()
            .gap_1()
            .bg(rgb(surface::SIDEBAR))
            .text_sm()
            .text_color(rgb(0x9a9a9a))
            .children(["Item1", "Item2", "Item3", "Item4"].map(|label| {
                div()
                    .id(label)
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(surface::RAISED)))
                    .child(label)
            }));

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            // Dropping anywhere ends a drag; the task has already moved.
            .on_drop(cx.listener(|this, _: &DraggedTask, _, cx| {
                this.drag = None;
                cx.notify();
            }))
            // Any click, on a task or not, hides the cursor's outline and
            // leaves Visual mode.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.show_cursor = false;
                    if this.mode == Mode::Visual {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    this.start_box_select(event.position);
                    cx.notify();
                }),
            )
            .relative()
            .size_full()
            .flex()
            .bg(rgb(surface::BASE))
            .font_family(FONT_FAMILY)
            .text_color(rgb(0xe6e6e6))
            .child(sidebar)
            // Three full-width bands, each centring its content at up to
            // CONTENT_MAX_WIDTH.
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .h(HEADER_HEIGHT)
                            .flex_none()
                            .flex()
                            .items_center()
                            .px(ROOT_PADDING)
                            .child(header.w_full().max_w(CONTENT_MAX_WIDTH).mx_auto()),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex_1()
                            // Lets the list shrink and scroll instead of growing this.
                            .min_h(px(0.))
                            .px(ROOT_PADDING)
                            .flex()
                            .child(
                                div()
                                    .id("tasks")
                                    .track_scroll(&self.list_scroll)
                                    .w_full()
                                    .max_w(CONTENT_MAX_WIDTH)
                                    .mx_auto()
                                    .py_3()
                                    .flex()
                                    .flex_col()
                                    .overflow_y_scroll()
                                    .children(rows)
                                    .when(visible.is_empty() && self.mode != Mode::New, |d| {
                                        d.child(empty_hint)
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(FOOTER_HEIGHT)
                            .flex_none()
                            .flex()
                            .items_center()
                            .px(ROOT_PADDING)
                            .child(footer.w_full().max_w(CONTENT_MAX_WIDTH).mx_auto()),
                    ),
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

fn main() {
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        cx.text_system()
            .add_fonts(FONTS.into_iter().map(Cow::Borrowed).collect())
            .expect("bundled fonts should load");
        text_input::bind_keys(cx);

        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(380.), px(500.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(APP_TITLE.into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| TodoApp::new(window, cx)),
        )
        .unwrap();
        cx.activate(true);
    });
}
