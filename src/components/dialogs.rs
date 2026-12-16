//! The dialogs open, one over the other. Anything can open one, a dialog too:
//! see `open`.

use gpui::{
    AnyView, App, Context, DismissEvent, Entity, EntityId, EventEmitter, FocusHandle, Focusable,
    Global, ManagedView, Subscription, WeakEntity, Window, div, prelude::*,
};

use crate::actions::Cancel;
use crate::mode::WorkspaceMode;

/// Shows the open dialogs, the last opened on top, with the keys. To be drawn
/// over what they cover.
pub struct Dialogs {
    stack: Vec<OpenDialog>,
}

struct OpenDialog {
    view: AnyView,
    focus_handle: FocusHandle,
    /// Its `DismissEvent`, which closes it.
    _subscription: Subscription,
}

/// A dialog was closed. With none left, nothing has the keys till they're
/// given to something.
pub struct Closed(pub EntityId);

impl EventEmitter<Closed> for Dialogs {}

/// The window's, for `open` and `top`. Weak, so the dialogs go with what
/// shows them.
struct GlobalDialogs(WeakEntity<Dialogs>);

impl Global for GlobalDialogs {}

/// Shows `view` over everything, other dialogs included, and gives it the
/// keys. It draws itself in a `Dialog`, as it likes; Esc or its
/// `DismissEvent` closes it, and the keys go back to the dialog under it.
pub fn open<V: ManagedView>(view: Entity<V>, window: &mut Window, cx: &mut App) {
    if let Some(dialogs) = shown(cx) {
        dialogs.update(cx, |dialogs, cx| dialogs.push(view, window, cx));
    }
}

/// The dialog on top, which has the keys.
pub fn top(cx: &App) -> Option<EntityId> {
    let top = shown(cx)?.read(cx).stack.last()?.view.entity_id();
    Some(top)
}

pub fn is_open(cx: &App) -> bool {
    top(cx).is_some()
}

/// Whether a view shows its cursor and selection muted, not to compete with
/// what has the keys: the workspace, in a mode of its own, or a dialog other
/// than the one the view is in, if any.
pub fn is_muted(
    workspace_mode: Option<WorkspaceMode>,
    in_dialog: Option<EntityId>,
    cx: &App,
) -> bool {
    workspace_mode.is_some() || top(cx) != in_dialog
}

fn shown(cx: &App) -> Option<Entity<Dialogs>> {
    cx.try_global::<GlobalDialogs>()?.0.upgrade()
}

impl Dialogs {
    /// Those `open` opens from now on are shown here.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        cx.set_global(GlobalDialogs(this));
        Self { stack: Vec::new() }
    }

    fn push<V: ManagedView>(
        &mut self,
        view: Entity<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _subscription =
            cx.subscribe_in(&view, window, |this, view, _: &DismissEvent, window, cx| {
                this.close(view.entity_id(), window, cx)
            });
        let focus_handle = view.focus_handle(cx);
        window.focus(&focus_handle);
        self.stack.push(OpenDialog {
            view: view.into(),
            focus_handle,
            _subscription,
        });
        cx.notify();
    }

    /// Closes `dialog`, if it's open; those over it stay.
    pub fn close(&mut self, dialog: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.stack.iter().position(|open| open.view.entity_id() == dialog) else {
            return;
        };
        self.stack.remove(i);
        // It was on top: the keys go to the one that now is.
        if i == self.stack.len() {
            self.focus_top(window);
        }
        cx.emit(Closed(dialog));
        cx.notify();
    }

    /// Gives the top dialog the keys; whether there's one.
    pub fn focus_top(&self, window: &mut Window) -> bool {
        let Some(top) = self.stack.last() else {
            return false;
        };
        window.focus(&top.focus_handle);
        true
    }
}

impl Render for Dialogs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layer = || div().absolute().top_0().bottom_0().left_0().right_0();
        layer().children(self.stack.iter().map(|open| {
            let dialog = open.view.entity_id();
            layer()
                .key_context("Dialog")
                // Its view can take Esc first, e.g. to ask before closing.
                .on_action(
                    cx.listener(move |this, _: &Cancel, window, cx| this.close(dialog, window, cx)),
                )
                .child(open.view.clone())
        }))
    }
}
