use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::model::board::Board;
use crate::model::hex_color;
use crate::model::task::Tasks;

/// The file's shape. A file with a higher one is from a newer build.
pub const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
pub struct ProjectFile {
    pub version: u32,
    /// The app's version; nothing reads it.
    pub saved_by: String,
    pub project: ProjectInfo,
    pub next_id: u64,
    pub entries: Vec<SavedEntry>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub modified_at: OffsetDateTime,
}

#[derive(Serialize, Deserialize)]
pub struct SavedEntry {
    pub id: u64,
    pub title: String,
    /// By name, not asset path, which changes if the assets move.
    pub icon: String,
    #[serde(with = "hex_color", default)]
    pub color: Option<u32>,
    #[serde(flatten)]
    pub content: Content,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
pub enum Content {
    /// Not given a type yet. Its `data` is an empty object, as every type's
    /// is an object.
    None {},
    /// A struct variant so that its `data` is an object, while `Tasks` is a
    /// plain list, as a card's tasks are.
    Tasks { tasks: Tasks },
    Board(Board),
}

impl ProjectFile {
    pub fn new(project: ProjectInfo, next_id: u64, entries: Vec<SavedEntry>) -> Self {
        Self {
            version: VERSION,
            saved_by: env!("CARGO_PKG_VERSION").to_owned(),
            project,
            next_id,
            entries,
        }
    }
}

/// To the second: the file's times are read by people too.
pub fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc().replace_nanosecond(0).unwrap()
}

pub const NEW_PROJECT_NAME: &str = "My Project";

/// What a first run starts with: one entry, with no type yet.
pub fn new_project() -> ProjectFile {
    let now = now();
    ProjectFile::new(
        ProjectInfo {
            name: NEW_PROJECT_NAME.to_owned(),
            created_at: now,
            modified_at: now,
        },
        1,
        vec![SavedEntry {
            id: 0,
            title: "Untitled".to_owned(),
            icon: "placeholder".to_owned(),
            color: None,
            content: Content::None {},
        }],
    )
}
