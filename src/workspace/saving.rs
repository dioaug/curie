//! Saving the workspace's project: a moment after changes stop, and before
//! the app closes; but only once the user has saved it to a file.

use std::io;
use std::time::Duration;

use gpui::{App, Context};

use super::Workspace;
use crate::assets::{PLACEHOLDER_ICON, entry_icon_name};
use crate::components::notice::Notice;
use crate::layout::footer::SaveMark;
use crate::mode::WorkspaceMode;
use crate::project::file::{Content, ProjectFile, SavedEntry, now};
use crate::project::store::to_bytes;

/// A burst of edits saves once, this long after the last.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// How saving to the project's file goes; with no file, it's always `Saved`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SaveState {
    Saved,
    /// There are changes waiting to be written, or being written.
    Saving,
    /// There are changes that couldn't be written.
    Failed,
}

impl Workspace {
    /// For any change, or none: a view notifies for its cursor too. What's
    /// saved is compared with what was last written, so nothing is written
    /// when nothing changed. A newer call replaces, and cancels, an older.
    pub(super) fn save_soon(&mut self, cx: &mut Context<Self>) {
        if self.saver.is_none() {
            return;
        }
        // Once there's something to save, there's no need to look again till
        // it's saved.
        if self.save_state != SaveState::Saving && self.has_changes(cx) {
            self.set_save_state(SaveState::Saving, cx);
        }
        self.pending_save = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let Ok(Some((saver, save, bytes))) = this.update(cx, |this, cx| {
                let file = this.snapshot(cx);
                let Some((save, bytes)) = this.next_save(file) else {
                    // Changed, and changed back.
                    this.set_save_state(SaveState::Saved, cx);
                    return None;
                };
                Some((this.saver.clone()?, save, bytes))
            }) else {
                return;
            };
            let written = cx
                .background_executor()
                .spawn(async move { saver.write(save, &bytes).map(|()| bytes) })
                .await;
            this.update(cx, |this, cx| this.written(written, cx)).ok();
        }));
    }

    /// A failed write leaves the changes unsaved: the next change, or
    /// closing, tries again.
    fn written(&mut self, written: io::Result<Vec<u8>>, cx: &mut Context<Self>) {
        match written {
            Ok(bytes) => {
                self.last_written = Some(bytes);
                self.set_save_state(SaveState::Saved, cx);
            }
            Err(error) => {
                self.set_save_state(SaveState::Failed, cx);
                let path = self
                    .saver
                    .as_ref()
                    .map(|saver| saver.path().display().to_string());
                let detail = format!("{}: {error}", path.unwrap_or_default());
                self.show_notice(
                    Notice::error("Couldn't save the project").detail(detail),
                    cx,
                );
            }
        }
    }

    /// Whether the project differs from its file, or if it has none, from how
    /// it began.
    pub(super) fn has_changes(&self, cx: &App) -> bool {
        self.last_written.as_deref() != Some(&to_bytes(&self.snapshot(cx))[..])
    }

    fn set_save_state(&mut self, state: SaveState, cx: &mut Context<Self>) {
        if self.save_state != state {
            self.save_state = state;
            cx.notify();
        }
    }

    pub(super) fn save_mark(&self) -> Option<SaveMark> {
        if self.saver.is_none() {
            return Some(SaveMark::Unsaved);
        }
        match self.save_state {
            SaveState::Saved => None,
            SaveState::Saving => Some(SaveMark::Saving),
            SaveState::Failed => Some(SaveMark::Unsaved),
        }
    }

    /// The project as it's saved. What's being typed isn't in it, till its
    /// edit ends.
    pub(super) fn snapshot(&self, cx: &App) -> ProjectFile {
        let entries = self
            .entries
            .iter()
            .map(|entry| SavedEntry {
                id: entry.id,
                title: entry.title.to_string(),
                icon: entry_icon_name(&entry.icon).to_owned(),
                color: entry.color,
                content: entry.view.content(cx),
            })
            .collect();
        ProjectFile::new(self.project.clone(), self.next_id, entries)
    }

    /// Nothing typed is lost: what's being typed is kept, as if its edit
    /// ended. Written at once, as the app won't wait.
    pub(super) fn save_before_closing(&mut self, cx: &mut App) {
        // Without a file too: `has_changes` then counts it.
        for entry in &self.entries {
            entry.view.stop_typing(cx);
        }
        let Some(saver) = self.saver.clone() else {
            return;
        };
        let mut file = self.snapshot(cx);
        self.add_typed_title(&mut file, cx);
        let Some((save, bytes)) = self.next_save(file) else {
            self.save_state = SaveState::Saved;
            return;
        };
        match saver.write(save, &bytes) {
            Ok(()) => {
                self.last_written = Some(bytes);
                self.save_state = SaveState::Saved;
            }
            Err(error) => {
                self.save_state = SaveState::Failed;
                eprintln!("Couldn't save {}: {error}", saver.path().display());
            }
        }
    }

    /// What's typed in the title editor, as Enter would keep it: closing,
    /// there's no Enter to come, nor a window to add an entry's view in.
    fn add_typed_title(&self, file: &mut ProjectFile, cx: &App) {
        let title = self.title_editor.read(cx).text().trim();
        if title.is_empty() {
            return;
        }
        match self.mode {
            Some(WorkspaceMode::Edit) => file.entries[self.editing].title = title.to_owned(),
            Some(WorkspaceMode::New) => {
                let index = self.editing.min(file.entries.len());
                let entry = SavedEntry {
                    id: file.next_id,
                    title: title.to_owned(),
                    icon: entry_icon_name(PLACEHOLDER_ICON).to_owned(),
                    color: None,
                    content: Content::None {},
                };
                file.entries.insert(index, entry);
                file.next_id += 1;
            }
            _ => {}
        }
    }

    /// `file`'s bytes, numbered, with the time it changed; `None` if it's as
    /// last written. Compared before the time is set: a new time would make
    /// every save differ.
    fn next_save(&mut self, mut file: ProjectFile) -> Option<(u64, Vec<u8>)> {
        if self.last_written.as_deref() == Some(&to_bytes(&file)[..]) {
            return None;
        }
        file.project.modified_at = now();
        self.project.modified_at = file.project.modified_at;
        self.saves += 1;
        Some((self.saves, to_bytes(&file)))
    }
}
