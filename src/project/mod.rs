//! A project's file: what's in it, and reading and writing it. No gpui: the
//! workspace turns it into views, and back.

pub mod file;
pub mod state;
pub mod store;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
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

impl Opened {
    fn saved_at(path: PathBuf, file: ProjectFile, on_disk: bool) -> Self {
        let backup = backup_path(&path);
        Self {
            file,
            saver: Some(Arc::new(Saver::new(path, backup))),
            on_disk,
            error: None,
        }
    }
}

/// The project opened last, or without a word a new one when there's none, or
/// its file is gone.
pub fn open_at_start() -> Opened {
    let last = state::state_path().and_then(|path| {
        let mut state = state::load(&path);
        if state.forget_missing() {
            state::save(&path, &state).ok();
        }
        state.last_opened
    });
    let Some(path) = path_at_start(last, default_path()) else {
        return unsaved(OpenError {
            title: "Changes won't be saved".to_owned(),
            detail: "There's no home folder to keep the project in.".to_owned(),
        });
    };
    let opened = open_or_create(path.clone());
    if opened.saver.is_some() {
        state::remember_opened(&path);
    }
    opened
}

/// `last`, if it's there, or else a file that isn't yet, for a new project:
/// `default`, or one named after it.
fn path_at_start(last: Option<PathBuf>, default: Option<PathBuf>) -> Option<PathBuf> {
    last.filter(|last| last.is_file())
        .or_else(|| default.map(free_path))
}

/// `path`, or if there's something there, the same with the first number free
/// after its name: `My Project 2.curie`.
fn free_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let part = |part: Option<&OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, extension) = (part(path.file_stem()), part(path.extension()));
    (2..)
        .map(|n| path.with_file_name(format!("{stem} {n}.{extension}")))
        .find(|path| !path.exists())
        .expect("the numbers don't run out")
}

/// The project at `path`, or a new one there when there's none. A file that
/// won't load isn't saved over, so it can be fixed by hand or restored from
/// its backup: a new project is shown instead, unsaved.
fn open_or_create(path: PathBuf) -> Opened {
    match load(&path) {
        Ok(Some(file)) => Opened::saved_at(path, file, true),
        Ok(None) => {
            let mut file = new_project();
            if let Some(name) = path.file_stem() {
                file.project.name = name.to_string_lossy().into_owned();
            }
            Opened::saved_at(path, file, false)
        }
        Err(error) => unsaved(OpenError {
            title: "Couldn't open the project: changes won't be saved".to_owned(),
            detail: format!("{}: {error}", path.display()),
        }),
    }
}

fn unsaved(error: OpenError) -> Opened {
    Opened {
        file: new_project(),
        saver: None,
        on_disk: false,
        error: Some(error),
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
        Ok(Some(file)) => {
            state::remember_opened(&path);
            Ok(Opened::saved_at(path, file, true))
        }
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

    #[test]
    fn it_starts_with_the_last_project_or_else_a_new_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        let (last, default) = (file("Last.curie"), file("My Project.curie"));
        let start = |last: Option<&PathBuf>| {
            path_at_start(last.cloned(), Some(default.clone())).unwrap()
        };

        assert_eq!(start(None), default);
        assert_eq!(start(Some(&last)), default);
        // Not one that's there already.
        fs::write(&default, b"").unwrap();
        assert_eq!(start(None), file("My Project 2.curie"));
        assert_eq!(start(Some(&last)), file("My Project 2.curie"));
        fs::write(file("My Project 2.curie"), b"").unwrap();
        assert_eq!(start(Some(&last)), file("My Project 3.curie"));

        fs::write(&last, b"").unwrap();
        assert_eq!(start(Some(&last)), last);
    }

    #[test]
    fn a_new_project_is_named_after_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let opened = open_or_create(dir.path().join("My Project 2.curie"));
        assert_eq!(opened.file.project.name, "My Project 2");
        assert!(opened.saver.is_some() && !opened.on_disk && opened.error.is_none());
    }
}
