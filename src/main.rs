mod components;
mod theme;
mod views;

use std::borrow::Cow;
use std::ops::Range;
use std::time::{Duration, Instant};

use components::button::{Button, ButtonCommon, ButtonSize, ButtonVariant};
use components::checkbox::{CHECK_DURATION, checkbox};
use components::dropdown_menu::{DropdownMenu, dropdown_menu_divider};
use components::icon_button::IconButton;
use components::key_hint::key_hint;
use components::scroll_area::{EDGE_FADE, ScrollArea, ScrollbarVisibility};
use components::task_item::{
    drag_preview, group_drag_preview, new_task_item, task_item, task_text,
};
use components::text_input::{self, Edited, Submit, TextInput};
use gpui::{
    AnyElement, App, Application, AssetSource, Bounds, ClickEvent, Context, Corner, DispatchPhase,
    DragMoveEvent, Entity, FocusHandle, Focusable, FontWeight, Hsla, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollHandle, SharedString,
    Subscription, Task as GpuiTask, TitlebarOptions, Window, WindowBounds, WindowOptions, anchored,
    canvas, deferred, div, point, prelude::*, px, relative, rgb, rgba, size, transparent_black,
};
use theme::colors::{self, ACCENT, selection, surface, text};
use views::app_wrapper::app_wrapper;
use views::main_content::{
    ROOT_PADDING, main_content, main_content_footer, main_content_header, main_content_wrapper,
};
use views::sidebar::{SIDEBAR_ITEMS, sidebar, sidebar_width};

const APP_TITLE: &str = "Curie";

const CONTENT_MAX_WIDTH: Pixels = px(720.);

/// How long after a click a second one still makes a double-click; gpui's
/// own constant on Linux, which it doesn't export.
const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(400);

const FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/Roboto-Regular.ttf"),
    include_bytes!("../assets/fonts/Roboto-Bold.ttf"),
];

const CHECK_ICON: &str = "check.svg";
const ELLIPSIS_ICON: &str = "ellipsis-vertical.svg";
/// Stands in where a real icon will go.
const PLACEHOLDER_ICON: &str = "placeholder.svg";

/// Serves the SVGs that `svg().path(...)` loads, embedded in the binary.
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            CHECK_ICON => Some(Cow::Borrowed(include_bytes!("../assets/check.svg"))),
            ELLIPSIS_ICON => Some(Cow::Borrowed(include_bytes!(
                "../assets/ellipsis-vertical.svg"
            ))),
            PLACEHOLDER_ICON => Some(Cow::Borrowed(include_bytes!("../assets/placeholder.svg"))),
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![
            CHECK_ICON.into(),
            ELLIPSIS_ICON.into(),
            PLACEHOLDER_ICON.into(),
        ])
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
    /// The keys move through the sidebar's items.
    Switch,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Edit => "EDIT",
            Mode::Visual => "VISUAL",
            Mode::New => "NEW",
            Mode::Command => "COMMAND",
            Mode::Switch => "SWITCH",
        }
    }

    fn color(self) -> u32 {
        match self {
            Mode::Normal => colors::NORMAL_MODE,
            Mode::Edit => colors::EDIT_MODE,
            Mode::Visual => colors::VISUAL_MODE,
            Mode::New => colors::NEW_MODE,
            Mode::Command => colors::COMMAND_MODE,
            Mode::Switch => colors::SWITCH_MODE,
        }
    }

    fn text_color(self) -> u32 {
        match self {
            Mode::Normal | Mode::Command => text::PRIMARY,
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
    completed_at: Option<Instant>,
}

impl Task {
    fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            done: false,
            completed_at: None,
        }
    }

    fn set_done(&mut self, done: bool) {
        if done && !self.done {
            self.completed_at = Some(Instant::now());
        }
        self.done = done;
    }

    fn toggle_done(&mut self) {
        self.set_done(!self.done);
    }

    /// Completed recently enough that its checkmark is still drawing in.
    fn just_completed(&self) -> bool {
        self.done
            && self
                .completed_at
                .is_some_and(|at| at.elapsed() < CHECK_DURATION)
    }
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
    /// Where it was pressed, on screen at the time: see `start`.
    start: Point<Pixels>,
    /// The list's scroll offset when it was pressed.
    start_scroll: Pixels,
    current: Point<Pixels>,
    /// Set once the pointer has moved far enough, so a plain click on empty
    /// space doesn't select anything.
    active: bool,
    /// When the list last scrolled for the box, to scroll by the time since.
    scrolled_at: Option<Instant>,
}

impl BoxSelect {
    /// Where it was pressed, on screen now: it moves with the list as the list
    /// scrolls, so it can be off-screen.
    fn start(&self, scroll: Pixels) -> Point<Pixels> {
        point(self.start.x, self.start.y + scroll - self.start_scroll)
    }
}

/// How close to the list's top or bottom a dragged task or selection box
/// starts scrolling it.
const DRAG_SCROLL_EDGE: Pixels = px(40.);
/// The fastest the list scrolls for them, in pixels a second: reached
/// `DRAG_SCROLL_EDGE` past the list's edge.
const DRAG_SCROLL_SPEED: f32 = 1000.;

/// How far the pointer has to move before a press becomes a selection box.
const BOX_SELECT_THRESHOLD: f32 = 4.;

fn clamp_px(value: Pixels, low: Pixels, high: Pixels) -> Pixels {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// How far the list is scrolled, as the next layout will have it. A wheel
/// scroll moves the offset past the ends until layout clamps it: read raw,
/// anything placed by it (the selection box, rows' bounds) jumps for a frame.
fn scroll_y(list: &ScrollHandle) -> Pixels {
    clamp_px(list.offset().y, -list.max_offset().height, px(0.))
}

/// Scrolls the list the least it takes to keep `row` (in the list's
/// unscrolled layout) clear of its faded edges, so there's room to see what
/// comes next. Rows near the ends stop where the list stops scrolling.
fn reveal_row(list: &ScrollHandle, row: Bounds<Pixels>) {
    let view = list.bounds();
    // The top wins for a row too tall to clear both.
    let y = scroll_y(list)
        .min(view.bottom() - EDGE_FADE - row.bottom())
        .max(view.top() + EDGE_FADE - row.top());
    list.set_offset(point(
        list.offset().x,
        clamp_px(y, -list.max_offset().height, px(0.)),
    ));
}

/// Where the list's row `from` lands once swapped with its neighbour `to`,
/// from their last layout: together they still span the same space.
fn swapped_row(list: &ScrollHandle, from: usize, to: usize) -> Option<Bounds<Pixels>> {
    let (row, other) = (list.bounds_for_item(from)?, list.bounds_for_item(to)?);
    let top = if to > from {
        other.bottom() - row.size.height
    } else {
        other.top()
    };
    Some(Bounds::new(point(row.origin.x, top), row.size))
}

/// For a drag held at `y`: if it's near or past the list's top or bottom,
/// scrolls the list that way, faster the further out it is. Called every
/// frame; `scrolled_at` keeps the time between calls. Returns whether it
/// scrolled (or just started), so whether to call again next frame.
fn scroll_list_at_edge(list: &ScrollHandle, y: Pixels, scrolled_at: &mut Option<Instant>) -> bool {
    let bounds = list.bounds();
    let (direction, depth) = if y < bounds.top() + DRAG_SCROLL_EDGE {
        (1., bounds.top() + DRAG_SCROLL_EDGE - y)
    } else if y > bounds.bottom() - DRAG_SCROLL_EDGE {
        (-1., y - (bounds.bottom() - DRAG_SCROLL_EDGE))
    } else {
        *scrolled_at = None;
        return false;
    };
    let offset = list.offset();
    let max = list.max_offset().height;
    let at_end = if direction > 0. {
        offset.y >= px(0.)
    } else {
        offset.y <= -max
    };
    if at_end {
        *scrolled_at = None;
        return false;
    }

    let now = Instant::now();
    // Capped, so a long gap between frames doesn't jump. The first frame only
    // starts the clock.
    let elapsed = scrolled_at.map_or(0., |at| (now - at).as_secs_f32().min(0.05));
    let speed = DRAG_SCROLL_SPEED * (depth / (DRAG_SCROLL_EDGE * 2.)).min(1.);
    let target = clamp_px(offset.y + px(direction * speed * elapsed), -max, px(0.));
    *scrolled_at = Some(now);
    list.set_offset(point(offset.x, target));
    true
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
    /// When the list last scrolled for the drag, to scroll by the time since.
    scrolled_at: Option<Instant>,
    /// Set when the whole Visual selection is dragged. Then
    /// `grab_offset` and `height` are the whole selection's.
    group: Option<GroupDrag>,
}

/// Where a dragged selection's rows are, kept by hand: the list's layout lags
/// a frame behind the moves, and more than one pointer move can come in a
/// frame.
struct GroupDrag {
    /// Each listed task's row height, in list order, moved along with them.
    heights: Vec<Pixels>,
    /// The first row's top, in the list's unscrolled layout. Rows touch, so
    /// the rest follow from the heights.
    rows_top: Pixels,
}

impl GroupDrag {
    fn row_top(&self, position: usize, scroll: Pixels) -> Pixels {
        self.rows_top + scroll + self.heights[..position].iter().fold(px(0.), |a, &b| a + b)
    }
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
                    this.tasks.insert(index, Task::new(text));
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
            sidebar_compact: false,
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

    fn in_visual_selection(&self) -> bool {
        self.mode == Mode::Visual || (self.mode == Mode::Command && self.command_from_visual)
    }

    /// Whether a Visual selection spans more than one task, so the cursor's
    /// menu acts on them all.
    fn selecting_many(&self) -> bool {
        self.in_visual_selection() && self.selection().len() > 1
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
        match self.list_scroll.bounds_for_item(self.cursor) {
            Some(row) => reveal_row(&self.list_scroll, row),
            None => self.list_scroll.scroll_to_item(self.cursor),
        }
    }

    /// Scrolls to the row at `from` after it swaps places with `to`.
    fn reveal_swapped_row(&self, from: usize, to: usize) {
        match swapped_row(&self.list_scroll, from, to) {
            Some(row) => reveal_row(&self.list_scroll, row),
            None => self.list_scroll.scroll_to_item(to),
        }
    }

    fn clamp_cursor(&mut self) {
        let last = self.visible().len().saturating_sub(1);
        self.cursor = self.cursor.min(last);
        self.visual_anchor = self.visual_anchor.min(last);
    }

    /// Marks the selected tasks done, or undone if they all already are.
    fn toggle_selection(&mut self) {
        let all_done = self.selected_tasks().iter().all(|&i| self.tasks[i].done);
        self.set_selection_done(!all_done);
    }

    fn set_selection_done(&mut self, done: bool) {
        for i in self.selected_tasks() {
            self.tasks[i].set_done(done);
        }
        // Changed tasks may have left the filtered list.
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
        let scroll_y = scroll_y(&self.list_scroll);
        (0..self.visible().len())
            .filter_map(|position| self.list_scroll.bounds_for_item(position))
            .map(|mut bounds| {
                bounds.origin.y += scroll_y;
                bounds
            })
            .collect()
    }

    /// The selection box, kept inside the main band: the full-width band
    /// around the list. The list fills the band's height. Its start moves with
    /// the list as it scrolls, so with `visible_only` false it can reach past
    /// the band's top or bottom, to rows scrolled out of view.
    fn box_select_bounds(
        &self,
        select: &BoxSelect,
        visible_only: bool,
        window: &Window,
    ) -> Bounds<Pixels> {
        let list = self.list_scroll.bounds();
        let left = sidebar_width(self.sidebar_compact);
        let right = window.viewport_size().width;
        let (top, bottom) = (list.top(), list.bottom());
        let clamp = |point: Point<Pixels>, clamp_y: bool| {
            Point::new(
                clamp_px(point.x, left, right),
                if clamp_y {
                    clamp_px(point.y, top, bottom)
                } else {
                    point.y
                },
            )
        };
        let start = select.start(scroll_y(&self.list_scroll));
        let (a, b) = (clamp(start, visible_only), clamp(select.current, true));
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
        let in_list_band = position.x >= sidebar_width(self.sidebar_compact)
            && position.y >= list.top()
            && position.y <= list.bottom();
        let on_row = self.row_bounds().iter().any(|row| row.contains(&position));
        if self.mode == Mode::Normal && self.drag.is_none() && in_list_band && !on_row {
            self.box_select = Some(BoxSelect {
                start: position,
                start_scroll: scroll_y(&self.list_scroll),
                current: position,
                active: false,
                scrolled_at: None,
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
        let downward = select.current.y >= select.start(scroll_y(&self.list_scroll)).y;
        let bounds = self.box_select_bounds(self.box_select.as_ref().unwrap(), false, window);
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

    /// The listed task whose row is at `point`, on screen.
    fn row_at(&self, point: Point<Pixels>) -> Option<usize> {
        self.row_bounds()
            .iter()
            .position(|row| row.contains(&point))
    }

    /// Whether a press at `point` is on the Visual selection, which it may
    /// then drag.
    fn grabs_selection(&self, point: Point<Pixels>) -> bool {
        self.mode == Mode::Visual
            && self
                .row_at(point)
                .is_some_and(|position| self.selection().contains(&position))
    }

    /// Starts dragging task `task`, grabbed `grab_offset` into its row; or,
    /// if it's in the Visual selection, the whole selection.
    fn start_drag(
        &mut self,
        task: usize,
        grab_offset: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.unpin();
        let visible = self.visible();
        let Some(position) = visible.iter().position(|&i| i == task) else {
            return;
        };
        let heights: Vec<Pixels> = (0..visible.len())
            .filter_map(|p| self.list_scroll.bounds_for_item(p))
            .map(|row| row.size.height)
            .collect();
        let rows_top = self.list_scroll.bounds_for_item(0).map(|row| row.top());
        let selection = self.selection();
        let group = self.mode == Mode::Visual
            && selection.contains(&position)
            && heights.len() == visible.len();
        let mut drag = Drag {
            task,
            grab_offset,
            pointer: window.mouse_position(),
            height: heights
                .get(position)
                .copied()
                .unwrap_or(window.line_height()),
            scrolled_at: None,
            group: None,
        };
        if let (true, Some(rows_top)) = (group, rows_top) {
            let sum = |rows: &[Pixels]| rows.iter().fold(px(0.), |a, &b| a + b);
            drag.grab_offset.y += sum(&heights[selection.start..position]);
            drag.height = sum(&heights[selection.clone()]);
            drag.group = Some(GroupDrag { heights, rows_top });
        } else {
            if self.mode != Mode::Normal {
                self.enter_mode(Mode::Normal, window, cx);
            }
            self.move_cursor_to_task(task);
        }
        self.drag = Some(drag);
        self.show_cursor = false;
        cx.notify();
    }

    fn drag_moved(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.pointer = pointer;
        self.reorder_drag(pointer);
        cx.notify();
    }

    /// Moves the dragged task into the place of the row under the pointer,
    /// once the pointer is past that row's middle. Waiting for the middle keeps
    /// rows of different heights from swapping back and forth under it.
    ///
    /// Above or below the rows on screen, the pointer counts as over the
    /// nearest one, so a task dragged past the list's edge follows the rows
    /// scrolling in.
    fn reorder_drag(&mut self, pointer: Point<Pixels>) {
        if self.drag.as_ref().is_some_and(|drag| drag.group.is_some()) {
            self.reorder_group_drag(pointer);
            return;
        }
        let Some(dragged) = self.drag.as_ref().map(|drag| drag.task) else {
            return;
        };
        let rows = self.row_bounds();
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            return;
        };
        let list = self.list_scroll.bounds();
        let top = if first.top() > list.top() {
            first.top()
        } else {
            list.top()
        };
        let bottom = if last.bottom() < list.bottom() {
            last.bottom()
        } else {
            list.bottom()
        };
        let y = clamp_px(pointer.y, top, bottom - px(1.));

        let visible = self.visible();
        let Some(from) = visible.iter().position(|&i| i == dragged) else {
            return;
        };
        let Some(to) = rows
            .iter()
            .position(|row| y >= row.top() && y < row.bottom())
        else {
            return;
        };
        let middle = rows[to].center().y;
        if to == from || (to > from && y < middle) || (to < from && y > middle) {
            return;
        }
        // Removing first shifts the tasks after `dragged`, so inserting at
        // `task` lands after it when moving down and before it when moving up.
        let task = visible[to];
        let moved = self.tasks.remove(dragged);
        self.tasks.insert(task, moved);
        if let Some(drag) = self.drag.as_mut() {
            drag.task = task;
        }
        self.cursor = to;
    }

    /// Moves a dragged selection past the row above or below it, once its copy
    /// (kept inside the rows on screen, as drawn) covers that row's middle.
    /// Measuring from the selection's edges keeps a tall neighbour from
    /// swapping back right away.
    fn reorder_group_drag(&mut self, pointer: Point<Pixels>) {
        let scroll = scroll_y(&self.list_scroll);
        let list = self.list_scroll.bounds();
        loop {
            let Some(drag) = self.drag.as_ref() else {
                return;
            };
            let Some(group) = drag.group.as_ref() else {
                return;
            };
            let len = group.heights.len();
            let rows_top = group.row_top(0, scroll);
            let rows_bottom = group.row_top(len, scroll);
            let mut top = pointer.y - drag.grab_offset.y;
            if top + drag.height > rows_bottom.min(list.bottom()) {
                top = rows_bottom.min(list.bottom()) - drag.height;
            }
            if top < rows_top.max(list.top()) {
                top = rows_top.max(list.top());
            }
            let middle =
                |position: usize| group.row_top(position, scroll) + group.heights[position] / 2.;
            let selection = self.selection();
            let down = if selection.end < len && top + drag.height > middle(selection.end) {
                true
            } else if selection.start > 0 && top < middle(selection.start - 1) {
                false
            } else {
                return;
            };
            self.shift_selection(down);
        }
    }

    /// Moves the selection one row down (or up) the list, past the task next
    /// to it; with a filter on, hidden tasks between them stay where they are.
    fn shift_selection(&mut self, down: bool) {
        let visible = self.visible();
        let selection = self.selection();
        let rows = if down {
            selection.start..selection.end + 1
        } else {
            selection.start - 1..selection.end
        };
        // Swaps the neighbour past each selected task in turn.
        let slots = &visible[rows.clone()];
        if down {
            for pair in slots.windows(2).rev() {
                self.tasks.swap(pair[0], pair[1]);
            }
        } else {
            for pair in slots.windows(2) {
                self.tasks.swap(pair[0], pair[1]);
            }
        }
        if let Some(group) = self.drag.as_mut().and_then(|drag| drag.group.as_mut()) {
            if down {
                group.heights[rows].rotate_right(1);
            } else {
                group.heights[rows].rotate_left(1);
            }
        }
        let step = |position: &mut usize| {
            if down {
                *position += 1;
            } else {
                *position -= 1;
            }
        };
        step(&mut self.cursor);
        // Outside Visual mode it's left over, and may be at either end.
        if self.in_visual_selection() {
            step(&mut self.visual_anchor);
        }
    }

    /// Scrolls the list while a dragged task is held at its top or bottom,
    /// keeping the task under the pointer as rows scroll in.
    fn scroll_for_drag(&mut self, window: &mut Window) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        if scroll_list_at_edge(&self.list_scroll, drag.pointer.y, &mut drag.scrolled_at) {
            let pointer = drag.pointer;
            self.reorder_drag(pointer);
            window.request_animation_frame();
        }
    }

    /// Scrolls the list while a selection box is held at its top or bottom,
    /// growing the selection as rows scroll in.
    fn scroll_for_box_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(select) = self.box_select.as_mut().filter(|select| select.active) else {
            return;
        };
        if scroll_list_at_edge(&self.list_scroll, select.current.y, &mut select.scrolled_at) {
            // Not while rendering: it can change the mode. With the pointer
            // as it is then: mouse moves may have come in since.
            cx.on_next_frame(window, |this, window, cx| {
                if let Some(pointer) = this.box_select.as_ref().map(|select| select.current) {
                    this.update_box_select(pointer, window, cx)
                }
            });
            window.request_animation_frame();
        }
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

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Any key closes a task's menu; Esc does nothing else.
        if self.task_menu.take().is_some() {
            cx.notify();
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                return;
            }
        }
        self.unpin();
        let ks = &event.keystroke;
        let key = ks.key.as_str();

        let only_ctrl = ks.modifiers.control
            && !ks.modifiers.shift
            && !ks.modifiers.alt
            && !ks.modifiers.platform;
        if only_ctrl && key == "s" {
            let mode = if self.mode == Mode::Switch {
                Mode::Normal
            } else {
                Mode::Switch
            };
            self.enter_mode(mode, window, cx);
            cx.stop_propagation();
            return;
        }
        if self.mode == Mode::New && only_ctrl && matches!(key, "j" | "k") {
            let len = self.visible().len();
            let index = self.new_task_index.min(len);
            self.new_task_index = if key == "j" {
                (index + 1).min(len)
            } else {
                index.saturating_sub(1)
            };
            self.reveal_swapped_row(index, self.new_task_index);
            self.moved_at = Some(Instant::now());
            cx.stop_propagation();
            cx.notify();
            return;
        }

        // Moves the selection (in Normal mode, the cursor's task) past its
        // neighbour in the list.
        if matches!(self.mode, Mode::Normal | Mode::Visual) && only_ctrl && matches!(key, "j" | "k")
        {
            let down = key == "j";
            let selection = self.selection();
            let neighbour = if down {
                Some(selection.end).filter(|&n| n < self.visible().len())
            } else {
                selection.start.checked_sub(1)
            };
            if let Some(neighbour) = neighbour {
                // The row leading the way swaps with the neighbour.
                let leading = if down {
                    selection.end - 1
                } else {
                    selection.start
                };
                self.reveal_swapped_row(leading, neighbour);
                self.shift_selection(down);
            }
            self.moved_at = Some(Instant::now());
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

        if self.mode == Mode::Switch {
            let last = SIDEBAR_ITEMS.len() - 1;
            match (key, ks.modifiers.shift) {
                ("j" | "down", false) => self.sidebar_cursor = (self.sidebar_cursor + 1).min(last),
                ("k" | "up", false) => self.sidebar_cursor = self.sidebar_cursor.saturating_sub(1),
                ("g", false) => self.sidebar_cursor = 0,
                ("g", true) => self.sidebar_cursor = last,
                ("enter" | "space", false) => {
                    self.select_sidebar_item(self.sidebar_cursor, window, cx)
                }
                ("escape", _) => self.enter_mode(Mode::Normal, window, cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }

        let has_tasks = !self.visible().is_empty();
        match (key, ks.modifiers.shift) {
            ("j" | "down", false) => {
                self.move_cursor(self.cursor + 1);
                self.moved_at = Some(Instant::now());
            }
            ("k" | "up", false) => {
                self.move_cursor(self.cursor.saturating_sub(1));
                self.moved_at = Some(Instant::now());
            }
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

impl TodoApp {
    /// The actions for task `i`, opened from its row's ⋮ button; or, while
    /// several tasks are selected, for all of them.
    fn task_menu(&self, i: usize, cx: &mut Context<Self>) -> DropdownMenu {
        if self.selecting_many() {
            return self.selection_menu(cx);
        }
        DropdownMenu::new("task-menu")
            .child(
                Button::new("edit", "Edit")
                    .ghost(true)
                    .full_width(true)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.task_menu = None;
                        if this.mode != Mode::Normal {
                            this.enter_mode(Mode::Normal, window, cx);
                        }
                        this.unpin();
                        this.move_cursor_to_task(i);
                        this.enter_mode(Mode::Edit, window, cx);
                        this.editor
                            .update(cx, |editor, cx| editor.select_all_text(cx));
                        cx.notify();
                    })),
            )
            .child(dropdown_menu_divider())
            .child(
                Button::new("delete", "Delete")
                    .variant(ButtonVariant::Danger)
                    .ghost(true)
                    .full_width(true)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.task_menu = None;
                        // Finish any edit or selection first: removing a task
                        // shifts the indexes.
                        if this.mode != Mode::Normal {
                            this.enter_mode(Mode::Normal, window, cx);
                        }
                        this.unpin();
                        this.tasks.remove(i);
                        this.clamp_cursor();
                        cx.notify();
                    })),
            )
    }

    fn selection_menu(&self, cx: &mut Context<Self>) -> DropdownMenu {
        DropdownMenu::new("selection-menu")
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(rgb(text::SECONDARY))
                    .font_weight(FontWeight::BOLD)
                    .child(format!("{} selected", self.selection().len())),
            )
            .child(self.mark_selection_button(true, cx))
            .child(self.mark_selection_button(false, cx))
            .child(dropdown_menu_divider())
            .child(
                Button::new("delete", "Delete")
                    .variant(ButtonVariant::Danger)
                    .ghost(true)
                    .full_width(true)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.task_menu = None;
                        this.unpin();
                        this.delete_selection();
                        this.enter_mode(Mode::Normal, window, cx);
                        cx.notify();
                    })),
            )
    }

    fn mark_selection_button(&self, done: bool, cx: &mut Context<Self>) -> Button {
        let (id, label) = if done {
            ("mark-done", "Mark as Done")
        } else {
            ("mark-in-progress", "Mark as In Progress")
        };
        Button::new(id, label)
            .ghost(true)
            .full_width(true)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.task_menu = None;
                this.unpin();
                this.set_selection_done(done);
                this.enter_mode(Mode::Normal, window, cx);
                cx.notify();
            }))
    }
}

impl Render for TodoApp {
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
                .child(checkbox(task.done, task.just_completed(), line_height))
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
                task_text(task.text.clone(), task.done).into_any_element()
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
                        d.bg(rgba(selection::MUTED))
                    } else {
                        d.bg(rgba(selection::BG))
                    }
                })
                .cursor_pointer()
                .map(|d| {
                    if editing {
                        d.bg(rgb(surface::SUNKEN))
                    } else if muted {
                        d.bg(rgba(selection::MUTED))
                            .hover(|style| style.bg(rgba(selection::MUTED)))
                    } else if selected {
                        d.hover(|style| style.bg(rgba(selection::HOVER)))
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
                let count = self
                    .tasks
                    .iter()
                    .filter(|task| filter.matches(task))
                    .count();
                // The mode indicator's box, so the two match.
                div()
                    .id(filter.label())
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
                    .child(filter.label())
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

/// A row of the task list: the list spans the band, its rows the column the
/// header and footer use.
fn in_column<E: Styled>(row: E) -> E {
    row.w_full().max_w(CONTENT_MAX_WIDTH).mx_auto()
}

fn sample_tasks() -> Vec<Task> {
    const TEXTS: [&str; 30] = [
        "Lorem ipsum dolor sit amet",
        "Consectetur adipiscing elit",
        "Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua",
        "Ut enim ad minim veniam",
        "Quis nostrud exercitation ullamco laboris",
        "Nisi ut aliquip ex ea commodo consequat",
        "Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur",
        "Excepteur sint occaecat cupidatat non proident",
        "Sunt in culpa qui officia deserunt mollit anim id est laborum",
        "Curabitur pretium tincidunt lacus",
        "Nulla gravida orci a odio",
        "Nullam varius, turpis et commodo pharetra, est eros bibendum elit, nec luctus magna felis sollicitudin mauris",
        "Integer in mauris eu nibh euismod gravida",
        "Duis ac tellus et risus vulputate vehicula",
        "Donec lobortis risus a elit",
        "Etiam tempor",
        "Ut ullamcorper, ligula eu tempor congue, eros est euismod turpis",
        "Id tincidunt sapien risus a quam",
        "Maecenas fermentum consequat mi",
        "Donec fermentum, pellentesque malesuada nulla a mi",
        "Duis sapien sem, aliquet nec, commodo eget, consequat quis, neque",
        "Aliquam faucibus, elit ut dictum aliquet",
        "Felis nisl adipiscing sapien, sed malesuada diam lacus eget erat",
        "Cras mollis scelerisque nunc",
        "Nullam arcu",
        "Aliquam consequat",
        "Curabitur augue lorem, dapibus quis, laoreet et, pretium ac, nisi",
        "Aenean magna nisl, mollis quis, molestie eu, feugiat in, orci",
        "In hac habitasse platea dictumst",
        "Fusce convallis, mauris imperdiet gravida bibendum",
    ];
    TEXTS
        .iter()
        .enumerate()
        .map(|(i, text)| Task {
            done: i % 3 == 2,
            ..Task::new(*text)
        })
        .collect()
}
