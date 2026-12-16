//! A project's file: what's in it, and reading and writing it. No gpui: the
//! workspace turns it into views, and back.

pub mod file;
pub mod state;
pub mod store;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use file::{ProjectFile, new_project};
use store::{Saver, backup_path, load};

/// A project to show, and how to save it.
pub struct Opened {
    pub file: ProjectFile,
    /// `None` for a new project, till the user saves it to a file.
    pub saver: Option<Arc<Saver>>,
    pub error: Option<OpenError>,
}

pub struct OpenError {
    pub title: String,
    pub detail: String,
}

impl Opened {
    /// A new project, nowhere on disk.
    pub fn new() -> Self {
        Self {
            file: new_project(),
            saver: None,
            error: None,
        }
    }

    fn saved_at(path: PathBuf, file: ProjectFile) -> Self {
        let backup = backup_path(&path);
        Self {
            file,
            saver: Some(Arc::new(Saver::new(path, backup))),
            error: None,
        }
    }
}

/// The project opened last, or a new one when there's none, or without a word
/// when its file is gone.
pub fn open_at_start() -> Opened {
    let last = state::state_path().and_then(|path| {
        let mut state = state::load(&path);
        if state.forget_missing() {
            state::save(&path, &state).ok();
        }
        state.last_opened
    });
    start(last)
}

/// A file that won't load isn't saved over, so it can be fixed by hand or
/// restored from its backup: a new project is shown instead.
fn start(last: Option<PathBuf>) -> Opened {
    let mut error = None;
    if let Some(path) = last {
        match load(&path) {
            Ok(Some(file)) => return Opened::saved_at(path, file),
            Ok(None) => {}
            Err(reason) => {
                error = Some(OpenError {
                    title: "Couldn't open the project".to_owned(),
                    detail: format!("{}: {reason}", path.display()),
                })
            }
        }
    }
    Opened {
        error,
        ..Opened::new()
    }
}

/// A file the user picked. Unlike at start-up, one that won't open is only
/// reported: the project that's open stays.
pub fn open_file(path: PathBuf) -> Result<Opened, OpenError> {
    let refuse = |reason: &str| OpenError {
        title: "Couldn't open the project".to_owned(),
        detail: format!("{}: {reason}", path.display()),
    };
    if path
        .extension()
        .is_none_or(|extension| extension != "curie")
    {
        return Err(refuse("it isn't a .curie file"));
    }
    match load(&path) {
        Ok(Some(file)) => Ok(Opened::saved_at(path, file)),
        Ok(None) => Err(refuse("it doesn't exist")),
        Err(error) => Err(refuse(&error.to_string())),
    }
}

/// Whether `a` and `b` are one file, however they're spelled.
pub fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::project::store::to_bytes;

    #[test]
    fn it_starts_with_the_last_project_or_a_new_one_with_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let last = dir.path().join("Last.curie");
        for last in [None, Some(last.clone())] {
            let opened = start(last);
            assert_eq!(opened.file.project.name, "My Project");
            assert!(opened.saver.is_none() && opened.error.is_none());
        }

        let mut file = new_project();
        file.project.name = "Last".to_owned();
        fs::write(&last, to_bytes(&file)).unwrap();
        let opened = start(Some(last.clone()));
        assert_eq!(opened.file.project.name, "Last");
        assert_eq!(opened.saver.unwrap().path(), last);
    }

    #[test]
    fn a_last_project_that_won_t_load_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let last = dir.path().join("Last.curie");
        fs::write(&last, b"broken").unwrap();
        let opened = start(Some(last.clone()));
        assert!(opened.error.is_some() && opened.saver.is_none());
        assert_eq!(fs::read(&last).unwrap(), b"broken");
    }
}
