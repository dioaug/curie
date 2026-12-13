use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub const CHECK_ICON: &str = "check.svg";
pub const CLOSE_ICON: &str = "close.svg";
pub const ELLIPSIS_ICON: &str = "ellipsis-vertical.svg";
/// Stands in where a real icon will go.
pub const PLACEHOLDER_ICON: &str = "placeholder.svg";
pub const REPEAT_ICON: &str = "repeat.svg";

/// Serves the SVGs that `svg().path(...)` loads, embedded in the binary.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            CHECK_ICON => Some(Cow::Borrowed(include_bytes!("../assets/check.svg"))),
            CLOSE_ICON => Some(Cow::Borrowed(include_bytes!("../assets/close.svg"))),
            ELLIPSIS_ICON => Some(Cow::Borrowed(include_bytes!(
                "../assets/ellipsis-vertical.svg"
            ))),
            PLACEHOLDER_ICON => Some(Cow::Borrowed(include_bytes!("../assets/placeholder.svg"))),
            REPEAT_ICON => Some(Cow::Borrowed(include_bytes!("../assets/repeat.svg"))),
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![
            CHECK_ICON.into(),
            CLOSE_ICON.into(),
            ELLIPSIS_ICON.into(),
            PLACEHOLDER_ICON.into(),
            REPEAT_ICON.into(),
        ])
    }
}
