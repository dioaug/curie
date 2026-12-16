//! Opening another project, or a new one, in this window.

use std::path::PathBuf;

use gpui::{App, AppContext, Context, Window};

use super::{Workspace, file_picker};
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::dialogs;
use crate::components::notice::Notice;
use crate::project::file::ProjectInfo;
use crate::project::{Opened, open_file, same_file, state};

pub fn window_title(project: &ProjectInfo) -> String {
    format!("{} - {}", crate::APP_TITLE, project.name)
}

impl Workspace {
    /// The system's file picker, then the project picked.
    pub(super) fn pick_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = file_picker::pick_project(window);
        cx.spawn_in(window, async move |this, cx| {
            if let Some(path) = picked.await {
                this.update_in(cx, |this, window, cx| this.open_project(path, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn open_project(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(saver) = &self.saver
            && same_file(saver.path(), &path)
        {
            return;
        }
        let opened = match open_file(path) {
            Ok(opened) => opened,
            Err(error) => {
                self.show_notice(Notice::error(error.title).detail(error.detail), cx);
                return;
            }
        };
        self.replace_or_ask(opened, window, cx);
    }

    /// Shows `opened` in place of this project. This one is saved first; if it
    /// can't be, or has no file yet, it asks before losing what's changed.
    pub(super) fn replace_or_ask(
        &mut self,
        opened: Opened,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_before_closing(cx);
        if !self.has_changes(cx) {
            self.replace_with(opened, window, cx);
            return;
        }
        let title = format!("Discard the changes to \"{}\"?", self.project.name);
        let description = "They haven't been saved to a file, and will be lost.";
        // Weak: the workspace holds the dialog, which holds this.
        let this = cx.weak_entity();
        let replace = move |window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.replace_with(opened, window, cx))
                .ok();
        };
        let dialog = cx.new(|cx| ConfirmDialog::new(title, description, replace, cx).danger());
        dialogs::open(dialog, window, cx);
    }

    /// A new workspace takes the window's place.
    fn replace_with(&mut self, opened: Opened, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(saver) = &opened.saver {
            state::remember_opened(saver.path());
        }
        window.set_window_title(&window_title(&opened.file.project));
        // Not while this one is being updated: the window holds it.
        window.defer(cx, move |window, cx| {
            window.replace_root(cx, |window, cx| Workspace::new(opened, window, cx));
        });
    }
}
