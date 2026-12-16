//! Actions that more than one view handles, each in its own way: `j` moves
//! down a task list, and through the sidebar in Switch mode; `i` edits a task,
//! or a sidebar item's title; `o` adds a task, or a sidebar item; Tab moves
//! through a view's tabs; `v` selects tasks, or a board's cards or columns,
//! and `d` deletes them, or a sidebar item.

use gpui::actions;

actions!(
    app,
    [
        MoveDown,
        MoveUp,
        MoveToTop,
        MoveToBottom,
        Edit,
        EditAtStart,
        NewBelow,
        NewAbove,
        Cancel,
        ToggleVisual,
        Delete,
        /// The tab to the right of the selected one, or to the left.
        NextTab,
        PrevTab,
    ]
);
