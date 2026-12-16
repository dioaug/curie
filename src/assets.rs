use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub const CHECK_ICON: &str = "check.svg";
pub const CHEVRON_RIGHT_ICON: &str = "chevron-right.svg";
pub const CLOSE_ICON: &str = "close.svg";
pub const ELLIPSIS_ICON: &str = "ellipsis-vertical.svg";
pub const PLACEHOLDER_ICON: &str = "placeholder.svg";
pub const REPEAT_ICON: &str = "repeat.svg";
pub const SPINNER_ICON: &str = "spinner.svg";

pub const WINDOW_MINIMIZE_ICON: &str = "window-minimize.svg";
pub const WINDOW_MAXIMIZE_ICON: &str = "window-maximize.svg";
pub const WINDOW_RESTORE_ICON: &str = "window-restore.svg";
pub const WINDOW_CLOSE_ICON: &str = "window-close.svg";

/// The icons an entry can have, by the name a project file saves them as.
const ENTRY_ICONS: [(&str, &str); 1] = [("placeholder", PLACEHOLDER_ICON)];

/// A name a file doesn't know gets the placeholder.
pub fn entry_icon_path(name: &str) -> &'static str {
    ENTRY_ICONS
        .iter()
        .find(|(known, _)| *known == name)
        .map_or(PLACEHOLDER_ICON, |(_, path)| path)
}

pub fn entry_icon_name(path: &str) -> &'static str {
    ENTRY_ICONS
        .iter()
        .find(|(_, known)| *known == path)
        .map_or(ENTRY_ICONS[0].0, |(name, _)| name)
}

/// Serves the SVGs that `svg().path(...)` loads, embedded in the binary.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            CHECK_ICON => Some(Cow::Borrowed(include_bytes!("../assets/check.svg"))),
            CHEVRON_RIGHT_ICON => Some(Cow::Borrowed(include_bytes!(
                "../assets/chevron-right.svg"
            ))),
            CLOSE_ICON => Some(Cow::Borrowed(include_bytes!("../assets/close.svg"))),
            ELLIPSIS_ICON => Some(Cow::Borrowed(include_bytes!(
                "../assets/ellipsis-vertical.svg"
            ))),
            PLACEHOLDER_ICON => Some(Cow::Borrowed(include_bytes!("../assets/placeholder.svg"))),
            REPEAT_ICON => Some(Cow::Borrowed(include_bytes!("../assets/repeat.svg"))),
            SPINNER_ICON => Some(Cow::Borrowed(include_bytes!("../assets/spinner.svg"))),
            WINDOW_MINIMIZE_ICON => Some(Cow::Borrowed(include_bytes!(
                "../assets/window-minimize.svg"
            ))),
            WINDOW_MAXIMIZE_ICON => Some(Cow::Borrowed(include_bytes!(
                "../assets/window-maximize.svg"
            ))),
            WINDOW_RESTORE_ICON => Some(Cow::Borrowed(include_bytes!(
                "../assets/window-restore.svg"
            ))),
            WINDOW_CLOSE_ICON => Some(Cow::Borrowed(include_bytes!("../assets/window-close.svg"))),
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![
            CHECK_ICON.into(),
            CHEVRON_RIGHT_ICON.into(),
            CLOSE_ICON.into(),
            ELLIPSIS_ICON.into(),
            PLACEHOLDER_ICON.into(),
            REPEAT_ICON.into(),
            SPINNER_ICON.into(),
            WINDOW_MINIMIZE_ICON.into(),
            WINDOW_MAXIMIZE_ICON.into(),
            WINDOW_RESTORE_ICON.into(),
            WINDOW_CLOSE_ICON.into(),
        ])
    }
}
