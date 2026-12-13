//! A project's file: what's in it, and reading and writing it. No gpui: the
//! workspace turns it into views, and back.

pub mod file;
pub mod store;

use std::sync::Arc;

use file::{ProjectFile, new_project};
use store::{Saver, backup_path, default_path, load};

/// A project to show, and how to save it.
pub struct Opened {
    pub file: ProjectFile,
    /// `None` when it mustn't be saved: see `error`.
    pub saver: Option<Arc<Saver>>,
    /// Whether `file` is what's on disk: a new project isn't, till it's saved.
    pub on_disk: bool,
    pub error: Option<OpenError>,
}

pub struct OpenError {
    pub title: String,
    pub detail: String,
}

/// The project at `default_path`, or a new one there when there's none. A
/// file that won't load isn't saved over, so it can be fixed by hand or
/// restored from its backup: a new project is shown instead, unsaved.
pub fn open_default() -> Opened {
    let unsaved = |error| Opened {
        file: new_project(),
        saver: None,
        on_disk: false,
        error: Some(error),
    };
    let Some(path) = default_path() else {
        return unsaved(OpenError {
            title: "Changes won't be saved".to_owned(),
            detail: "There's no home folder to keep the project in.".to_owned(),
        });
    };
    let saver = || Some(Arc::new(Saver::new(path.clone(), backup_path(&path))));
    match load(&path) {
        Ok(Some(file)) => Opened {
            file,
            saver: saver(),
            on_disk: true,
            error: None,
        },
        Ok(None) => Opened {
            file: new_project(),
            saver: saver(),
            on_disk: false,
            error: None,
        },
        Err(error) => unsaved(OpenError {
            title: "Couldn't open the project: changes won't be saved".to_owned(),
            detail: format!("{}: {error}", path.display()),
        }),
    }
}
