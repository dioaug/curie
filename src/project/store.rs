use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Deserialize;

use super::file::{NEW_PROJECT_NAME, ProjectFile, VERSION};

/// The first project's, in a folder the user sees.
pub fn default_path() -> Option<PathBuf> {
    let documents = dirs::document_dir().or_else(|| Some(dirs::home_dir()?.join("Documents")))?;
    Some(documents.join("curie-projects").join(format!("{NEW_PROJECT_NAME}.curie")))
}

#[derive(Debug)]
pub enum LoadError {
    Read(io::Error),
    Parse(serde_json::Error),
    /// From a newer build: saving over it would drop what this one doesn't
    /// know about.
    Newer(u32),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LoadError::Read(error) => write!(f, "couldn't read it: {error}"),
            LoadError::Parse(error) => write!(f, "it isn't a project file: {error}"),
            LoadError::Newer(version) => write!(
                f,
                "it's from a newer version of the app (file version {version}, this one reads {VERSION})"
            ),
        }
    }
}

/// `None` when there's no file yet.
pub fn load(path: &Path) -> Result<Option<ProjectFile>, LoadError> {
    match fs::read(path) {
        Ok(bytes) => parse(&bytes).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(LoadError::Read(error)),
    }
}

pub fn parse(bytes: &[u8]) -> Result<ProjectFile, LoadError> {
    // Read first on its own: a newer file may not parse as this version's.
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    let Version { version } = serde_json::from_slice(bytes).map_err(LoadError::Parse)?;
    if version > VERSION {
        return Err(LoadError::Newer(version));
    }
    serde_json::from_slice(bytes).map_err(LoadError::Parse)
}

pub fn to_bytes(file: &ProjectFile) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(file).expect("a project always serializes");
    bytes.push(b'\n');
    bytes
}

/// Writes one project's file, from any thread.
pub struct Saver {
    path: PathBuf,
    /// The latest save written.
    written: Mutex<u64>,
}

impl Saver {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            written: Mutex::new(0),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes save number `save`, unless a later one is written already: a
    /// write in the background can run after the one made on quit.
    pub fn write(&self, save: u64, bytes: &[u8]) -> io::Result<()> {
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        if save <= *written {
            return Ok(());
        }
        write_safely(&self.path, bytes)?;
        *written = save;
        Ok(())
    }
}

/// A crash leaves the old file or the new one, never half of one: the new
/// one is written beside it, then renamed over it, which is atomic on one
/// filesystem. The old one is copied to `.bak` first, rather than renamed,
/// so there's no moment without the file.
fn write_safely(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = with_suffix(path, ".tmp");
    let mut file = File::create(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    if path.exists() {
        fs::copy(path, with_suffix(path, ".bak"))?;
    }
    fs::rename(&temp, path)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::file::{Content, new_project};

    const V1: &str = include_str!("fixtures/v1.curie");

    #[test]
    fn a_version_1_file_loads() {
        let file = parse(V1.as_bytes()).unwrap();
        assert_eq!(file.project.name, "Lorem Ipsum");
        assert_eq!(file.next_id, 3);
        let [tasks, board, none] = &file.entries[..] else {
            panic!("expected three entries");
        };
        assert!(matches!(&tasks.content, Content::Tasks { tasks } if tasks.len() == 2));
        assert_eq!(board.color, Some(0x61afef));
        assert!(matches!(&board.content, Content::Board(board) if board.columns.len() == 1));
        assert!(matches!(none.content, Content::None {}));
    }

    #[test]
    fn a_project_goes_round() {
        let bytes = to_bytes(&new_project());
        assert_eq!(to_bytes(&parse(&bytes).unwrap()), bytes);
        let fixture = parse(V1.as_bytes()).unwrap();
        assert_eq!(String::from_utf8(to_bytes(&fixture)).unwrap(), V1);
    }

    #[test]
    fn a_newer_file_is_refused() {
        let newer = V1.replace("\"version\": 1", "\"version\": 2");
        assert!(matches!(parse(newer.as_bytes()), Err(LoadError::Newer(2))));
    }

    #[test]
    fn a_file_that_isn_t_a_project_is_refused() {
        assert!(matches!(parse(b"{ \"version\": 1 }"), Err(LoadError::Parse(_))));
        assert!(matches!(parse(b"not json"), Err(LoadError::Parse(_))));
    }

    #[test]
    fn no_file_is_a_first_run() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(&dir.path().join("project.curie")).unwrap().is_none());
    }

    #[test]
    fn saving_keeps_the_last_file_as_bak() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("curie").join("project.curie");
        let saver = Saver::new(path.clone());
        saver.write(1, b"first").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");
        saver.write(2, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(fs::read(with_suffix(&path, ".bak")).unwrap(), b"first");
        assert!(!with_suffix(&path, ".tmp").exists());
    }

    #[test]
    fn an_older_save_doesn_t_overwrite_a_newer_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.curie");
        let saver = Saver::new(path.clone());
        saver.write(2, b"newer").unwrap();
        saver.write(1, b"older").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"newer");
    }
}
