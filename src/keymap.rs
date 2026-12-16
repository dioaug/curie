//! The app's key bindings. A text field's own editing keys are bound in
//! `text_input`.
//!
//! When bindings in several contexts match a key, gpui tries the one for the
//! innermost context first: the focused view's before the workspace's.

use gpui::{App, KeyBinding};

use crate::actions::{
    Cancel, Delete, Edit, EditAtStart, MoveDown, MoveToBottom, MoveToTop, MoveUp, NewAbove,
    NewBelow, NextTab, PrevTab, ToggleVisual,
};
use crate::components::confirm_dialog::{NextButton, PressButton, PrevButton};
use crate::workspace::command_palette::{
    Back, Confirm, CopyAll, CutAll, DeleteSelection, ExtendEnd, ExtendHome, ExtendLeft,
    ExtendRight, ExtendWordLeft, ExtendWordRight, MoveEnd, MoveHome, MoveLeft, MoveRight,
    MoveWordLeft, MoveWordRight, NextField, PasteOver, PrevField, SelectAbove, SelectAll,
    SelectBelow,
};
use crate::workspace::views::board::{
    MoveCardDown, MoveCardLeft, MoveCardRight, MoveCardUp, MoveColumnLeft, MoveColumnRight,
    NextCardField, NextColumn, OpenCard, PrevCardField, PrevColumn,
};
use crate::workspace::views::task_list::{MoveTaskDown, MoveTaskUp, ToggleDone};
use crate::workspace::views::type_picker::PickType;
use crate::workspace::{CommandMode, MoveEntryDown, MoveEntryUp, OpenEntry, ToggleSwitchMode};

/// Call once at startup.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(bindings());
}

fn bindings() -> Vec<KeyBinding> {
    // Still on under a dialog, which has the keys.
    const SWITCH: &str = "Workspace && mode == switch && !Dialog";
    // While a text field has the keys, `:` and the like are typed into it.
    const TASK_LIST: &str = "TaskList && !TextInput";
    const PALETTE_FIELD: &str = "CommandPalette > TextInput";
    // The palette itself has the keys only with a selection across fields.
    const PALETTE: &str = "CommandPalette && !TextInput";
    // While a card is edited, keys are typed into its fields.
    const BOARD: &str = "Board && !TextInput";
    // The keys for the cards, which the Columns tab hides.
    const BOARD_CARDS: &str = "Board && tab == cards && !TextInput";
    const BOARD_COLUMNS: &str = "Board && tab == columns && !TextInput";
    // A Visual selection takes only the keys that extend, move, delete or
    // leave it.
    const BOARD_NORMAL: &str = "Board && mode == normal";
    const BOARD_CARDS_NORMAL: &str = "Board && tab == cards && mode == normal";
    const BOARD_VISUAL: &str = "Board && mode == visual";
    // A card or column being edited, or added.
    const BOARD_TYPING: &str = "Board && (mode == edit || mode == new)";

    vec![
        // A dialog keeps the keys till it's closed.
        KeyBinding::new("ctrl-s", ToggleSwitchMode, Some("Workspace && !Dialog")),
        KeyBinding::new(
            ":",
            CommandMode,
            Some("Workspace && mode != switch && mode != command && !TextInput && !Dialog"),
        ),
        KeyBinding::new("escape", Cancel, Some("Dialog")),
        KeyBinding::new("h", PrevButton, Some("ConfirmDialog")),
        KeyBinding::new("left", PrevButton, Some("ConfirmDialog")),
        KeyBinding::new("k", PrevButton, Some("ConfirmDialog")),
        KeyBinding::new("up", PrevButton, Some("ConfirmDialog")),
        KeyBinding::new("l", NextButton, Some("ConfirmDialog")),
        KeyBinding::new("right", NextButton, Some("ConfirmDialog")),
        KeyBinding::new("j", NextButton, Some("ConfirmDialog")),
        KeyBinding::new("down", NextButton, Some("ConfirmDialog")),
        KeyBinding::new("enter", PressButton, Some("ConfirmDialog")),
        KeyBinding::new("space", PressButton, Some("ConfirmDialog")),
        KeyBinding::new("escape", Cancel, Some("Workspace && mode == command")),
        KeyBinding::new("escape", Cancel, Some("Workspace && mode == edit")),
        KeyBinding::new("escape", Cancel, Some("Workspace && mode == new")),
        KeyBinding::new("down", SelectBelow, Some("CommandPalette")),
        KeyBinding::new("up", SelectAbove, Some("CommandPalette")),
        KeyBinding::new("ctrl-j", SelectBelow, Some("CommandPalette")),
        KeyBinding::new("ctrl-k", SelectAbove, Some("CommandPalette")),
        KeyBinding::new("tab", NextField, Some("CommandPalette")),
        KeyBinding::new("ctrl-space", NextField, Some("CommandPalette")),
        KeyBinding::new("shift-tab", PrevField, Some("CommandPalette")),
        // Bound after a text field's own keys, so these are tried first: each
        // passes the key on to the field unless it's for the whole command.
        KeyBinding::new("backspace", Back, Some(PALETTE_FIELD)),
        KeyBinding::new("left", MoveLeft, Some(PALETTE_FIELD)),
        KeyBinding::new("right", MoveRight, Some(PALETTE_FIELD)),
        KeyBinding::new("ctrl-left", MoveWordLeft, Some(PALETTE_FIELD)),
        KeyBinding::new("ctrl-right", MoveWordRight, Some(PALETTE_FIELD)),
        KeyBinding::new("secondary-a", SelectAll, Some(PALETTE_FIELD)),
        KeyBinding::new("secondary-c", CopyAll, Some(PALETTE_FIELD)),
        KeyBinding::new("secondary-x", CutAll, Some(PALETTE_FIELD)),
        KeyBinding::new("shift-left", ExtendLeft, Some(PALETTE_FIELD)),
        KeyBinding::new("shift-right", ExtendRight, Some(PALETTE_FIELD)),
        KeyBinding::new("ctrl-shift-left", ExtendWordLeft, Some(PALETTE_FIELD)),
        KeyBinding::new("ctrl-shift-right", ExtendWordRight, Some(PALETTE_FIELD)),
        KeyBinding::new("shift-home", ExtendHome, Some(PALETTE_FIELD)),
        KeyBinding::new("shift-end", ExtendEnd, Some(PALETTE_FIELD)),
        KeyBinding::new("shift-left", ExtendLeft, Some(PALETTE)),
        KeyBinding::new("shift-right", ExtendRight, Some(PALETTE)),
        KeyBinding::new("ctrl-shift-left", ExtendWordLeft, Some(PALETTE)),
        KeyBinding::new("ctrl-shift-right", ExtendWordRight, Some(PALETTE)),
        KeyBinding::new("shift-home", ExtendHome, Some(PALETTE)),
        KeyBinding::new("shift-end", ExtendEnd, Some(PALETTE)),
        KeyBinding::new("left", MoveLeft, Some(PALETTE)),
        KeyBinding::new("right", MoveRight, Some(PALETTE)),
        KeyBinding::new("ctrl-left", MoveWordLeft, Some(PALETTE)),
        KeyBinding::new("ctrl-right", MoveWordRight, Some(PALETTE)),
        KeyBinding::new("home", MoveHome, Some(PALETTE)),
        KeyBinding::new("end", MoveEnd, Some(PALETTE)),
        KeyBinding::new("backspace", DeleteSelection, Some(PALETTE)),
        KeyBinding::new("delete", DeleteSelection, Some(PALETTE)),
        KeyBinding::new("ctrl-backspace", DeleteSelection, Some(PALETTE)),
        KeyBinding::new("secondary-a", SelectAll, Some(PALETTE)),
        KeyBinding::new("secondary-c", CopyAll, Some(PALETTE)),
        KeyBinding::new("secondary-x", CutAll, Some(PALETTE)),
        KeyBinding::new("secondary-v", PasteOver, Some(PALETTE)),
        KeyBinding::new("enter", Confirm, Some(PALETTE)),
        KeyBinding::new("j", MoveDown, Some(SWITCH)),
        KeyBinding::new("down", MoveDown, Some(SWITCH)),
        KeyBinding::new("ctrl-j", MoveDown, Some(SWITCH)),
        KeyBinding::new("k", MoveUp, Some(SWITCH)),
        KeyBinding::new("up", MoveUp, Some(SWITCH)),
        KeyBinding::new("ctrl-k", MoveUp, Some(SWITCH)),
        KeyBinding::new("g", MoveToTop, Some(SWITCH)),
        KeyBinding::new("shift-g", MoveToBottom, Some(SWITCH)),
        KeyBinding::new("i", Edit, Some(SWITCH)),
        KeyBinding::new("a", Edit, Some(SWITCH)),
        KeyBinding::new("shift-i", EditAtStart, Some(SWITCH)),
        KeyBinding::new("o", NewBelow, Some(SWITCH)),
        KeyBinding::new("shift-o", NewAbove, Some(SWITCH)),
        KeyBinding::new("d", Delete, Some(SWITCH)),
        KeyBinding::new("enter", OpenEntry, Some(SWITCH)),
        KeyBinding::new("space", OpenEntry, Some(SWITCH)),
        KeyBinding::new("escape", Cancel, Some(SWITCH)),
        KeyBinding::new("ctrl-shift-j", MoveEntryDown, Some(SWITCH)),
        KeyBinding::new("ctrl-shift-k", MoveEntryUp, Some(SWITCH)),
        KeyBinding::new("j", MoveDown, Some("TypePicker")),
        KeyBinding::new("down", MoveDown, Some("TypePicker")),
        KeyBinding::new("ctrl-j", MoveDown, Some("TypePicker")),
        KeyBinding::new("k", MoveUp, Some("TypePicker")),
        KeyBinding::new("up", MoveUp, Some("TypePicker")),
        KeyBinding::new("ctrl-k", MoveUp, Some("TypePicker")),
        KeyBinding::new("g", MoveToTop, Some("TypePicker")),
        KeyBinding::new("shift-g", MoveToBottom, Some("TypePicker")),
        KeyBinding::new("enter", PickType, Some("TypePicker")),
        KeyBinding::new("space", PickType, Some("TypePicker")),
        KeyBinding::new("escape", Cancel, Some("TaskList")),
        KeyBinding::new("j", MoveDown, Some(TASK_LIST)),
        KeyBinding::new("down", MoveDown, Some(TASK_LIST)),
        KeyBinding::new("ctrl-j", MoveDown, Some(TASK_LIST)),
        KeyBinding::new("k", MoveUp, Some(TASK_LIST)),
        KeyBinding::new("up", MoveUp, Some(TASK_LIST)),
        KeyBinding::new("ctrl-k", MoveUp, Some(TASK_LIST)),
        KeyBinding::new("tab", NextTab, Some(TASK_LIST)),
        KeyBinding::new("shift-tab", PrevTab, Some(TASK_LIST)),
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
        KeyBinding::new("j", MoveDown, Some(BOARD_CARDS)),
        KeyBinding::new("down", MoveDown, Some(BOARD_CARDS)),
        KeyBinding::new("ctrl-j", MoveDown, Some(BOARD_CARDS)),
        KeyBinding::new("k", MoveUp, Some(BOARD_CARDS)),
        KeyBinding::new("up", MoveUp, Some(BOARD_CARDS)),
        KeyBinding::new("ctrl-k", MoveUp, Some(BOARD_CARDS)),
        // The first and last card, or on the Columns tab, column.
        KeyBinding::new("g", MoveToTop, Some(BOARD)),
        KeyBinding::new("shift-g", MoveToBottom, Some(BOARD)),
        KeyBinding::new("h", PrevColumn, Some(BOARD)),
        KeyBinding::new("left", PrevColumn, Some(BOARD)),
        KeyBinding::new("l", NextColumn, Some(BOARD)),
        KeyBinding::new("right", NextColumn, Some(BOARD)),
        KeyBinding::new("ctrl-shift-j", MoveCardDown, Some(BOARD_CARDS)),
        KeyBinding::new("ctrl-shift-k", MoveCardUp, Some(BOARD_CARDS)),
        KeyBinding::new("ctrl-shift-h", MoveCardLeft, Some(BOARD_CARDS)),
        KeyBinding::new("ctrl-shift-l", MoveCardRight, Some(BOARD_CARDS)),
        KeyBinding::new("space", OpenCard, Some(BOARD_CARDS_NORMAL)),
        KeyBinding::new("v", ToggleVisual, Some(BOARD)),
        KeyBinding::new("shift-v", ToggleVisual, Some(BOARD)),
        KeyBinding::new("escape", Cancel, Some(BOARD_VISUAL)),
        KeyBinding::new("d", Delete, Some(BOARD)),
        KeyBinding::new("ctrl-shift-h", MoveColumnLeft, Some(BOARD_COLUMNS)),
        KeyBinding::new("ctrl-shift-k", MoveColumnLeft, Some(BOARD_COLUMNS)),
        KeyBinding::new("ctrl-shift-l", MoveColumnRight, Some(BOARD_COLUMNS)),
        KeyBinding::new("ctrl-shift-j", MoveColumnRight, Some(BOARD_COLUMNS)),
        KeyBinding::new("tab", NextTab, Some(BOARD)),
        KeyBinding::new("shift-tab", PrevTab, Some(BOARD)),
        KeyBinding::new("i", Edit, Some(BOARD_NORMAL)),
        KeyBinding::new("a", Edit, Some(BOARD_NORMAL)),
        KeyBinding::new("shift-i", EditAtStart, Some(BOARD_NORMAL)),
        KeyBinding::new("o", NewBelow, Some(BOARD_NORMAL)),
        KeyBinding::new("shift-o", NewAbove, Some(BOARD_NORMAL)),
        KeyBinding::new("escape", Cancel, Some(BOARD_TYPING)),
        KeyBinding::new("tab", NextCardField, Some(BOARD_TYPING)),
        KeyBinding::new("shift-tab", PrevCardField, Some(BOARD_TYPING)),
        KeyBinding::new(
            "ctrl-shift-j",
            MoveTaskDown,
            Some("TaskList && mode != edit"),
        ),
        KeyBinding::new("ctrl-shift-k", MoveTaskUp, Some("TaskList && mode != edit")),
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
    const COMMAND: &[&str] = &["Workspace mode=command", "CommandPalette", "TextInput"];
    const DIALOG: &[&str] = &["Workspace", "Dialog"];
    const CONFIRM: &[&str] = &["Workspace", "Dialog", "ConfirmDialog"];
    /// A selection across the palette's fields: the palette has the keys.
    const PALETTE: &[&str] = &["Workspace mode=command", "CommandPalette"];
    /// A sidebar item's title being edited.
    const TITLE: &[&str] = &["Workspace mode=edit", "TextInput"];
    /// A new sidebar item's title being typed.
    const NEW_TITLE: &[&str] = &["Workspace mode=new", "TextInput"];
    const BOARD: &[&str] = &["Workspace", "Board tab=cards mode=normal"];
    const TYPE_PICKER: &[&str] = &["Workspace", "TypePicker"];
    const BOARD_COLUMNS: &[&str] = &["Workspace", "Board tab=columns mode=normal"];
    const BOARD_VISUAL: &[&str] = &["Workspace", "Board tab=cards mode=visual"];
    const BOARD_COLUMNS_VISUAL: &[&str] = &["Workspace", "Board tab=columns mode=visual"];
    /// A card's field being edited.
    const BOARD_EDIT: &[&str] = &["Workspace", "Board tab=cards mode=edit", "TextInput"];
    /// A card being added.
    const BOARD_NEW: &[&str] = &["Workspace", "Board tab=cards mode=new", "TextInput"];

    #[test]
    fn colon_opens_command_mode_unless_typing() {
        assert!(runs(":", NORMAL, &CommandMode));
        assert!(runs(":", VISUAL, &CommandMode));
        assert!(runs(":", BOARD, &CommandMode));
        for contexts in [EDIT, NEW, SWITCH, COMMAND, PALETTE, TITLE, NEW_TITLE] {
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
        assert!(runs("j", BOARD, &MoveDown));
        assert!(runs("j", TYPE_PICKER, &MoveDown));
    }

    #[test]
    fn enter_and_space_pick_the_view_type() {
        assert!(runs("enter", TYPE_PICKER, &PickType));
        assert!(runs("space", TYPE_PICKER, &PickType));
        assert!(runs(":", TYPE_PICKER, &CommandMode));
    }

    #[test]
    fn the_board_moves_through_cards_and_columns() {
        assert!(runs("k", BOARD, &MoveUp));
        assert!(runs("ctrl-j", BOARD, &MoveDown));
        assert!(runs("h", BOARD, &PrevColumn));
        assert!(runs("l", BOARD, &NextColumn));
        assert!(runs("ctrl-shift-j", BOARD, &MoveCardDown));
        assert!(runs("ctrl-shift-k", BOARD, &MoveCardUp));
        assert!(runs("ctrl-shift-h", BOARD, &MoveCardLeft));
        assert!(runs("ctrl-shift-l", BOARD, &MoveCardRight));
        assert!(runs("space", BOARD, &OpenCard));
        // A dialog over the board keeps the keys.
        let dialog = &["Workspace", "Dialog"];
        for key in ["j", "l", "space", "ctrl-shift-l", "tab"] {
            assert!(action_for(key, dialog).is_none(), "{key}");
        }
    }

    #[test]
    fn the_columns_tab_moves_whole_columns_and_leaves_the_cards() {
        assert!(runs("h", BOARD_COLUMNS, &PrevColumn));
        assert!(runs("l", BOARD_COLUMNS, &NextColumn));
        assert!(runs("ctrl-shift-h", BOARD_COLUMNS, &MoveColumnLeft));
        assert!(runs("ctrl-shift-k", BOARD_COLUMNS, &MoveColumnLeft));
        assert!(runs("ctrl-shift-l", BOARD_COLUMNS, &MoveColumnRight));
        assert!(runs("ctrl-shift-j", BOARD_COLUMNS, &MoveColumnRight));
        assert!(runs("shift-tab", BOARD_COLUMNS, &PrevTab));
        assert!(runs("g", BOARD_COLUMNS, &MoveToTop));
        assert!(runs("shift-g", BOARD_COLUMNS, &MoveToBottom));
        for key in ["j", "k", "down", "up", "ctrl-j", "ctrl-k", "space"] {
            assert!(action_for(key, BOARD_COLUMNS).is_none(), "{key}");
        }
    }

    #[test]
    fn i_edits_a_card_or_column_and_tab_goes_round_the_fields() {
        assert!(runs("i", BOARD, &Edit));
        assert!(runs("a", BOARD, &Edit));
        assert!(runs("shift-i", BOARD, &EditAtStart));
        assert!(runs("i", BOARD_COLUMNS, &Edit));
        assert!(runs("a", BOARD_COLUMNS, &Edit));
        assert!(runs("shift-i", BOARD_COLUMNS, &EditAtStart));
        assert!(runs("tab", BOARD_EDIT, &NextCardField));
        assert!(runs("shift-tab", BOARD_EDIT, &PrevCardField));
        assert!(runs("escape", BOARD_EDIT, &Cancel));
        assert!(runs("ctrl-s", BOARD_EDIT, &ToggleSwitchMode));
        for key in ["i", "a", "shift-i", "j", "h", "space", "ctrl-shift-j", "ctrl-shift-l"] {
            assert!(action_for(key, BOARD_EDIT).is_none(), "{key}");
        }
    }

    #[test]
    fn o_adds_a_card_or_column_and_tab_goes_round_its_fields() {
        assert!(runs("o", BOARD, &NewBelow));
        assert!(runs("shift-o", BOARD, &NewAbove));
        assert!(runs("o", BOARD_COLUMNS, &NewBelow));
        assert!(runs("shift-o", BOARD_COLUMNS, &NewAbove));
        assert!(action_for("o", BOARD_VISUAL).is_none());
        assert!(runs("tab", BOARD_NEW, &NextCardField));
        assert!(runs("shift-tab", BOARD_NEW, &PrevCardField));
        assert!(runs("escape", BOARD_NEW, &Cancel));
        for key in ["o", "i", "j", "d", "v", "space", "ctrl-shift-j"] {
            assert!(action_for(key, BOARD_NEW).is_none(), "{key}");
        }
    }

    #[test]
    fn v_selects_cards_to_move_or_delete() {
        assert!(runs("v", BOARD, &ToggleVisual));
        assert!(runs("shift-v", BOARD, &ToggleVisual));
        assert!(runs("v", BOARD_VISUAL, &ToggleVisual));
        assert!(runs("escape", BOARD_VISUAL, &Cancel));
        assert!(runs("j", BOARD_VISUAL, &MoveDown));
        assert!(runs("k", BOARD_VISUAL, &MoveUp));
        assert!(runs("shift-g", BOARD_VISUAL, &MoveToBottom));
        assert!(runs("l", BOARD_VISUAL, &NextColumn));
        assert!(runs("ctrl-shift-j", BOARD_VISUAL, &MoveCardDown));
        assert!(runs("ctrl-shift-l", BOARD_VISUAL, &MoveCardRight));
        assert!(runs("d", BOARD_VISUAL, &Delete));
        assert!(runs("d", BOARD, &Delete));
        for key in ["i", "a", "shift-i", "space"] {
            assert!(action_for(key, BOARD_VISUAL).is_none(), "{key}");
        }
    }

    #[test]
    fn v_selects_columns_to_move_or_delete() {
        assert!(runs("v", BOARD_COLUMNS, &ToggleVisual));
        assert!(runs("v", BOARD_COLUMNS_VISUAL, &ToggleVisual));
        assert!(runs("escape", BOARD_COLUMNS_VISUAL, &Cancel));
        assert!(runs("h", BOARD_COLUMNS_VISUAL, &PrevColumn));
        assert!(runs("l", BOARD_COLUMNS_VISUAL, &NextColumn));
        assert!(runs("ctrl-shift-h", BOARD_COLUMNS_VISUAL, &MoveColumnLeft));
        assert!(runs("ctrl-shift-j", BOARD_COLUMNS_VISUAL, &MoveColumnRight));
        assert!(runs("shift-g", BOARD_COLUMNS_VISUAL, &MoveToBottom));
        assert!(runs("d", BOARD_COLUMNS_VISUAL, &Delete));
        assert!(runs("d", BOARD_COLUMNS, &Delete));
        for key in ["i", "j", "space"] {
            assert!(action_for(key, BOARD_COLUMNS_VISUAL).is_none(), "{key}");
        }
    }

    #[test]
    fn enter_opens_the_entry_in_switch_mode() {
        assert!(runs("enter", SWITCH, &OpenEntry));
        assert!(runs("enter", NORMAL, &ToggleDone));
    }

    #[test]
    fn d_deletes_the_entry_in_switch_mode() {
        assert!(runs("d", SWITCH, &Delete));
        // Confirmed first, in a dialog, which has the keys.
        let confirm = &["Workspace mode=switch", "Dialog", "ConfirmDialog"];
        assert!(runs("j", confirm, &NextButton));
        assert!(runs("enter", confirm, &PressButton));
        assert!(runs("escape", confirm, &Cancel));
        for key in ["d", "g", "i", "o", "ctrl-j", "ctrl-s", "ctrl-shift-j"] {
            assert!(action_for(key, confirm).is_none(), "{key}");
        }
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
    fn the_command_palette_has_its_own_keys() {
        assert!(runs("escape", COMMAND, &Cancel));
        assert!(runs("escape", PALETTE, &Cancel));
        assert!(runs("down", COMMAND, &SelectBelow));
        assert!(runs("up", COMMAND, &SelectAbove));
        assert!(runs("tab", COMMAND, &NextField));
        assert!(runs("ctrl-space", COMMAND, &NextField));
        assert!(runs("ctrl-space", PALETTE, &NextField));
        assert!(runs("shift-tab", COMMAND, &PrevField));
        assert!(runs("backspace", COMMAND, &Back));
        assert!(runs("left", COMMAND, &MoveLeft));
        assert!(runs("right", COMMAND, &MoveRight));
        assert!(runs("ctrl-left", COMMAND, &MoveWordLeft));
        assert!(runs("ctrl-right", COMMAND, &MoveWordRight));
        assert!(runs("ctrl-a", COMMAND, &SelectAll));
        assert!(runs("ctrl-c", COMMAND, &CopyAll));
        assert!(runs("ctrl-x", COMMAND, &CutAll));
        for key in ["backspace", "left", "ctrl-left", "ctrl-a", "ctrl-c"] {
            assert!(action_for(key, EDIT).is_none(), "{key}");
        }
        for key in ["j", "g", "i", "o", "space", "enter"] {
            assert!(action_for(key, COMMAND).is_none(), "{key}");
        }
    }

    #[test]
    fn selecting_goes_on_across_the_palette_fields() {
        for contexts in [COMMAND, PALETTE] {
            assert!(runs("shift-left", contexts, &ExtendLeft));
            assert!(runs("shift-right", contexts, &ExtendRight));
            assert!(runs("ctrl-shift-left", contexts, &ExtendWordLeft));
            assert!(runs("ctrl-shift-right", contexts, &ExtendWordRight));
            assert!(runs("shift-home", contexts, &ExtendHome));
            assert!(runs("shift-end", contexts, &ExtendEnd));
        }
        for key in ["shift-left", "ctrl-shift-right", "shift-home"] {
            assert!(action_for(key, EDIT).is_none(), "{key}");
        }
    }

    #[test]
    fn a_selection_across_fields_takes_the_fields_keys() {
        assert!(runs("left", PALETTE, &MoveLeft));
        assert!(runs("ctrl-right", PALETTE, &MoveWordRight));
        assert!(runs("home", PALETTE, &MoveHome));
        assert!(runs("backspace", PALETTE, &DeleteSelection));
        assert!(runs("delete", PALETTE, &DeleteSelection));
        assert!(runs("ctrl-a", PALETTE, &SelectAll));
        assert!(runs("ctrl-c", PALETTE, &CopyAll));
        assert!(runs("ctrl-v", PALETTE, &PasteOver));
        assert!(runs("enter", PALETTE, &Confirm));
        // Typed over it, not run.
        for key in ["j", "g", "space"] {
            assert!(action_for(key, PALETTE).is_none(), "{key}");
        }
        // In a field, they're the field's own.
        for key in ["home", "delete", "ctrl-v"] {
            assert!(action_for(key, COMMAND).is_none(), "{key}");
        }
    }

    #[test]
    fn a_dialog_keeps_the_keys() {
        assert!(runs("escape", DIALOG, &Cancel));
        for key in [":", "ctrl-s", "j", "ctrl-l"] {
            assert!(action_for(key, DIALOG).is_none(), "{key}");
        }
    }

    #[test]
    fn a_confirm_dialog_moves_through_its_buttons() {
        for key in ["h", "k", "left", "up"] {
            assert!(runs(key, CONFIRM, &PrevButton), "{key}");
        }
        for key in ["l", "j", "right", "down"] {
            assert!(runs(key, CONFIRM, &NextButton), "{key}");
        }
        assert!(runs("enter", CONFIRM, &PressButton));
        assert!(runs("space", CONFIRM, &PressButton));
        assert!(runs("escape", CONFIRM, &Cancel));
        for key in [":", "ctrl-s"] {
            assert!(action_for(key, CONFIRM).is_none(), "{key}");
        }
    }

    #[test]
    fn ctrl_shift_j_moves_tasks_except_while_editing() {
        assert!(runs("ctrl-shift-j", NORMAL, &MoveTaskDown));
        assert!(runs("ctrl-shift-j", VISUAL, &MoveTaskDown));
        assert!(runs("ctrl-shift-j", NEW, &MoveTaskDown));
        assert!(runs("ctrl-shift-k", NORMAL, &MoveTaskUp));
        assert!(action_for("ctrl-shift-j", EDIT).is_none());
    }

    #[test]
    fn ctrl_shift_j_moves_sidebar_entries_in_switch_mode() {
        assert!(runs("ctrl-shift-j", SWITCH, &MoveEntryDown));
        assert!(runs("ctrl-shift-k", SWITCH, &MoveEntryUp));
        for contexts in [TITLE, NEW_TITLE] {
            assert!(action_for("ctrl-shift-j", contexts).is_none());
        }
    }

    #[test]
    fn ctrl_j_and_k_move_as_j_and_k_do() {
        for contexts in [NORMAL, VISUAL, SWITCH] {
            assert!(runs("ctrl-j", contexts, &MoveDown));
            assert!(runs("ctrl-k", contexts, &MoveUp));
        }
        assert!(runs("ctrl-j", COMMAND, &SelectBelow));
        assert!(runs("ctrl-k", COMMAND, &SelectAbove));
        assert!(action_for("ctrl-j", EDIT).is_none());
    }

    #[test]
    fn tab_and_shift_tab_change_the_tab() {
        for contexts in [NORMAL, VISUAL, BOARD] {
            assert!(runs("tab", contexts, &NextTab));
            assert!(runs("shift-tab", contexts, &PrevTab));
        }
        for contexts in [EDIT, NEW, SWITCH] {
            assert!(action_for("tab", contexts).is_none());
        }
        assert!(action_for("ctrl-l", NORMAL).is_none());
    }
}
