//! The Linux desktop environment the app runs in, and the title bar settings
//! its users chose: which buttons go at which side, and what a double-click
//! does. They're read once, at start-up.

use std::path::PathBuf;
use std::process::Command;
use std::sync::LazyLock;

/// Where a desktop keeps its title bar settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Desktop {
    /// And those built on GNOME's window settings.
    Gnome,
    Kde,
    Xfce,
    Cinnamon,
    Mate,
    /// The defaults stand.
    Other,
}

/// Desktop environments, as `XDG_CURRENT_DESKTOP` names them, whose windows
/// have title bars.
const DESKTOPS: [(&str, Desktop); 13] = [
    ("GNOME", Desktop::Gnome),
    ("Budgie", Desktop::Gnome),
    ("Pantheon", Desktop::Gnome),
    ("Unity", Desktop::Gnome),
    ("KDE", Desktop::Kde),
    ("XFCE", Desktop::Xfce),
    ("X-Cinnamon", Desktop::Cinnamon),
    ("Cinnamon", Desktop::Cinnamon),
    ("MATE", Desktop::Mate),
    ("COSMIC", Desktop::Other),
    ("LXQt", Desktop::Other),
    ("LXDE", Desktop::Other),
    ("Deepin", Desktop::Other),
];

/// The first of `names`, `XDG_CURRENT_DESKTOP`'s colon-separated list, that
/// is a known desktop's.
fn desktop_from(names: &str) -> Option<Desktop> {
    names.split(':').find_map(|name| {
        DESKTOPS
            .iter()
            .find(|(known, _)| name.eq_ignore_ascii_case(known))
            .map(|&(_, desktop)| desktop)
    })
}

static DESKTOP: LazyLock<Option<Desktop>> = LazyLock::new(|| {
    std::env::var("XDG_CURRENT_DESKTOP")
        .ok()
        .and_then(|names| desktop_from(&names))
});

/// Whether the session is a desktop environment's. Bare window managers,
/// tiling ones most of all, are left to decorate the window as they're set
/// up to, if at all.
pub fn is_desktop() -> bool {
    DESKTOP.is_some()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

/// What a click on the title bar does. Settings gpui can't follow, such as
/// shading or lowering the window, do nothing; maximizing along one axis
/// maximizes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Maximize,
    Minimize,
    Menu,
    Close,
    Nothing,
}

#[derive(PartialEq, Eq, Debug)]
pub struct Settings {
    /// Each side's, from left to right.
    pub left: Vec<Button>,
    pub right: Vec<Button>,
    pub double_click: Action,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            left: Vec::new(),
            right: vec![Button::Minimize, Button::Maximize, Button::Close],
            double_click: Action::Maximize,
        }
    }
}

static SETTINGS: LazyLock<Settings> = LazyLock::new(|| match *DESKTOP {
    Some(Desktop::Gnome) => gsettings_settings("org.gnome.desktop.wm.preferences"),
    Some(Desktop::Cinnamon) => gsettings_settings("org.cinnamon.desktop.wm.preferences"),
    Some(Desktop::Mate) => gsettings_settings("org.mate.Marco.general"),
    Some(Desktop::Kde) => kde_settings(),
    Some(Desktop::Xfce) => xfce_settings(),
    Some(Desktop::Other) | None => Settings::default(),
});

pub fn settings() -> &'static Settings {
    &SETTINGS
}

/// GNOME's, and Cinnamon's and MATE's, which follow it.
fn gsettings_settings(schema: &str) -> Settings {
    let mut settings = Settings::default();
    if let Some(layout) = gsettings(schema, "button-layout") {
        (settings.left, settings.right) = gnome_layout(&layout);
    }
    if let Some(action) = gsettings(schema, "action-double-click-titlebar") {
        settings.double_click = gnome_action(&action);
    }
    settings
}

fn gsettings(schema: &str, key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .ok()?;
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_matches('\'')
            .to_owned()
    })
}

/// E.g. `appmenu:minimize,maximize,close`: the left side's, a colon, then the
/// right side's.
fn gnome_layout(layout: &str) -> (Vec<Button>, Vec<Button>) {
    let (left, right) = layout.split_once(':').unwrap_or((layout, ""));
    let buttons = |side: &str| {
        side.split(',')
            .filter_map(|name| match name.trim() {
                "minimize" => Some(Button::Minimize),
                "maximize" => Some(Button::Maximize),
                "close" => Some(Button::Close),
                _ => None,
            })
            .collect()
    };
    (buttons(left), buttons(right))
}

/// E.g. `toggle-maximize`; MATE's spell it with underscores.
fn gnome_action(action: &str) -> Action {
    match action.replace('_', "-").as_str() {
        action if action.starts_with("toggle-maximize") => Action::Maximize,
        "minimize" => Action::Minimize,
        "menu" => Action::Menu,
        _ => Action::Nothing,
    }
}

fn kde_settings() -> Settings {
    let config = config_dir()
        .and_then(|dir| std::fs::read_to_string(dir.join("kwinrc")).ok())
        .unwrap_or_default();
    kwinrc_settings(&config)
}

/// KWin's own defaults stand for what `config` leaves out.
fn kwinrc_settings(config: &str) -> Settings {
    let mut settings = Settings::default();
    if let Some(left) = ini_value(config, "org.kde.kdecoration2", "ButtonsOnLeft") {
        settings.left = kde_buttons(left);
    }
    if let Some(right) = ini_value(config, "org.kde.kdecoration2", "ButtonsOnRight") {
        settings.right = kde_buttons(right);
    }
    if let Some(action) = ini_value(config, "Windows", "TitlebarDoubleClickCommand") {
        settings.double_click = kde_action(action);
    }
    settings
}

/// A letter a button, e.g. `IAX`.
fn kde_buttons(buttons: &str) -> Vec<Button> {
    buttons
        .chars()
        .filter_map(|letter| match letter {
            'I' => Some(Button::Minimize),
            'A' => Some(Button::Maximize),
            'X' => Some(Button::Close),
            _ => None,
        })
        .collect()
}

/// E.g. `Maximize`, or `Maximize (vertical only)`.
fn kde_action(action: &str) -> Action {
    match action {
        action if action.starts_with("Maximize") => Action::Maximize,
        "Minimize" => Action::Minimize,
        "Close" => Action::Close,
        _ => Action::Nothing,
    }
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

/// `key`'s value in `[group]` of an INI file.
fn ini_value<'a>(config: &'a str, group: &str, key: &str) -> Option<&'a str> {
    let mut in_group = false;
    for line in config.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_group = name == group;
        } else if in_group
            && let Some((name, value)) = line.split_once('=')
            && name.trim() == key
        {
            return Some(value.trim());
        }
    }
    None
}

fn xfce_settings() -> Settings {
    let mut settings = Settings::default();
    if let Some(layout) = xfconf("/general/button_layout") {
        (settings.left, settings.right) = xfce_layout(&layout);
    }
    if let Some(action) = xfconf("/general/double_click_action") {
        settings.double_click = xfce_action(&action);
    }
    settings
}

fn xfconf(property: &str) -> Option<String> {
    let output = Command::new("xfconf-query")
        .args(["-c", "xfwm4", "-p", property])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// A letter a button, and `|` the title, e.g. `O|HMC`.
fn xfce_layout(layout: &str) -> (Vec<Button>, Vec<Button>) {
    let (left, right) = layout.split_once('|').unwrap_or((layout, ""));
    let buttons = |side: &str| {
        side.chars()
            .filter_map(|letter| match letter {
                'H' => Some(Button::Minimize),
                'M' => Some(Button::Maximize),
                'C' => Some(Button::Close),
                _ => None,
            })
            .collect()
    };
    (buttons(left), buttons(right))
}

fn xfce_action(action: &str) -> Action {
    match action {
        "maximize" | "fill" => Action::Maximize,
        "hide" => Action::Minimize,
        _ => Action::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::*;

    #[test]
    fn finds_the_desktop() {
        assert_eq!(desktop_from("ubuntu:GNOME"), Some(Desktop::Gnome));
        assert_eq!(desktop_from("Budgie:GNOME"), Some(Desktop::Gnome));
        assert_eq!(desktop_from("kde"), Some(Desktop::Kde));
        assert_eq!(desktop_from("X-Cinnamon"), Some(Desktop::Cinnamon));
        assert_eq!(desktop_from("sway"), None);
        assert_eq!(desktop_from("Hyprland"), None);
        assert_eq!(desktop_from(""), None);
    }

    #[test]
    fn reads_gnome_layouts() {
        assert_eq!(gnome_layout("appmenu:close"), (vec![], vec![Close]));
        assert_eq!(
            gnome_layout("close,minimize,maximize:"),
            (vec![Close, Minimize, Maximize], vec![])
        );
        assert_eq!(gnome_layout("close"), (vec![Close], vec![]));
        assert_eq!(
            gnome_layout("menu:minimize,spacer,maximize,close"),
            (vec![], vec![Minimize, Maximize, Close])
        );
    }

    #[test]
    fn reads_gnome_actions() {
        assert_eq!(gnome_action("toggle-maximize"), Action::Maximize);
        assert_eq!(gnome_action("toggle-maximize-vertically"), Action::Maximize);
        assert_eq!(gnome_action("toggle_maximize"), Action::Maximize);
        assert_eq!(gnome_action("minimize"), Action::Minimize);
        assert_eq!(gnome_action("menu"), Action::Menu);
        assert_eq!(gnome_action("toggle-shade"), Action::Nothing);
        assert_eq!(gnome_action("none"), Action::Nothing);
    }

    #[test]
    fn reads_kwinrc() {
        assert_eq!(kwinrc_settings(""), Settings::default());
        let config = "\
[Windows]
TitlebarDoubleClickCommand=Minimize

[org.kde.kdecoration2]
ButtonsOnLeft=XIA
ButtonsOnRight=
";
        assert_eq!(
            kwinrc_settings(config),
            Settings {
                left: vec![Close, Minimize, Maximize],
                right: vec![],
                double_click: Action::Minimize,
            }
        );
        let config = "[Windows]\nTitlebarDoubleClickCommand=Shade\n";
        assert_eq!(kwinrc_settings(config).double_click, Action::Nothing);
    }

    #[test]
    fn reads_xfce_layouts() {
        assert_eq!(
            xfce_layout("O|HMC"),
            (vec![], vec![Minimize, Maximize, Close])
        );
        assert_eq!(
            xfce_layout("CHM|"),
            (vec![Close, Minimize, Maximize], vec![])
        );
        assert_eq!(xfce_action("hide"), Action::Minimize);
        assert_eq!(xfce_action("shade"), Action::Nothing);
    }
}
