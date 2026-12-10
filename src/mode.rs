use crate::theme::colors::{self, surface, text};

/// A view's own modes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Edit,
    Visual,
    New,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Edit => "EDIT",
            Mode::Visual => "VISUAL",
            Mode::New => "NEW",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Mode::Normal => colors::NORMAL_MODE,
            Mode::Edit => colors::EDIT_MODE,
            Mode::Visual => colors::VISUAL_MODE,
            Mode::New => colors::NEW_MODE,
        }
    }

    pub fn text_color(self) -> u32 {
        match self {
            Mode::Normal => text::PRIMARY,
            _ => surface::BASE,
        }
    }

    pub fn is_typing(self) -> bool {
        matches!(self, Mode::Edit | Mode::New)
    }

    /// As the keymap's contexts spell it.
    pub fn context_name(self) -> &'static str {
        match self {
            Mode::Normal => "normal",
            Mode::Edit => "edit",
            Mode::Visual => "visual",
            Mode::New => "new",
        }
    }
}

/// The workspace's modes. While one is on, the workspace has the keys, and
/// the open view keeps its own mode underneath.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceMode {
    Command,
    /// The keys move through the sidebar's items.
    Switch,
    /// A sidebar item's title is being edited.
    Edit,
    /// A new sidebar item's title is being typed.
    New,
}

impl WorkspaceMode {
    pub fn label(self) -> &'static str {
        match self {
            WorkspaceMode::Command => "COMMAND",
            WorkspaceMode::Switch => "SWITCH",
            WorkspaceMode::Edit => "EDIT",
            WorkspaceMode::New => "NEW",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            WorkspaceMode::Command => colors::COMMAND_MODE,
            WorkspaceMode::Switch => colors::SWITCH_MODE,
            WorkspaceMode::Edit => colors::EDIT_MODE,
            WorkspaceMode::New => colors::NEW_MODE,
        }
    }

    pub fn text_color(self) -> u32 {
        match self {
            WorkspaceMode::Command => text::PRIMARY,
            WorkspaceMode::Switch | WorkspaceMode::Edit | WorkspaceMode::New => surface::BASE,
        }
    }

    /// As the keymap's contexts spell it.
    pub fn context_name(self) -> &'static str {
        match self {
            WorkspaceMode::Command => "command",
            WorkspaceMode::Switch => "switch",
            WorkspaceMode::Edit => "edit",
            WorkspaceMode::New => "new",
        }
    }
}
