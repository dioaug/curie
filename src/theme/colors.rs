use gpui::{Rgba, rgb};

pub const ACCENT: u32 = 0x90ff40;
pub const DANGER: u32 = 0xe06c75;
/// `DANGER` at about 20% over `surface::BASE`: opaque, for what lies over
/// content.
pub const DANGER_SURFACE: u32 = 0x452e2f;

pub mod surface {
    pub const SUNKEN: u32 = 0x121212;
    pub const BASE: u32 = 0x1e1e1e;
    pub const RAISED1: u32 = 0x343434;
    pub const RAISED2: u32 = 0x3e3e3e;
    /// RGBA: `RAISED1` over `BASE`, and a step lighter over anything else.
    pub const RAISED1_OVERLAY: u32 = 0xffffff19;
    pub const SIDEBAR: u32 = 0x1c1c1c;
    pub const BORDER_MUTED: u32 = 0x3a3a3a;
    pub const BORDER: u32 = 0x4a4a4a;
    pub const BORDER_STRONG: u32 = 0x8a8a8a;
}

pub mod text {
    pub const STRONG: u32 = 0xffffff;
    pub const PRIMARY: u32 = 0xe6e6e6;
    pub const SECONDARY: u32 = 0x9a9a9a;
    pub const MUTED: u32 = 0x7a7a7a;
}

pub mod priority {
    pub const LOW: u32 = 0x61afef;
    pub const MEDIUM: u32 = 0xe5c07b;
    pub const HIGH: u32 = 0xe06c75;
}

/// RGBA, as is `COMMAND_MODE`.
pub const NORMAL_MODE: u32 = surface::RAISED1_OVERLAY;
pub const EDIT_MODE: u32 = ACCENT;
pub const VISUAL_MODE: u32 = 0xc678dd;
pub const NEW_MODE: u32 = 0xe5c07b;
pub const COMMAND_MODE: u32 = surface::RAISED1_OVERLAY;
pub const SWITCH_MODE: u32 = 0x61afef;

/// The footer's mark that the project has changes not on disk.
pub const UNSAVED: u32 = 0xe5c07b;

/// The outline of a view's cursor; `muted` while the keys are elsewhere: see
/// `dialogs::is_muted`.
pub fn cursor_border(muted: bool) -> Rgba {
    rgb(if muted { surface::BORDER_MUTED } else { ACCENT })
}

pub mod selection {
    use gpui::{Rgba, rgba};

    use super::ACCENT;

    pub const BG: u32 = ACCENT << 8 | 0x12;
    /// Stronger than `BG`, for what can be on a raised background: tasks in
    /// a card's dialog, and the board's cards and columns.
    pub const STRONG: u32 = ACCENT << 8 | 0x24;
    pub const STRONG_HOVER: u32 = ACCENT << 8 | 0x36;
    pub const MUTED: u32 = 0xffffff0d;
    pub const BOX: u32 = ACCENT << 8 | 0x1a;
    pub const BOX_BORDER: u32 = ACCENT << 8 | 0x80;

    /// Behind what's selected in a view; `muted` as its cursor.
    pub fn background(muted: bool) -> Rgba {
        rgba(if muted { MUTED } else { STRONG })
    }
}
