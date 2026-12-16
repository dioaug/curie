//! The system's file dialogs, showing only projects. `rfd`'s rather than
//! gpui's, which can't filter the files.

use std::path::{Path, PathBuf};

use gpui::Window;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use rfd::{AsyncFileDialog, FileHandle};

/// Both are to be awaited on the main thread; `None` is cancelled.
pub fn pick_project(window: &Window) -> impl Future<Output = Option<PathBuf>> + use<> {
    let picked = project_dialog(window).pick_file();
    async move { picked.await.map(into_path) }
}

/// Where to save a project: at first, in `directory` as `name`.
pub fn pick_new_project(
    directory: &Path,
    name: &str,
    window: &Window,
) -> impl Future<Output = Option<PathBuf>> + use<> {
    let picked = project_dialog(window)
        .set_directory(directory)
        .set_file_name(name)
        .save_file();
    async move { picked.await.map(into_path) }
}

fn project_dialog(window: &Window) -> AsyncFileDialog {
    let dialog = AsyncFileDialog::new().add_filter("Curie project", &["curie"]);
    // Where gpui panics if it's asked for an X11 window's handle.
    if cfg!(target_os = "linux") {
        dialog
    } else {
        dialog.set_parent(&Parent(window))
    }
}

/// The window, which can't be used while its dialog is open. Without its
/// display, which only Linux's dialogs use: gpui panics if it's asked for it
/// on Windows.
struct Parent<'a>(&'a Window);

impl HasWindowHandle for Parent<'_> {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        HasWindowHandle::window_handle(self.0)
    }
}

impl HasDisplayHandle for Parent<'_> {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::NotSupported)
    }
}

fn into_path(file: FileHandle) -> PathBuf {
    file.path().to_owned()
}
