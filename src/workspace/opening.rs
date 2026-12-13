//! Opening another project, in this window.

use std::path::PathBuf;

use gpui::{Context, PathPromptOptions, Window};

use super::Workspace;
use crate::components::notice::Notice;
use crate::project::file::ProjectInfo;
use crate::project::{open_file, same_file};

pub fn window_title(project: &ProjectInfo) -> String {
    format!("{} — {}", crate::APP_TITLE, project.name)
}

impl Workspace {
    /// The system's file picker, then the project picked.
    pub(super) fn pick_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let path = match picked.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                // Cancelled.
                Ok(Ok(None)) | Err(_) => None,
                Ok(Err(error)) => {
                    let notice =
                        Notice::error("Couldn't open the file picker").detail(error.to_string());
                    this.update(cx, |this, cx| this.show_notice(notice, cx))
                        .ok();
                    None
                }
            };
            if let Some(path) = path {
                this.update_in(cx, |this, window, cx| this.open_project(path, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// A new workspace takes the window's place: this one is saved first.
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
        self.save_before_closing(cx);
        window.set_window_title(&window_title(&opened.file.project));
        // Not while this one is being updated: the window holds it.
        window.defer(cx, move |window, cx| {
            window.replace_root(cx, |window, cx| Workspace::new(opened, window, cx));
        });
    }
}
