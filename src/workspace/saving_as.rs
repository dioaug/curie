//! Saving the project to another file, which it goes on in.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, AppContext, Context, Window};

use super::Workspace;
use super::opening::window_title;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::dialogs;
use crate::components::notice::Notice;
use crate::project::file::now;
use crate::project::store::{Saver, backup_path, default_path, to_bytes};
use crate::project::{same_file, state};

impl Workspace {
    /// The system's dialog for where, then saves there.
    pub(super) fn pick_save_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.saver.as_ref().map(|saver| saver.path().to_owned());
        let directory = current
            .or_else(default_path)
            .and_then(|path| path.parent().map(Path::to_owned))
            .unwrap_or_default();
        let name = format!("{}.curie", self.project.name);
        let picked = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn_in(window, async move |this, cx| match picked.await {
            Ok(Ok(Some(path))) => {
                this.update_in(cx, |this, window, cx| this.save_as(path, window, cx))
                    .ok();
            }
            // Cancelled.
            Ok(Ok(None)) | Err(_) => {}
            Ok(Err(error)) => {
                let notice =
                    Notice::error("Couldn't open the file picker").detail(error.to_string());
                this.update(cx, |this, cx| this.show_notice(notice, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// The system's dialog asks before replacing the file picked, but not
    /// one only the extension added here makes it.
    fn save_as(&mut self, picked: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let path = with_project_extension(picked.clone());
        // Saved there already, as it changes.
        if let Some(saver) = &self.saver
            && same_file(saver.path(), &path)
        {
            return;
        }
        if path == picked || !path.exists() {
            self.save_to(path, window, cx);
            return;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let title = format!("Replace \"{name}\"?");
        // Weak: the workspace holds the dialog, which holds this.
        let this = cx.weak_entity();
        let replace = move |window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.save_to(path, window, cx))
                .ok();
        };
        let dialog = cx.new(|cx| {
            let description = "There's already a project with that name in the selected folder.";
            ConfirmDialog::new(title, description, replace, cx).danger()
        });
        dialogs::open(dialog, window, cx);
    }

    /// Named after its new file, where it's saved from now on; the old one
    /// stays as it is. If it can't be written, nothing changes.
    fn save_to(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // What's changed till now goes in the old file too.
        self.save_before_closing(cx);
        self.pending_save = None;

        let mut file = self.snapshot(cx);
        if let Some(name) = path.file_stem() {
            file.project.name = name.to_string_lossy().into_owned();
        }
        file.project.modified_at = now();
        let bytes = to_bytes(&file);
        let backup = backup_path(&path);
        let saver = Saver::new(path, backup);
        self.saves += 1;
        if let Err(error) = saver.write(self.saves, &bytes) {
            let detail = format!("{}: {error}", saver.path().display());
            self.show_notice(
                Notice::error("Couldn't save the project").detail(detail),
                cx,
            );
            return;
        }
        state::remember_opened(saver.path());
        let notice = Notice::info("Project saved").detail(saver.path().display().to_string());
        self.show_notice(notice, cx);
        self.project = file.project;
        self.last_written = Some(bytes);
        self.saver = Some(Arc::new(saver));
        window.set_window_title(&window_title(&self.project));
        cx.notify();
    }
}

/// Added to whatever the name is, dots and all, rather than in place of what
/// looks like an extension: `v1.2` isn't a `.2` file.
fn with_project_extension(path: PathBuf) -> PathBuf {
    if path
        .extension()
        .is_some_and(|extension| extension == "curie")
    {
        return path;
    }
    let mut path = path.into_os_string();
    path.push(".curie");
    path.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_s_file_gets_its_extension() {
        let named = |name: &str| with_project_extension(PathBuf::from(name));
        assert_eq!(named("/a/Plans.curie"), Path::new("/a/Plans.curie"));
        assert_eq!(named("/a/Plans"), Path::new("/a/Plans.curie"));
        assert_eq!(named("/a/Plans v1.2"), Path::new("/a/Plans v1.2.curie"));
    }
}
