mod text_input;

use std::borrow::Cow;
use std::ops::Range;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, Application, Bounds, Context, Entity, FocusHandle,
    Focusable, FontWeight, Hsla, KeyDownEvent, MouseButton, Pixels, ScrollHandle, Subscription,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::*, pulsating_between, px,
    rgb, rgba, size, transparent_black,
};
use text_input::{Submit, TextInput};

const APP_TITLE: &str = "Curie";

const FONT_FAMILY: &str = "Roboto";
const FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/Roboto-Regular.ttf"),
    include_bytes!("../assets/fonts/Roboto-Bold.ttf"),
];

pub const ACCENT: u32 = 0x90ff40;

const HOVER_COLOR: u32 = 0x2c2c2c;

const NORMAL_MODE_COLOR: u32 = HOVER_COLOR;
const EDIT_MODE_COLOR: u32 = ACCENT;
const VISUAL_MODE_COLOR: u32 = 0xc678dd;
const NEW_MODE_COLOR: u32 = 0xe5c07b;
const COMMAND_MODE_COLOR: u32 = 0x56b6c2;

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
            Mode::Normal => NORMAL_MODE_COLOR,
            Mode::Edit => EDIT_MODE_COLOR,
            Mode::Visual => VISUAL_MODE_COLOR,
            Mode::New => NEW_MODE_COLOR,
            Mode::Command => COMMAND_MODE_COLOR,
        }
    }

    fn text_color(self) -> u32 {
        match self {
            Mode::Normal => 0xe6e6e6,
            _ => 0x1e1e1e,
        }
    }

    fn is_typing(self) -> bool {
        matches!(self, Mode::Edit | Mode::New | Mode::Command)
    }
}

struct Task {
    text: String,
    done: bool,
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
    /// The highlighted task in Normal/Visual mode, and the one being edited
    /// in Edit mode.
    cursor: usize,
    /// Where the Visual selection started; it spans from here to `cursor`.
    visual_anchor: usize,
    list_scroll: ScrollHandle,
    /// Where the ghost row sits, and so where the next new task is inserted.
    new_task_index: usize,
    /// Index of the task whose delete button is under the pointer. Tracked by
    /// hand because gpui's `.hover()` can't change text color: text is laid out
    /// before hover state is known, so only paint-time styles (like the
    /// background) react to it.
    hovered_delete: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl TodoApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let new_task_input = cx.new(|cx| TextInput::new("New task", cx).plain());
        let command_input = cx.new(|cx| TextInput::new("Type a command…", cx));
        let editor = cx.new(|cx| TextInput::new("Task", cx).plain());
        let new_task_focus = new_task_input.focus_handle(cx);
        let command_focus = command_input.focus_handle(cx);

        let _subscriptions = vec![
            // Enter in the ghost row adds a task; the ghost stays so several
            // can be added in a row.
            cx.subscribe(&new_task_input, |this, input, Submit(text), cx| {
                let text = text.trim();
                if !text.is_empty() {
                    let index = this.new_task_index.min(this.tasks.len());
                    this.tasks.insert(
                        index,
                        Task {
                            text: text.to_owned(),
                            done: false,
                        },
                    );
                    this.cursor = index;
                    // The next one goes below this one, like Vim's o/O.
                    this.new_task_index = index + 1;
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
                    this.enter_mode(Mode::Normal, window, cx);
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
                    this.mode = Mode::Normal;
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
            cursor: 0,
            visual_anchor: 0,
            list_scroll: ScrollHandle::new(),
            new_task_index: 0,
            hovered_delete: None,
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
                let Some(task) = self.tasks.get(self.cursor) else {
                    return;
                };
                let text = task.text.clone();
                self.editor
                    .update(cx, |editor, cx| editor.set_text(text, cx));
                window.focus(&self.editor.focus_handle(cx));
            }
            Mode::New => window.focus(&self.new_task_input.focus_handle(cx)),
            Mode::Command => window.focus(&self.command_input.focus_handle(cx)),
            Mode::Normal | Mode::Visual => window.focus(&self.focus_handle),
        }
        if mode == Mode::Visual {
            self.visual_anchor = self.cursor;
        }
        self.mode = mode;
        cx.notify();
    }

    /// Emptying the text keeps the old text rather than deleting the task.
    fn save_edit(&mut self, cx: &App) {
        if self.mode != Mode::Edit {
            return;
        }
        let text = self.editor.read(cx).text().trim();
        if let Some(task) = self.tasks.get_mut(self.cursor)
            && !text.is_empty()
        {
            task.text = text.to_owned();
        }
    }

    /// The tasks that Normal/Visual commands act on.
    fn selection(&self) -> Range<usize> {
        if self.tasks.is_empty() {
            return 0..0;
        }
        match self.mode {
            Mode::Visual => {
                self.cursor.min(self.visual_anchor)..self.cursor.max(self.visual_anchor) + 1
            }
            _ => self.cursor..self.cursor + 1,
        }
    }

    fn move_cursor(&mut self, index: usize) {
        self.cursor = index.min(self.tasks.len().saturating_sub(1));
        self.list_scroll.scroll_to_item(self.cursor);
    }

    fn clamp_cursor(&mut self) {
        let last = self.tasks.len().saturating_sub(1);
        self.cursor = self.cursor.min(last);
        self.visual_anchor = self.visual_anchor.min(last);
    }

    /// Marks the selected tasks done, or undone if they all already are.
    fn toggle_selection(&mut self) {
        let range = self.selection();
        let all_done = self.tasks[range.clone()].iter().all(|t| t.done);
        for task in &mut self.tasks[range] {
            task.done = !all_done;
        }
    }

    fn delete_selection(&mut self) {
        let range = self.selection();
        self.cursor = range.start;
        self.tasks.drain(range);
        self.clamp_cursor();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let key = ks.key.as_str();

        let only_ctrl = ks.modifiers.control
            && !ks.modifiers.shift
            && !ks.modifiers.alt
            && !ks.modifiers.platform;
        if self.mode == Mode::New && only_ctrl && matches!(key, "j" | "k") {
            let index = self.new_task_index.min(self.tasks.len());
            self.new_task_index = if key == "j" {
                (index + 1).min(self.tasks.len())
            } else {
                index.saturating_sub(1)
            };
            self.list_scroll.scroll_to_item(self.new_task_index);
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
                self.enter_mode(Mode::Normal, window, cx);
                cx.stop_propagation();
            }
            return;
        }

        let has_tasks = !self.tasks.is_empty();
        match (key, ks.modifiers.shift) {
            ("j" | "down", false) => self.move_cursor(self.cursor + 1),
            ("k" | "up", false) => self.move_cursor(self.cursor.saturating_sub(1)),
            ("g", false) => self.move_cursor(0),
            ("g", true) => self.move_cursor(usize::MAX),
            ("i" | "a", false) if has_tasks && self.mode == Mode::Normal => {
                self.enter_mode(Mode::Edit, window, cx)
            }
            ("o", shift) => {
                self.new_task_index = match (has_tasks, shift) {
                    (false, _) => 0,
                    (true, true) => self.cursor,
                    (true, false) => self.cursor + 1,
                };
                self.list_scroll.scroll_to_item(self.new_task_index);
                self.enter_mode(Mode::New, window, cx);
            }
            (":", _) => self.enter_mode(Mode::Command, window, cx),
            ("v", false) if self.mode == Mode::Visual => self.enter_mode(Mode::Normal, window, cx),
            ("v", false) if has_tasks => self.enter_mode(Mode::Visual, window, cx),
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
        // Mark the key as handled, so e.g. the `i` that switches to Edit mode
        // isn't also typed into the editor.
        cx.stop_propagation();
        cx.notify();
    }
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
                d.bg(rgb(ACCENT)).text_color(rgb(0x1e1e1e)).child("✓")
            } else {
                d.border_1().border_color(rgb(0x8a8a8a))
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
        let line_height = window.line_height();
        let remaining = self.tasks.iter().filter(|t| !t.done).count();
        let show_cursor = self.mode != Mode::New && !self.tasks.is_empty();
        let selection = self.selection();

        let items = self.tasks.iter().enumerate().map(|(i, task)| {
            // Display only: clicks are handled by the whole row below.
            let checkbox = checkbox(task.done, line_height);

            let editing = self.mode == Mode::Edit && i == self.cursor;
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
                // Hidden (but still taking up space, so the row doesn't shift)
                // until the pointer is over its row.
                .invisible()
                .group_hover(TASK_ROW, |style| style.visible())
                .flex_none()
                .child("✕")
                .on_click(cx.listener(move |this, _, window, cx| {
                    // Don't let the click reach the row, which would toggle the
                    // (now removed) task.
                    cx.stop_propagation();
                    // Finish any edit first: removing a task shifts the indexes.
                    if this.mode == Mode::Edit {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    this.tasks.remove(i);
                    this.clamp_cursor();
                    // The next task slides under the pointer; let its hover
                    // event decide whether it's highlighted.
                    this.hovered_delete = None;
                    cx.notify();
                }));

            // Every row has a border so the cursor's outline doesn't shift layout.
            let border: Hsla = if show_cursor && i == self.cursor {
                rgb(ACCENT).into()
            } else {
                transparent_black()
            };

            div()
                .id(("task", i))
                .group(TASK_ROW)
                .flex()
                .items_start()
                .gap_3()
                .px_2()
                .py_1()
                .rounded_lg()
                .border_1()
                .border_color(border)
                .when(self.mode == Mode::Visual && selection.contains(&i), |d| {
                    d.bg(rgba(ACCENT << 8 | 0x26)) // accent at 15% opacity
                })
                .cursor_pointer()
                .map(|d| {
                    if editing {
                        d.bg(rgb(0x121212))
                    } else {
                        d.hover(|style| style.bg(rgb(HOVER_COLOR)))
                    }
                })
                // Stop the click from moving focus to the app, so clicking a
                // task doesn't change the mode.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.mode == Mode::Edit {
                        // Clicks inside the editor's row are for the editor.
                        if i == this.cursor {
                            return;
                        }
                    } else {
                        this.cursor = i;
                    }
                    this.tasks[i].done = !this.tasks[i].done;
                    cx.notify();
                }))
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
                        .border_1()
                        .border_color(rgba(0x8a8a8a66))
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
                .flex()
                .items_start()
                .gap_3()
                .px_2()
                .py_1()
                .rounded_lg()
                .border_1()
                .border_color(transparent_black())
                // Keep focus in the input when clicking elsewhere on the row.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .child(ghost_checkbox)
                .child(div().flex_1().min_w_0().child(self.new_task_input.clone()));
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
                    .child(APP_TITLE),
            )
            .when(!self.tasks.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(rgb(0x9a9a9a))
                        .child(format!("{remaining} of {} remaining", self.tasks.len())),
                )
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

        let mode_indicator = div().flex().child(
            div()
                .px_2()
                .rounded_md()
                .bg(rgb(self.mode.color()))
                .text_color(rgb(self.mode.text_color()))
                .text_xs()
                .font_weight(FontWeight::BOLD)
                // Invisible rather than removed, so the list doesn't resize.
                .when(self.mode == Mode::Command, |d| d.invisible())
                .child(self.mode.label()),
        );

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0x1e1e1e))
            .font_family(FONT_FAMILY)
            .text_color(rgb(0xe6e6e6))
            .child(header)
            .child(
                div()
                    .id("tasks")
                    .track_scroll(&self.list_scroll)
                    .flex_1()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows)
                    .when(self.tasks.is_empty() && self.mode != Mode::New, |d| {
                        d.child(
                            div()
                                .text_color(rgb(0x7a7a7a))
                                .child("No tasks yet. Press o to add one."),
                        )
                    }),
            )
            .child(mode_indicator)
            // Last child, so it paints (and takes clicks) above everything else.
            .when(self.mode == Mode::Command, |d| d.child(command_area))
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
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
