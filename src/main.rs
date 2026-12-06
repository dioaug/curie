mod text_input;

use gpui::{
    App, Application, Bounds, Context, Entity, Focusable, Subscription, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use text_input::{Submit, TextInput};

/// The app's accent color: checked boxes, the input border, cursor and selection.
pub const ACCENT: u32 = 0x90ff40;

/// Hover group name for a task row; each row's delete button reacts only to
/// hovering its own row (the nearest ancestor with this name).
const TASK_ROW: &str = "task-row";

struct Task {
    text: String,
    done: bool,
}

struct TodoApp {
    input: Entity<TextInput>,
    tasks: Vec<Task>,
    /// Index of the task whose delete button is under the pointer. Tracked by
    /// hand because gpui's `.hover()` can't change text color: text is laid out
    /// before hover state is known, so only paint-time styles (like the
    /// background) react to it.
    hovered_delete: Option<usize>,
    _submit: Subscription,
}

impl TodoApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("Type a task and press Enter…", cx));
        let _submit = cx.subscribe(&input, |this, input, Submit(text), cx| {
            let text = text.trim();
            if !text.is_empty() {
                this.tasks.push(Task {
                    text: text.to_owned(),
                    done: false,
                });
            }
            input.update(cx, |input, cx| input.clear(cx));
            cx.notify();
        });
        window.focus(&input.focus_handle(cx));
        Self {
            input,
            tasks: Vec::new(),
            hovered_delete: None,
            _submit,
        }
    }

    /// Keep typing focus in the input after clicking a task's buttons.
    fn refocus_input(&self, window: &mut Window, cx: &App) {
        window.focus(&self.input.focus_handle(cx));
    }
}

impl Render for TodoApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line_height = window.line_height();
        let remaining = self.tasks.iter().filter(|t| !t.done).count();

        let items = self.tasks.iter().enumerate().map(|(i, task)| {
            // Display only: clicks are handled by the whole row below.
            let checkbox = div()
                .size_5()
                .flex()
                .items_center()
                .justify_center()
                .rounded_sm()
                .map(|d| {
                    if task.done {
                        d.bg(rgb(ACCENT)).text_color(rgb(0x1e1e1e)).child("✓")
                    } else {
                        d.border_1().border_color(rgb(0x8a8a8a))
                    }
                });
            // One text line tall, so the checkbox lines up with the first line
            // of a task that wraps.
            let checkbox = div()
                .flex_none()
                .h(line_height)
                .flex()
                .items_center()
                .child(checkbox);

            let label = div()
                .flex_1()
                // Let the label shrink below its text width, so long tasks wrap.
                .min_w_0()
                .child(task.text.clone())
                .when(task.done, |d| d.line_through().text_color(rgb(0x7a7a7a)));

            let delete = div()
                .id(("delete", i))
                .px_2()
                .rounded_sm()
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
                    this.tasks.remove(i);
                    // The next task slides under the pointer; let its hover
                    // event decide whether it's highlighted.
                    this.hovered_delete = None;
                    this.refocus_input(window, cx);
                    cx.notify();
                }));

            div()
                .id(("task", i))
                .group(TASK_ROW)
                .flex()
                .items_start()
                .gap_3()
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(0x2c2c2c)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.tasks[i].done = !this.tasks[i].done;
                    this.refocus_input(window, cx);
                    cx.notify();
                }))
                .child(checkbox)
                .child(label)
                .child(delete)
        });

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(0xe6e6e6))
            .child(self.input.clone())
            .child(
                div()
                    .id("tasks")
                    .flex_1()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(items),
            )
            .when(!self.tasks.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(rgb(0x9a9a9a))
                        .child(format!("{remaining} of {} remaining", self.tasks.len())),
                )
            })
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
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
                    title: Some("Curie".into()),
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
