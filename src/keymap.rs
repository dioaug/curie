//! The app's key bindings. A text field's own editing keys are bound in
//! `text_input`.
//!
//! When bindings in several contexts match a key, gpui tries the one for the
//! innermost context first: the focused view's before the workspace's.

use gpui::{App, KeyBinding};

use crate::actions::{
    Cancel, Edit, EditAtStart, MoveDown, MoveToBottom, MoveToTop, MoveUp, NewAbove, NewBelow,
};
use crate::workspace::views::task_list::{
    Delete, MoveTaskDown, MoveTaskUp, ToggleDone, ToggleVisual,
};
use crate::workspace::{CommandMode, OpenEntry, ToggleSwitchMode};

/// Call once at startup.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(bindings());
}

fn bindings() -> Vec<KeyBinding> {
    const SWITCH: &str = "Workspace && mode == switch";
    // While a text field has the keys, `:` and the like are typed into it.
    const TASK_LIST: &str = "TaskList && !TextInput";

    vec![
        KeyBinding::new("ctrl-s", ToggleSwitchMode, Some("Workspace")),
        KeyBinding::new(
            ":",
            CommandMode,
            Some("Workspace && mode != switch && !TextInput"),
        ),
        KeyBinding::new("escape", Cancel, Some("Workspace && mode == command")),
        KeyBinding::new("escape", Cancel, Some("Workspace && mode == edit")),
        KeyBinding::new("escape", Cancel, Some("Workspace && mode == new")),
        KeyBinding::new("j", MoveDown, Some(SWITCH)),
        KeyBinding::new("down", MoveDown, Some(SWITCH)),
        KeyBinding::new("k", MoveUp, Some(SWITCH)),
        KeyBinding::new("up", MoveUp, Some(SWITCH)),
        KeyBinding::new("g", MoveToTop, Some(SWITCH)),
        KeyBinding::new("shift-g", MoveToBottom, Some(SWITCH)),
        KeyBinding::new("i", Edit, Some(SWITCH)),
        KeyBinding::new("a", Edit, Some(SWITCH)),
        KeyBinding::new("shift-i", EditAtStart, Some(SWITCH)),
        KeyBinding::new("o", NewBelow, Some(SWITCH)),
        KeyBinding::new("shift-o", NewAbove, Some(SWITCH)),
        KeyBinding::new("enter", OpenEntry, Some(SWITCH)),
        KeyBinding::new("space", OpenEntry, Some(SWITCH)),
        KeyBinding::new("escape", Cancel, Some(SWITCH)),
        KeyBinding::new("escape", Cancel, Some("TaskList")),
        KeyBinding::new("j", MoveDown, Some(TASK_LIST)),
        KeyBinding::new("down", MoveDown, Some(TASK_LIST)),
        KeyBinding::new("k", MoveUp, Some(TASK_LIST)),
        KeyBinding::new("up", MoveUp, Some(TASK_LIST)),
        KeyBinding::new("g", MoveToTop, Some(TASK_LIST)),
        KeyBinding::new("shift-g", MoveToBottom, Some(TASK_LIST)),
        KeyBinding::new("i", Edit, Some("TaskList && mode == normal")),
        KeyBinding::new("a", Edit, Some("TaskList && mode == normal")),
        KeyBinding::new("shift-i", EditAtStart, Some("TaskList && mode == normal")),
        KeyBinding::new("o", NewBelow, Some(TASK_LIST)),
        KeyBinding::new("shift-o", NewAbove, Some(TASK_LIST)),
        KeyBinding::new("v", ToggleVisual, Some(TASK_LIST)),
        KeyBinding::new("shift-v", ToggleVisual, Some(TASK_LIST)),
        KeyBinding::new("x", ToggleDone, Some(TASK_LIST)),
        KeyBinding::new("space", ToggleDone, Some(TASK_LIST)),
        KeyBinding::new("enter", ToggleDone, Some(TASK_LIST)),
        KeyBinding::new("d", Delete, Some(TASK_LIST)),
        KeyBinding::new("ctrl-j", MoveTaskDown, Some("TaskList && mode != edit")),
        KeyBinding::new("ctrl-k", MoveTaskUp, Some("TaskList && mode != edit")),
    ]
}

#[cfg(test)]
mod tests {
    use gpui::{Action, KeyContext, Keymap, Keystroke};

    use super::*;

    /// The action `key` runs with `contexts` (outermost first) on the focus
    /// path, as gpui picks it.
    fn action_for(key: &str, contexts: &[&str]) -> Option<Box<dyn Action>> {
        let keymap = Keymap::new(bindings());
        let contexts: Vec<KeyContext> = contexts
            .iter()
            .map(|context| KeyContext::parse(context).unwrap())
            .collect();
        let (bindings, _) = keymap.bindings_for_input(&[Keystroke::parse(key).unwrap()], &contexts);
        bindings
            .first()
            .map(|binding| binding.action().boxed_clone())
    }

    fn runs(key: &str, contexts: &[&str], action: &dyn Action) -> bool {
        action_for(key, contexts).is_some_and(|found| found.partial_eq(action))
    }

    const NORMAL: &[&str] = &["Workspace", "TaskList mode=normal"];
    const VISUAL: &[&str] = &["Workspace", "TaskList mode=visual"];
    const EDIT: &[&str] = &["Workspace", "TaskList mode=edit", "TextInput"];
    const NEW: &[&str] = &["Workspace", "TaskList mode=new", "TextInput"];
    const SWITCH: &[&str] = &["Workspace mode=switch"];
    const COMMAND: &[&str] = &["Workspace mode=command", "TextInput"];
    /// A sidebar item's title being edited.
    const TITLE: &[&str] = &["Workspace mode=edit", "TextInput"];
    /// A new sidebar item's title being typed.
    const NEW_TITLE: &[&str] = &["Workspace mode=new", "TextInput"];
    const BOARD: &[&str] = &["Workspace", "Board"];

    #[test]
    fn colon_opens_command_mode_unless_typing() {
        assert!(runs(":", NORMAL, &CommandMode));
        assert!(runs(":", VISUAL, &CommandMode));
        assert!(runs(":", BOARD, &CommandMode));
        for contexts in [EDIT, NEW, SWITCH, COMMAND, TITLE, NEW_TITLE] {
            assert!(action_for(":", contexts).is_none());
        }
    }

    #[test]
    fn ctrl_s_toggles_switch_mode_anywhere() {
        for contexts in [
            NORMAL, VISUAL, EDIT, NEW, SWITCH, COMMAND, TITLE, NEW_TITLE, BOARD,
        ] {
            assert!(runs("ctrl-s", contexts, &ToggleSwitchMode));
        }
    }

    #[test]
    fn escape_cancels_wherever_a_mode_is_on() {
        for contexts in [NORMAL, VISUAL, EDIT, NEW, SWITCH, COMMAND, TITLE, NEW_TITLE] {
            assert!(runs("escape", contexts, &Cancel));
        }
        assert!(action_for("escape", BOARD).is_none());
    }

    #[test]
    fn letters_are_typed_while_editing() {
        for key in ["j", "g", "i", "o", "v", "x", "d", "space", "enter"] {
            assert!(action_for(key, EDIT).is_none(), "{key}");
            assert!(action_for(key, NEW).is_none(), "{key}");
            assert!(action_for(key, TITLE).is_none(), "{key}");
            assert!(action_for(key, NEW_TITLE).is_none(), "{key}");
        }
    }

    #[test]
    fn j_moves_through_whatever_has_the_keys() {
        assert!(runs("j", NORMAL, &MoveDown));
        assert!(runs("j", VISUAL, &MoveDown));
        assert!(runs("j", SWITCH, &MoveDown));
        assert!(action_for("j", BOARD).is_none());
    }

    #[test]
    fn enter_opens_the_entry_in_switch_mode() {
        assert!(runs("enter", SWITCH, &OpenEntry));
        assert!(runs("enter", NORMAL, &ToggleDone));
    }

    #[test]
    fn editing_starts_only_from_normal_or_switch_mode() {
        assert!(runs("i", NORMAL, &Edit));
        assert!(runs("shift-i", NORMAL, &EditAtStart));
        assert!(action_for("i", VISUAL).is_none());
        assert!(runs("i", SWITCH, &Edit));
        assert!(runs("a", SWITCH, &Edit));
        assert!(runs("shift-i", SWITCH, &EditAtStart));
    }

    #[test]
    fn o_adds_to_whatever_has_the_keys() {
        assert!(runs("o", NORMAL, &NewBelow));
        assert!(runs("shift-o", VISUAL, &NewAbove));
        assert!(runs("o", SWITCH, &NewBelow));
        assert!(runs("shift-o", SWITCH, &NewAbove));
    }

    #[test]
    fn ctrl_j_moves_tasks_except_while_editing() {
        assert!(runs("ctrl-j", NORMAL, &MoveTaskDown));
        assert!(runs("ctrl-j", VISUAL, &MoveTaskDown));
        assert!(runs("ctrl-j", NEW, &MoveTaskDown));
        assert!(action_for("ctrl-j", EDIT).is_none());
    }
}
