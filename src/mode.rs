use crate::theme::colors::{self, surface, text};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Edit,
    Visual,
    New,
    Command,
    /// The keys move through the sidebar's items.
    Switch,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Edit => "EDIT",
            Mode::Visual => "VISUAL",
            Mode::New => "NEW",
            Mode::Command => "COMMAND",
            Mode::Switch => "SWITCH",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Mode::Normal => colors::NORMAL_MODE,
            Mode::Edit => colors::EDIT_MODE,
            Mode::Visual => colors::VISUAL_MODE,
            Mode::New => colors::NEW_MODE,
            Mode::Command => colors::COMMAND_MODE,
            Mode::Switch => colors::SWITCH_MODE,
        }
    }

    pub fn text_color(self) -> u32 {
        match self {
            Mode::Normal | Mode::Command => text::PRIMARY,
            _ => surface::BASE,
        }
    }

    pub fn is_typing(self) -> bool {
        matches!(self, Mode::Edit | Mode::New | Mode::Command)
    }
}
