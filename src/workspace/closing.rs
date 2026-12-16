//! Closing the window: the project is saved first, and if it can't be, or has
//! no file yet, it asks before losing what's changed.

use gpui::{App, AppContext, Context, Window};

use super::Workspace;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::dialogs;

/// Whether the window can close now; if not, it has asked. For each close the
/// system asks about: the title bar's button, Alt+F4, the taskbar's menu.
pub fn can_close(window: &mut Window, cx: &mut App) -> bool {
    // Looked up, as opening a project replaces the workspace.
    let Some(Some(workspace)) = window.root::<Workspace>() else {
        return true;
    };
    workspace.update(cx, |workspace, cx| workspace.can_close(window, cx))
}

/// For a button of the app's own: `remove_window` alone wouldn't ask.
pub fn close_window(window: &mut Window, cx: &mut App) {
    if can_close(window, cx) {
        window.remove_window();
    }
}

impl Workspace {
    fn can_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.close_dialog.is_some() && self.close_dialog == dialogs::top(cx) {
            window.activate_window();
            return false;
        }
        // First, as it keeps a title being typed, which counts as a change.
        if self.mode.is_some() {
            self.set_mode(None, window, cx);
        }
        self.save_before_closing(cx);
        if !self.has_changes(cx) {
            return true;
        }
        let title = format!("Close without saving \"{}\"?", self.project.name);
        let description = "Its changes haven't been saved to a file, and will be lost.";
        let close = |window: &mut Window, _: &mut App| window.remove_window();
        let dialog = cx.new(|cx| ConfirmDialog::new(title, description, close, cx).danger());
        self.close_dialog = Some(dialog.entity_id());
        dialogs::open(dialog, window, cx);
        // It may be minimized, and closed from the taskbar. Always, as it can
        // count as active even then.
        window.activate_window();
        false
    }
}
