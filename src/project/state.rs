//! What the app remembers between runs, rather than what the user made: which
//! projects were opened, and how the interface is set up.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// As many as a list of them would show.
const RECENT_LIMIT: usize = 10;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub last_opened: Option<PathBuf>,
    /// The latest first; the last opened among them.
    pub recent: Vec<PathBuf>,
    pub compact_sidebar: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            last_opened: None,
            recent: Vec::new(),
            compact_sidebar: true,
        }
    }
}

impl AppState {
    pub fn opened(&mut self, path: &Path) {
        self.recent.retain(|recent| recent != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(RECENT_LIMIT);
        self.last_opened = Some(path.to_owned());
    }

    /// Drops the projects whose file is gone; whether there were any.
    pub fn forget_missing(&mut self) -> bool {
        let count = self.recent.len();
        self.recent.retain(|path| path.is_file());
        if self
            .last_opened
            .as_ref()
            .is_some_and(|path| !path.is_file())
        {
            self.last_opened = None;
        }
        self.recent.len() != count
    }
}

/// In the app data folder, beside the projects' backups.
pub fn state_path() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("curie").join("state.json"))
}

/// Missing or broken, it's the default: it holds nothing the user made.
pub fn load(path: &Path) -> AppState {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, state: &AppState) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut bytes = serde_json::to_vec_pretty(state).expect("the state always serializes");
    bytes.push(b'\n');
    fs::write(path, bytes)
}

/// Records `project` as the one opened last.
pub fn remember_opened(project: &Path) {
    update(|state| state.opened(project));
}

pub fn compact_sidebar() -> bool {
    state_path()
        .map(|path| load(&path))
        .unwrap_or_default()
        .compact_sidebar
}

pub fn remember_compact_sidebar(compact: bool) {
    update(|state| state.compact_sidebar = compact);
}

/// Failing only loses what `change` did, which isn't worth stopping the user
/// for.
fn update(change: impl FnOnce(&mut AppState)) {
    let Some(path) = state_path() else {
        return;
    };
    let mut state = load(&path);
    change(&mut state);
    if let Err(error) = save(&path, &state) {
        eprintln!("Couldn't save {}: {error}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_moves_a_project_to_the_top() {
        let mut state = AppState::default();
        state.opened(Path::new("/a.curie"));
        state.opened(Path::new("/b.curie"));
        state.opened(Path::new("/a.curie"));
        assert_eq!(state.recent, [Path::new("/a.curie"), Path::new("/b.curie")]);
        assert_eq!(state.last_opened.as_deref(), Some(Path::new("/a.curie")));
    }

    #[test]
    fn the_recent_list_is_kept_short() {
        let mut state = AppState::default();
        for i in 0..RECENT_LIMIT + 5 {
            state.opened(&PathBuf::from(format!("/{i}.curie")));
        }
        assert_eq!(state.recent.len(), RECENT_LIMIT);
        assert_eq!(
            state.recent[0],
            Path::new(&format!("/{}.curie", RECENT_LIMIT + 4))
        );
    }

    #[test]
    fn projects_that_are_gone_are_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path().join("here.curie");
        fs::write(&here, b"{}").unwrap();
        let mut state = AppState::default();
        state.opened(&here);
        state.opened(&dir.path().join("gone.curie"));
        assert!(state.forget_missing());
        assert_eq!(state.recent, [here]);
        assert_eq!(state.last_opened, None);
        assert!(!state.forget_missing());
    }

    #[test]
    fn a_missing_or_broken_state_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("curie").join("state.json");
        assert_eq!(load(&path), AppState::default());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"not json").unwrap();
        assert_eq!(load(&path), AppState::default());
    }

    #[test]
    fn a_state_from_before_the_sidebar_setting_is_compact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        fs::write(&path, br#"{ "recent": ["/a.curie"] }"#).unwrap();
        let state = load(&path);
        assert_eq!(state.recent, [Path::new("/a.curie")]);
        assert!(state.compact_sidebar);
    }

    #[test]
    fn the_state_goes_round() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("curie").join("state.json");
        let mut state = AppState::default();
        state.opened(Path::new("/a.curie"));
        state.compact_sidebar = false;
        save(&path, &state).unwrap();
        assert_eq!(load(&path), state);
    }
}
