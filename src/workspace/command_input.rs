use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, ParentElement, Render,
    Styled, Subscription, Window, div, prelude::*, rgb,
};

use crate::components::text_input::{Edited, Submit, TextInput};
use crate::theme::colors::{ACCENT, surface};

/// Command mode's input. Its text starts with `:`, as in Vim; erasing that
/// emits `Dismiss`. Its box's bottom corners are square: the command list is
/// joined below it.
pub struct CommandInput {
    input: Entity<TextInput>,
    _subscriptions: Vec<Subscription>,
}

/// The `:` was erased.
pub struct Dismiss;

impl EventEmitter<Submit> for CommandInput {}
impl EventEmitter<Dismiss> for CommandInput {}

impl CommandInput {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("", cx).plain());
        let _subscriptions = vec![
            cx.subscribe(&input, |_, _, submit: &Submit, cx| {
                cx.emit(Submit(submit.0.clone()))
            }),
            cx.subscribe(&input, |_, input, _: &Edited, cx| {
                if !input.read(cx).text().starts_with(':') {
                    cx.emit(Dismiss);
                }
            }),
        ];
        Self {
            input,
            _subscriptions,
        }
    }

    /// Back to just the `:`, with the cursor after it.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_text(":", cx));
    }
}

impl Focusable for CommandInput {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for CommandInput {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded_t_lg()
            .border_2()
            .border_color(rgb(ACCENT))
            .bg(rgb(surface::BASE))
            .child(self.input.clone())
    }
}
