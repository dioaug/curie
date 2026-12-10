//! Actions that more than one view handles, each in its own way: `j` moves
//! down a task list, and through the sidebar in Switch mode; `i` edits a task,
//! or a sidebar item's title.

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
        Cancel,
    ]
);
