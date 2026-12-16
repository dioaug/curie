mod box_select;
mod card;
pub mod card_dialog;

use std::ops::Range;
use std::time::Instant;

use gpui::{
    AnyElement, App, AppContext, Axis, Bounds, ClickEvent, Context, Div, ElementId, Entity,
    EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, InteractiveElement, IntoElement,
    KeyContext, MouseButton, MouseDownEvent, ParentElement, Pixels, Render, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Window, actions,
    div, point, prelude::FluentBuilder, px, rgb, rgba, transparent_black,
};

use crate::actions::{
    Cancel, Delete, Edit, EditAtStart, MoveDown, MoveToBottom, MoveToTop, MoveUp, NewAbove,
    NewBelow, NextTab, PrevTab, ToggleVisual,
};
use crate::components::box_select::{box_select_listeners, is_box_drawn, selection_box};
use crate::components::scroll_area::{
    EDGE_FADE, ScrollArea, edge_fades, rerender_on_scroll_change, reveal_item,
};
use crate::components::text_input::{Submit, TextInput};
use crate::layout::main_content::{
    FOOTER_PADDING, ROOT_PADDING, WIDE_PADDING, faded_in_switch_mode, main_content,
    main_content_footer, main_content_header, main_content_wrapper,
};
use crate::layout::mode_badge::mode_badge;
use crate::layout::view_tabs::{ViewTab, view_tabs};
use crate::mode::{Mode, WorkspaceMode};
use crate::model::board::{Board, Card, CardRun, Column, join_runs, remove_runs, shift_runs};
use crate::model::task::Tasks;
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{ACCENT, NEW_MODE, selection, surface, text};
use box_select::BoxSelect;
use card::{CardEditors, ProgressSlide, card, new_card};

actions!(
    board,
    [
        /// The cursor to the column on the left, or on the right.
        PrevColumn,
        NextColumn,
        /// The selected cards (in Normal mode, the cursor's) past their
        /// neighbour, or into the next column.
        MoveCardDown,
        MoveCardUp,
        MoveCardLeft,
        MoveCardRight,
        /// The cursor's card, in a dialog.
        OpenCard,
        /// The selected columns (in Normal mode, the cursor's) past their
        /// neighbour, on the Columns tab.
        MoveColumnLeft,
        MoveColumnRight,
        /// In Edit mode, the card's next field, or the previous; round and
        /// round.
        NextCardField,
        PrevCardField,
    ]
);

const COLUMN_WIDTH: Pixels = px(320.);
const COLUMN_GAP: Pixels = px(24.);
const CARD_GAP: Pixels = px(12.);

/// The footer's tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BoardTab {
    Cards,
    Columns,
}

impl BoardTab {
    /// Its name in the key context, for bindings that work on one tab.
    fn context_name(self) -> &'static str {
        match self {
            BoardTab::Cards => "cards",
            BoardTab::Columns => "columns",
        }
    }
}

impl ViewTab for BoardTab {
    const ALL: &'static [Self] = &[BoardTab::Cards, BoardTab::Columns];
    const CYCLIC_NAVIGATION: bool = true;

    fn label(self) -> &'static str {
        match self {
            BoardTab::Cards => "Cards",
            BoardTab::Columns => "Columns",
        }
    }
}

/// What Edit mode's text inputs edit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CardField {
    Title,
    Description,
}

impl CardField {
    const ALL: [CardField; 2] = [CardField::Title, CardField::Description];

    /// The next one, or the previous; past an end, the other end.
    fn step(self, forward: bool) -> Self {
        let n = Self::ALL.len();
        let i = Self::ALL.iter().position(|&field| field == self).unwrap_or(0);
        Self::ALL[if forward { (i + 1) % n } else { (i + n - 1) % n }]
    }
}

/// Asks the workspace to show a card in a dialog.
pub struct ShowCard {
    pub column: usize,
    pub card: usize,
}

impl EventEmitter<ShowCard> for BoardView {}

/// Asks the workspace to confirm deleting the selected columns, which
/// `delete_selection` then does.
pub struct ConfirmDelete {
    pub title: String,
    pub description: String,
}

impl ConfirmDelete {
    fn new(columns: &[&Column]) -> Self {
        let title = match columns {
            [column] => format!("Delete \"{}\"?", column.title),
            _ => format!("Delete {} columns?", columns.len()),
        };
        let cards: usize = columns.iter().map(|column| column.cards.len()).sum();
        let description = match cards {
            0 => "This can't be undone.".to_owned(),
            1 => "1 card will be deleted too. This can't be undone.".to_owned(),
            _ => format!("{cards} cards will be deleted too. This can't be undone."),
        };
        Self { title, description }
    }
}

impl EventEmitter<ConfirmDelete> for BoardView {}

/// A card's progress, changed by its tasks, as its bar slides to it.
struct ProgressChange {
    column: usize,
    card: usize,
    slide: ProgressSlide,
    to: f32,
    at: Instant,
}

impl ProgressChange {
    /// The slide, while it lasts.
    fn slide_of(&self, column: usize, card: usize) -> Option<ProgressSlide> {
        let sliding = self.at.elapsed() < self.slide.duration();
        (sliding && (self.column, self.card) == (column, card)).then_some(self.slide)
    }

    /// Where the bar is, while it slides.
    fn shown_of(&self, column: usize, card: usize) -> Option<f32> {
        let slide = self.slide_of(column, card)?;
        Some(slide.from + (self.to - slide.from) * slide.eased(self.at.elapsed()))
    }
}

/// Columns of cards side by side, a cursor on one card.
pub struct BoardView {
    focus_handle: FocusHandle,
    /// Its sidebar entry's, which the workspace keeps.
    title: SharedString,
    workspace_mode: Option<WorkspaceMode>,
    board: Board,
    /// The cursor's column, and its card there; past the end of an empty
    /// column.
    column: usize,
    card: usize,
    tab: BoardTab,
    /// Normal; Edit while the cursor's card, or its column's title, is
    /// edited; Visual while cards in the cursor's column, or columns, are
    /// selected; New while a card or column is added.
    mode: Mode,
    /// Where New mode's card goes in the cursor's column, or its column
    /// among the columns.
    new_at: usize,
    /// Where the Visual selection started: a card in the cursor's column on
    /// the Cards tab, a column on the Columns tab. It spans from here to the
    /// cursor.
    visual_anchor: usize,
    /// On the Cards tab, a Visual selection drawn with a box over cards in
    /// more than one column, in place of `visual_anchor`'s; or what they make
    /// gathered into one, the cursor maybe inside it. The cursor is in one of
    /// them. Moving it goes on from its column's alone.
    box_runs: Option<Vec<CardRun>>,
    /// On the Columns tab, a Visual selection drawn with a box over columns
    /// not all next to each other, in place of `visual_anchor`'s. The cursor
    /// is in one of them. Moving it goes on from its own alone.
    box_columns: Option<Vec<Range<usize>>>,
    box_select: Option<BoxSelect>,
    card_title_input: Entity<TextInput>,
    card_description_input: Entity<TextInput>,
    column_title_input: Entity<TextInput>,
    /// Sideways, through the columns.
    board_scroll: ScrollHandle,
    /// Each column's, down through its cards.
    column_scrolls: Vec<ScrollHandle>,
    /// The last, while its card's bar slides. Only one card's tasks change
    /// at a time: the dialog's.
    progress_change: Option<ProgressChange>,
    progress_changes: usize,
    _subscriptions: Vec<Subscription>,
}

impl BoardView {
    pub fn new(board: Board, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let column_scrolls = board.columns.iter().map(|_| ScrollHandle::new()).collect();
        let focus_handle = cx.focus_handle();
        let card_title_input = cx.new(|cx| TextInput::new("Title", cx).plain().wrap());
        let card_description_input = cx.new(|cx| TextInput::new("Description", cx).plain().wrap());
        // As wide as its text, as the title it stands in for: the column's
        // count stays just after it.
        let column_title_input =
            cx.new(|cx| TextInput::new("Column Title", cx).plain().fit_width());
        let _subscriptions = vec![
            // Enter in any saves, or adds, and goes back to Normal.
            cx.subscribe_in(&card_title_input, window, |this, _, _: &Submit, window, cx| {
                this.enter_mode(Mode::Normal, window, cx)
            }),
            cx.subscribe_in(&card_description_input, window, |this, _, _: &Submit, window, cx| {
                this.enter_mode(Mode::Normal, window, cx)
            }),
            cx.subscribe_in(&column_title_input, window, |this, _, _: &Submit, window, cx| {
                this.enter_mode(Mode::Normal, window, cx)
            }),
            // Clicking outside the inputs leaves Edit or New mode, keeping
            // what was typed, as does anything that takes the keys away, as
            // in the task list.
            cx.on_focus(&focus_handle, window, |this, _, cx| this.stop_typing(cx)),
            cx.on_focus_out(&focus_handle, window, |this, _, window, cx| {
                if window.is_window_active() {
                    this.stop_typing(cx);
                }
            }),
        ];
        // Cards need a column to be in.
        let tab = if board.columns.is_empty() {
            BoardTab::Columns
        } else {
            BoardTab::Cards
        };
        Self {
            focus_handle,
            title: SharedString::default(),
            workspace_mode: None,
            board,
            column: 0,
            card: 0,
            tab,
            mode: Mode::Normal,
            visual_anchor: 0,
            box_runs: None,
            box_columns: None,
            box_select: None,
            new_at: 0,
            card_title_input,
            card_description_input,
            column_title_input,
            board_scroll: ScrollHandle::new(),
            column_scrolls,
            progress_change: None,
            progress_changes: 0,
            _subscriptions,
        }
    }

    pub fn set_title(&mut self, title: SharedString, cx: &mut Context<Self>) {
        self.title = title;
        cx.notify();
    }

    pub fn set_workspace_mode(&mut self, mode: Option<WorkspaceMode>, cx: &mut Context<Self>) {
        self.workspace_mode = mode;
        cx.notify();
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn card(&self, column: usize, card: usize) -> Option<&Card> {
        self.board.columns.get(column)?.cards.get(card)
    }

    /// For the card's dialog, where they're changed.
    pub fn set_card_tasks(
        &mut self,
        column: usize,
        card: usize,
        tasks: Tasks,
        cx: &mut Context<Self>,
    ) {
        let cards = self.board.columns.get_mut(column).map(|column| &mut column.cards);
        let Some(item) = cards.and_then(|cards| cards.get_mut(card)) else {
            return;
        };
        let before = item.progress();
        item.tasks = tasks;
        let after = item.progress();
        if after != before {
            // From where the bar is, if it's still sliding.
            let from = self.progress_change.as_ref().and_then(|p| p.shown_of(column, card));
            self.progress_changes += 1;
            self.progress_change = Some(ProgressChange {
                column,
                card,
                slide: ProgressSlide {
                    from: from.unwrap_or(before),
                    id: self.progress_changes,
                },
                to: after,
                at: Instant::now(),
            });
        }
        cx.notify();
    }

    /// None in a column past the end, as when every column is deleted.
    fn cards_in(&self, column: usize) -> usize {
        self.board.columns.get(column).map_or(0, |column| column.cards.len())
    }

    /// Puts the cursor on `card` in `column`, or that column's last, and
    /// scrolls it into view. A Visual selection of cards stays in its
    /// column: going to another leaves it.
    fn move_cursor(&mut self, column: usize, card: usize, cx: &mut Context<Self>) {
        if let Some(runs) = self.box_runs.take()
            && let Some(run) = runs.iter().find(|run| run.column == self.column)
        {
            let last = run.cards.end - 1;
            self.visual_anchor = if self.card == last { run.cards.start } else { last };
        }
        if let Some(runs) = self.box_columns.take()
            && let Some(run) = runs.iter().find(|run| run.contains(&self.column))
        {
            let last = run.end - 1;
            self.visual_anchor = if self.column == last { run.start } else { last };
        }
        let column = column.min(self.board.columns.len().saturating_sub(1));
        if column != self.column && self.mode == Mode::Visual && self.tab == BoardTab::Cards {
            self.mode = Mode::Normal;
        }
        self.column = column;
        self.card = card.min(self.cards_in(self.column).saturating_sub(1));
        self.reveal_cursor(cx);
    }

    /// The cursor to its column's first card, or its last; on the Columns
    /// tab, to the first column, or the last.
    fn move_to_end(&mut self, last: bool, cx: &mut Context<Self>) {
        let end = if last { usize::MAX } else { 0 };
        match self.tab {
            BoardTab::Cards => self.move_cursor(self.column, end, cx),
            BoardTab::Columns => self.move_cursor(end, self.card, cx),
        }
    }

    fn reveal_cursor(&mut self, cx: &mut Context<Self>) {
        self.reveal_column(self.column);
        self.reveal_card(self.column, self.card);
        cx.notify();
    }

    /// Clear of the board's faded edges, as the task list's rows, so there's
    /// room to see the columns next to it.
    fn reveal_column(&self, column: usize) {
        let scroll = &self.board_scroll;
        reveal(scroll, column, scroll.bounds_for_item(column), Axis::Horizontal);
    }

    /// As far from its column's top and bottom, though they don't fade: the
    /// cards' and columns' see-through backgrounds would show the fade.
    fn reveal_card(&self, column: usize, card: usize) {
        if let Some(scroll) = self.column_scrolls.get(column) {
            reveal(scroll, card, scroll.bounds_for_item(card), Axis::Vertical);
        }
    }

    /// What Visual mode selects: cards in the cursor's column on the Cards
    /// tab, columns on the Columns tab. Otherwise just the cursor's.
    fn selection(&self) -> Range<usize> {
        let cursor = self.visual_cursor();
        if self.mode == Mode::Visual {
            cursor.min(self.visual_anchor)..cursor.max(self.visual_anchor) + 1
        } else {
            cursor..cursor + 1
        }
    }

    /// The cards selected, or the cursor's: see `selection`. Column by
    /// column, for a box drawn over more than one.
    fn card_runs(&self) -> Vec<CardRun> {
        match &self.box_runs {
            Some(runs) if self.mode == Mode::Visual => runs.clone(),
            _ => vec![CardRun {
                column: self.column,
                cards: self.selection(),
            }],
        }
    }

    /// The columns selected, or the cursor's: see `selection`. Run by run,
    /// for a box drawn over columns not all next to each other.
    fn column_runs(&self) -> Vec<Range<usize>> {
        match &self.box_columns {
            Some(runs) if self.mode == Mode::Visual => runs.clone(),
            _ => vec![self.selection()],
        }
    }

    /// The cards Visual mode selects in `column`, on the Cards tab.
    fn visual_cards_in(&self, column: usize) -> Option<Range<usize>> {
        if self.tab != BoardTab::Cards || self.mode != Mode::Visual {
            return None;
        }
        match &self.box_runs {
            Some(runs) => runs.iter().find(|run| run.column == column).map(|run| run.cards.clone()),
            None => (column == self.column).then(|| self.selection()),
        }
    }

    /// The end of a Visual selection the cursor moves.
    fn visual_cursor(&self) -> usize {
        match self.tab {
            BoardTab::Cards => self.card,
            BoardTab::Columns => self.column,
        }
    }

    /// Puts the selection on `range`, after it's moved there, keeping the
    /// cursor at the same end of it.
    fn reselect(&mut self, range: Range<usize>) {
        let (anchor, cursor) = if self.visual_cursor() >= self.visual_anchor {
            (range.start, range.end - 1)
        } else {
            (range.end - 1, range.start)
        };
        self.visual_anchor = anchor;
        match self.tab {
            BoardTab::Cards => self.card = cursor,
            BoardTab::Columns => self.column = cursor,
        }
    }

    fn move_cards(&mut self, down: bool, cx: &mut Context<Self>) {
        let runs = self.card_runs();
        if let Some(moved) = self.board.move_card_runs(&runs, down) {
            self.follow_cards(&runs, moved, cx);
        }
    }

    /// The selection goes along, into the next column: from more than one,
    /// together.
    fn move_cards_across(&mut self, right: bool, cx: &mut Context<Self>) {
        let runs = self.card_runs();
        if let Some(moved) = self.board.move_card_runs_across(&runs, right) {
            self.follow_cards(&runs, moved, cx);
        }
    }

    /// Puts the cursor and the selection on the cards from `runs`, now at
    /// `moved`.
    fn follow_cards(&mut self, runs: &[CardRun], moved: Vec<CardRun>, cx: &mut Context<Self>) {
        let Some(i) = runs.iter().position(|run| run.column == self.column) else {
            return;
        };
        self.column = moved[i].column;
        if self.box_runs.is_some() {
            self.card = moved[i].cards.start + (self.card - runs[i].cards.start);
            self.box_runs = Some(join_runs(&moved));
        } else {
            self.reselect(moved[i].cards.clone());
        }
        self.reveal_cursor(cx);
    }

    fn open_card(&mut self, cx: &mut Context<Self>) {
        if self.card(self.column, self.card).is_some() {
            cx.emit(ShowCard {
                column: self.column,
                card: self.card,
            });
        }
    }

    fn move_columns(&mut self, right: bool, cx: &mut Context<Self>) {
        let runs = self.column_runs();
        let Some(moved) = self.board.move_column_runs(&runs, right) else {
            return;
        };
        shift_runs(&mut self.column_scrolls, &runs, right);
        let Some(i) = runs.iter().position(|run| run.contains(&self.column)) else {
            return;
        };
        if self.box_columns.is_some() {
            self.column = moved[i].start + (self.column - runs[i].start);
            self.box_columns = Some(moved);
        } else {
            self.reselect(moved[i].clone());
        }
        self.reveal_cursor(cx);
    }

    /// Columns take their cards with them, so they're asked about first. The
    /// selection stays meanwhile, and after, if they're kept.
    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.tab {
            BoardTab::Cards => self.delete_selection(window, cx),
            BoardTab::Columns => {
                let columns: Vec<&Column> = self
                    .column_runs()
                    .into_iter()
                    .flatten()
                    .filter_map(|column| self.board.columns.get(column))
                    .collect();
                if !columns.is_empty() {
                    cx.emit(ConfirmDelete::new(&columns));
                }
            }
        }
    }

    /// The selected cards or columns; in Normal mode, the cursor's.
    pub fn delete_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.tab {
            BoardTab::Cards => {
                let runs = self.card_runs();
                if let Some(run) = runs.iter().find(|run| run.column == self.column) {
                    self.card = run.cards.start;
                }
                self.board.delete_card_runs(&runs);
            }
            BoardTab::Columns => {
                let runs = self.column_runs();
                remove_runs(&mut self.column_scrolls, &runs);
                self.board.delete_columns(&runs);
                // Where the first was; none before it go.
                self.column = runs.first().map_or(self.column, |run| run.start);
            }
        }
        self.enter_mode(Mode::Normal, window, cx);
        self.move_cursor(self.column, self.card, cx);
    }

    /// Edit mode edits the cursor's card on the Cards tab, and its column's
    /// title on the Columns tab. New mode adds one, at `new_at`.
    fn enter_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving Edit or New mode, by any route, keeps what was typed (like
        // Vim).
        self.save_typing(cx);
        self.box_runs = None;
        self.box_columns = None;
        if mode == Mode::Visual {
            if self.tab == BoardTab::Cards && self.card(self.column, self.card).is_none() {
                return;
            }
            self.visual_anchor = self.visual_cursor();
        }
        if mode == Mode::Edit {
            match self.tab {
                BoardTab::Cards => {
                    let Some(card) = self.card(self.column, self.card) else {
                        return;
                    };
                    let (title, description) = (card.title.clone(), card.description.clone());
                    self.card_title_input
                        .update(cx, |input, cx| input.set_text(title, cx));
                    self.card_description_input.update(cx, |input, cx| {
                        input.set_text(description.unwrap_or_default(), cx)
                    });
                }
                BoardTab::Columns => {
                    let Some(column) = self.board.columns.get(self.column) else {
                        return;
                    };
                    let title = column.title.clone();
                    self.column_title_input
                        .update(cx, |input, cx| input.set_text(title, cx));
                }
            }
            window.focus(&self.first_field().focus_handle(cx));
        } else if mode == Mode::New {
            for input in [
                &self.card_title_input,
                &self.card_description_input,
                &self.column_title_input,
            ] {
                input.update(cx, |input, cx| input.clear(cx));
            }
            window.focus(&self.first_field().focus_handle(cx));
        } else {
            window.focus(&self.focus_handle);
        }
        self.mode = mode;
        cx.notify();
    }

    /// Starts adding a card below the cursor's, or above it; on the Columns
    /// tab, a column on its right, or its left. It's added once its title is
    /// typed: see `save_new`.
    fn new_item(&mut self, before: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (cursor, count) = match self.tab {
            BoardTab::Cards => {
                // A card needs a column to go in.
                if self.board.columns.is_empty() {
                    return;
                }
                (self.card, self.cards_in(self.column))
            }
            BoardTab::Columns => (self.column, self.board.columns.len()),
        };
        self.new_at = match (count, before) {
            (0, _) => 0,
            (_, true) => cursor,
            (_, false) => cursor + 1,
        };
        self.enter_mode(Mode::New, window, cx);
        // As the card or column at `new_at` would be, though it isn't laid
        // out yet.
        let (scroll, gap, axis) = match self.tab {
            BoardTab::Cards => (&self.column_scrolls[self.column], CARD_GAP, Axis::Vertical),
            BoardTab::Columns => (&self.board_scroll, COLUMN_GAP, Axis::Horizontal),
        };
        reveal(scroll, self.new_at, new_item_bounds(scroll, self.new_at, gap, axis), axis);
    }

    pub fn stop_typing(&mut self, cx: &mut Context<Self>) {
        if self.mode.is_typing() {
            self.save_typing(cx);
            self.mode = Mode::Normal;
            cx.notify();
        }
    }

    fn save_typing(&mut self, cx: &App) {
        match self.mode {
            Mode::Edit => self.save_edit(cx),
            Mode::New => self.save_new(cx),
            Mode::Normal | Mode::Visual => {}
        }
    }

    /// Adds New mode's card or column, with the cursor on it; with an empty
    /// title, nothing.
    fn save_new(&mut self, cx: &App) {
        let text = |input: &Entity<TextInput>| input.read(cx).text().trim().to_owned();
        match self.tab {
            BoardTab::Cards => {
                let (title, description) =
                    (text(&self.card_title_input), text(&self.card_description_input));
                let Some(column) = self.board.columns.get_mut(self.column) else {
                    return;
                };
                if title.is_empty() {
                    return;
                }
                let at = self.new_at.min(column.cards.len());
                column.cards.insert(
                    at,
                    Card {
                        title,
                        description: (!description.is_empty()).then_some(description),
                        priority: None,
                        tasks: Tasks::new(Vec::new()),
                    },
                );
                self.card = at;
            }
            BoardTab::Columns => {
                let title = text(&self.column_title_input);
                if title.is_empty() {
                    return;
                }
                let at = self.new_at.min(self.board.columns.len());
                self.board.columns.insert(
                    at,
                    Column {
                        title,
                        color: None,
                        cards: Vec::new(),
                    },
                );
                self.column_scrolls.insert(at, ScrollHandle::new());
                self.column = at;
                self.card = 0;
            }
        }
        self.reveal_column(self.column);
        self.reveal_card(self.column, self.card);
    }

    /// The input Edit mode starts in.
    fn first_field(&self) -> &Entity<TextInput> {
        match self.tab {
            BoardTab::Cards => &self.card_title_input,
            BoardTab::Columns => &self.column_title_input,
        }
    }

    /// Emptying a title keeps the old one, as a task's text; emptying the
    /// description removes it.
    fn save_edit(&mut self, cx: &App) {
        if self.mode != Mode::Edit {
            return;
        }
        if self.tab == BoardTab::Columns {
            let title = self.column_title_input.read(cx).text().trim().to_owned();
            if let Some(column) = self.board.columns.get_mut(self.column)
                && !title.is_empty()
            {
                column.title = title;
            }
            return;
        }
        let title = self.card_title_input.read(cx).text().trim().to_owned();
        let description = self.card_description_input.read(cx).text().trim().to_owned();
        let (column, card) = (self.column, self.card);
        let Some(card) = self
            .board
            .columns
            .get_mut(column)
            .and_then(|column| column.cards.get_mut(card))
        else {
            return;
        };
        if !title.is_empty() {
            card.title = title;
        }
        card.description = (!description.is_empty()).then_some(description);
    }

    /// A column has only its title to edit.
    fn step_field(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab != BoardTab::Cards {
            return;
        }
        let current = if self.card_description_input.focus_handle(cx).is_focused(window) {
            CardField::Description
        } else {
            CardField::Title
        };
        let input = match current.step(forward) {
            CardField::Title => &self.card_title_input,
            CardField::Description => &self.card_description_input,
        };
        window.focus(&input.focus_handle(cx));
    }

    /// Without columns, there are no cards to show.
    fn tab_enabled(&self, tab: BoardTab) -> bool {
        tab != BoardTab::Cards || !self.board.columns.is_empty()
    }

    /// The next tab, or the previous, past one not enabled.
    fn step_tab(&mut self, forward: bool, cx: &mut Context<Self>) {
        let tab = self.tab.step_among(forward, |tab| self.tab_enabled(tab));
        self.set_tab(tab, cx);
    }

    /// A selection, or a box being drawn, is of one tab's things, so it leaves
    /// Visual mode.
    fn set_tab(&mut self, tab: BoardTab, cx: &mut Context<Self>) {
        if !self.tab_enabled(tab) {
            return;
        }
        if self.mode == Mode::Visual {
            self.mode = Mode::Normal;
        }
        self.box_runs = None;
        self.box_columns = None;
        self.box_select = None;
        self.tab = tab;
        cx.notify();
    }

    fn render_column(&self, c: usize, column: &Column, cx: &mut Context<Self>) -> AnyElement {
        // Muted while the command palette or the sidebar has the keys, as
        // the task list's cursor is.
        let cursor_color = if self.workspace_mode.is_some() {
            rgb(surface::BORDER_MUTED)
        } else {
            rgb(ACCENT)
        };
        // On the Columns tab the cursor is on the whole column, not a card.
        // New mode's card or column takes its place.
        let adding = self.mode == Mode::New;
        let at_cursor = c == self.column;
        let on_cards = self.tab == BoardTab::Cards;
        let editing_column = !on_cards && at_cursor && self.mode == Mode::Edit;
        let selected_cards = self.visual_cards_in(c);
        let selected = !on_cards
            && self.mode == Mode::Visual
            && self.column_runs().iter().any(|run| run.contains(&c));
        let adding_card = on_cards && at_cursor && adding;
        let title = if editing_column {
            column_title(self.column_title_input.clone().into_any_element(), Title::Edited)
        } else {
            column_title(column.title.clone().into_any_element(), Title::Shown)
        };
        let mut cards: Vec<_> = column
            .cards
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let at_card = on_cards && at_cursor && i == self.card && !adding;
                let editing = at_card && self.mode == Mode::Edit;
                let selected = selected_cards.as_ref().is_some_and(|cards| cards.contains(&i));
                let editors = editing.then(|| CardEditors {
                    title: &self.card_title_input,
                    description: &self.card_description_input,
                });
                let slide = self.progress_change.as_ref().and_then(|p| p.slide_of(c, i));
                card(item, editors, slide)
                    .id(("card", i))
                    .border_color(if editing {
                        // As the sidebar's item being edited.
                        rgb(ACCENT)
                    } else if at_card || selected {
                        cursor_color
                    } else {
                        transparent_black().into()
                    })
                    .when(selected, |d| {
                        // Muted, as the cursor, while the workspace has the keys.
                        if self.workspace_mode.is_some() {
                            d.bg(rgba(selection::MUTED))
                        } else {
                            d.bg(rgba(selection::STRONG))
                        }
                    })
                    // Clicks on the card being edited are for its inputs.
                    // While one is added, a click only leaves New mode: the
                    // card added can move this one along.
                    .when(!editing && !adding, |d| {
                        d.cursor_pointer()
                            .hover(|style| {
                                if selected {
                                    style.bg(rgba(selection::STRONG_HOVER))
                                } else {
                                    // White at 8%, from 6%.
                                    style.bg(rgba(0xffffff14))
                                }
                            })
                            // A click leaves Visual mode, as in the task list.
                            .on_click(cx.listener(move |this, event, window, cx| {
                                if is_box_drawn(event) {
                                    return;
                                }
                                if this.mode == Mode::Visual {
                                    this.enter_mode(Mode::Normal, window, cx);
                                }
                                this.move_cursor(c, i, cx);
                                this.open_card(cx);
                            }))
                    })
            })
            .collect();
        if adding_card {
            let new = new_card(&self.card_title_input, &self.card_description_input)
                .id("new-card")
                // Keep focus in its inputs when clicking around them.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
            cards.insert(self.new_at.min(cards.len()), new);
        }
        // Where a card would go, so the cursor has somewhere to be.
        let empty = cards.is_empty().then(|| {
            empty_slot(if on_cards && at_cursor {
                cursor_color.into()
            } else {
                match column.color {
                    // Its color at 20%.
                    Some(color) => rgba(color << 8 | 0x33).into(),
                    None => rgb(surface::BORDER).into(),
                }
            })
        });

        column_frame(("column", c))
            .border_color(if editing_column {
                // The title's box has the accent instead.
                rgb(surface::BORDER_MUTED)
            } else if (!on_cards && at_cursor && !adding) || selected {
                cursor_color
            } else {
                transparent_black().into()
            })
            .bg(match column.color {
                // Muted, as the cursor, while the workspace has the keys.
                _ if selected && self.workspace_mode.is_some() => rgba(selection::MUTED),
                _ if selected => rgba(selection::STRONG),
                // Its color at 8%, over the window's.
                Some(color) => rgba(color << 8 | 0x14),
                // White at 6%, as its cards.
                None => rgba(0xffffff0f),
            })
            // A click leaves Visual mode, as a card's does; New mode's
            // column can move this one along, as a card can a card.
            .when(!adding, |d| {
                d.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if is_box_drawn(event) {
                        return;
                    }
                    if this.mode == Mode::Visual {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    this.move_cursor(c, this.card, cx)
                }))
            })
            .child(column_header(title, Some(column.cards.len())))
            .child(
                ScrollArea::new(("cards", c))
                    .track_scroll(&self.column_scrolls[c])
                    // Not left to stretch: taffy also lays the column out at
                    // its min-content width, ignoring its own, and the cards
                    // measured that narrow are a word a line. gpui's text
                    // keeps that height for later measures, which can then
                    // stretch the column to the board's height.
                    .w(COLUMN_WIDTH - BORDER_WIDTH * 2.)
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(CARD_GAP)
                    .px_4()
                    .pb_4()
                    .scrollbar_padding(px(16.))
                    .children(cards)
                    .children(empty),
            )
            .into_any_element()
    }

    /// A column not added yet, as the sidebar's new item: in New mode's
    /// color, on the sunken background, its title typed where it'll show.
    fn render_new_column(&self) -> AnyElement {
        let title = column_title(self.column_title_input.clone().into_any_element(), Title::New);
        column_frame("new-column")
            .border_color(rgb(NEW_MODE))
            .bg(rgb(surface::SUNKEN))
            // Keep focus in its input when clicking around it.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(column_header(title, None))
            // As an empty column's cards.
            .child(div().px_4().pb_4().child(empty_slot(rgb(surface::BORDER).into())))
            .into_any_element()
    }
}

/// Scrolls item `index` clear of `scroll`'s ends: see `reveal_item`. Without
/// its `bounds`, which it has once laid out, just into view.
fn reveal(scroll: &ScrollHandle, index: usize, bounds: Option<Bounds<Pixels>>, axis: Axis) {
    match bounds {
        Some(bounds) => reveal_item(scroll, bounds, axis),
        None => scroll.scroll_to_item(index),
    }
}

/// Where an item about to be added at `at` will be: where the one at `at`
/// is, or `gap` past the last, the size of either.
fn new_item_bounds(
    scroll: &ScrollHandle,
    at: usize,
    gap: Pixels,
    axis: Axis,
) -> Option<Bounds<Pixels>> {
    scroll.bounds_for_item(at).or_else(|| {
        let last = scroll.bounds_for_item(at.checked_sub(1)?)?;
        let origin = match axis {
            Axis::Vertical => point(last.left(), last.bottom() + gap),
            Axis::Horizontal => point(last.right() + gap, last.top()),
        };
        Some(Bounds::new(origin, last.size))
    })
}

/// A column's box, around its header and cards. Its caller colors the
/// border, which is always there, so the cursor's doesn't shift the layout.
fn column_frame(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w(COLUMN_WIDTH)
        .max_h_full()
        .flex()
        .flex_col()
        .rounded_2xl()
        .border(BORDER_WIDTH)
}

/// Its title and how many cards it has.
fn column_header(title: Div, count: Option<usize>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_6()
        .pt_5()
        .pb_4()
        .child(title)
        .children(count.map(|count| {
            div()
                .flex_none()
                .text_sm()
                .text_color(rgb(text::MUTED))
                .child(count.to_string())
        }))
}

/// Where a card would go in an empty column, with a dashed `border`.
fn empty_slot(border: Hsla) -> Div {
    div()
        .h_16()
        .rounded_lg()
        .border(BORDER_WIDTH)
        .border_dashed()
        .border_color(border)
}

/// Around the column title's text, inside its box's border.
const COLUMN_TITLE_PADDING_X: Pixels = px(4.);
const COLUMN_TITLE_PADDING_Y: Pixels = px(1.);
/// The text input's: as wide as its text plus the cursor after it.
const CURSOR_WIDTH: Pixels = px(2.);

/// How a column's title is shown.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Title {
    Shown,
    /// In an input, in a box like a card's fields.
    Edited,
    /// In an input, without the box, as a new card's fields are.
    New,
}

/// A column's title. Its box is there unseen unless it's edited, so editing
/// shifts nothing; pulled out by its padding and border, so it doesn't push
/// the count away. Too long for the column, it's cut short with an ellipsis,
/// on one line as the input is, which scrolls instead.
fn column_title(title: AnyElement, how: Title) -> Div {
    div()
        // Lets it shrink below its text's width, to what the header leaves.
        .min_w_0()
        .mx(-(COLUMN_TITLE_PADDING_X + BORDER_WIDTH))
        .my(-(COLUMN_TITLE_PADDING_Y + BORDER_WIDTH))
        .pl(COLUMN_TITLE_PADDING_X)
        .py(COLUMN_TITLE_PADDING_Y)
        .rounded_lg()
        .border(BORDER_WIDTH)
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(text::PRIMARY))
        .map(|d| match how {
            Title::Shown => d
                .pr(COLUMN_TITLE_PADDING_X)
                .border_color(transparent_black())
                .truncate(),
            // The input is wider than the text by the cursor.
            Title::Edited => d
                .pr(COLUMN_TITLE_PADDING_X - CURSOR_WIDTH)
                .border_color(rgb(ACCENT))
                .bg(rgb(surface::SUNKEN)),
            Title::New => d
                .pr(COLUMN_TITLE_PADDING_X - CURSOR_WIDTH)
                .border_color(transparent_black()),
        })
        .child(title)
}

impl Focusable for BoardView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for BoardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.scroll_for_box_select(window, cx);
        // The bands already have `ROOT_PADDING` at their sides.
        let header = div()
            .px(WIDE_PADDING - ROOT_PADDING)
            .text_xl()
            .font_weight(FontWeight::BOLD)
            .child(self.title.clone());
        let mut columns: Vec<_> = self
            .board
            .columns
            .iter()
            .enumerate()
            .map(|(c, column)| self.render_column(c, column, cx))
            .collect();
        if self.mode == Mode::New && self.tab == BoardTab::Columns {
            columns.insert(self.new_at.min(columns.len()), self.render_new_column());
        }

        let card_count: usize = self.board.columns.iter().map(|column| column.cards.len()).sum();
        let column_count = self.board.columns.len();
        let view = cx.entity().downgrade();
        let tabs = view_tabs(
            "board-tabs",
            self.tab,
            |tab| match tab {
                BoardTab::Cards => card_count,
                BoardTab::Columns => column_count,
            },
            |tab| !self.tab_enabled(tab),
            move |tab, _, cx| {
                view.update(cx, |this, cx| this.set_tab(tab, cx)).ok();
            },
        );

        let mut context = KeyContext::default();
        context.add("Board");
        context.set("tab", self.tab.context_name());
        context.set("mode", self.mode.context_name());

        let selection_box = self
            .box_select
            .as_ref()
            .filter(|select| select.active)
            .map(|select| selection_box(self.box_select_bounds(select, true)));

        main_content_wrapper()
            .key_context(context)
            .track_focus(&self.focus_handle)
            // A press anywhere leaves Visual mode, as a click on a card or
            // column does, and may start a box.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    if this.mode == Mode::Visual {
                        this.enter_mode(Mode::Normal, window, cx);
                    }
                    this.start_box_select(event.position);
                }),
            )
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.move_cursor(this.column, this.card + 1, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_cursor(this.column, this.card.saturating_sub(1), cx)
            }))
            .on_action(cx.listener(|this, _: &MoveToTop, _, cx| this.move_to_end(false, cx)))
            .on_action(cx.listener(|this, _: &MoveToBottom, _, cx| this.move_to_end(true, cx)))
            .on_action(cx.listener(|this, _: &PrevColumn, _, cx| {
                this.move_cursor(this.column.saturating_sub(1), this.card, cx)
            }))
            .on_action(cx.listener(|this, _: &NextColumn, _, cx| {
                this.move_cursor(this.column + 1, this.card, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveCardDown, _, cx| this.move_cards(true, cx)))
            .on_action(cx.listener(|this, _: &MoveCardUp, _, cx| this.move_cards(false, cx)))
            .on_action(
                cx.listener(|this, _: &MoveCardLeft, _, cx| this.move_cards_across(false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveCardRight, _, cx| this.move_cards_across(true, cx)),
            )
            .on_action(cx.listener(|this, _: &Delete, window, cx| this.delete(window, cx)))
            .on_action(cx.listener(|this, _: &OpenCard, _, cx| this.open_card(cx)))
            .on_action(cx.listener(|this, _: &Edit, window, cx| {
                this.enter_mode(Mode::Edit, window, cx)
            }))
            .on_action(cx.listener(|this, _: &EditAtStart, window, cx| {
                this.enter_mode(Mode::Edit, window, cx);
                if this.mode == Mode::Edit {
                    this.first_field().update(cx, |input, cx| input.move_to(0, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &NewBelow, window, cx| {
                this.new_item(false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &NewAbove, window, cx| {
                this.new_item(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleVisual, window, cx| {
                let mode = if this.mode == Mode::Visual {
                    Mode::Normal
                } else {
                    Mode::Visual
                };
                this.enter_mode(mode, window, cx)
            }))
            .on_action(cx.listener(|this, _: &Cancel, window, cx| {
                this.enter_mode(Mode::Normal, window, cx)
            }))
            .on_action(cx.listener(|this, _: &NextCardField, window, cx| {
                this.step_field(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &PrevCardField, window, cx| {
                this.step_field(false, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &MoveColumnLeft, _, cx| this.move_columns(false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveColumnRight, _, cx| this.move_columns(true, cx)),
            )
            .on_action(
                cx.listener(|this, _: &NextTab, _, cx| this.step_tab(true, cx)),
            )
            .on_action(
                cx.listener(|this, _: &PrevTab, _, cx| this.step_tab(false, cx)),
            )
            .child(faded_in_switch_mode(
                main_content_header(header, None),
                self.workspace_mode,
            ))
            .child(faded_in_switch_mode(
                main_content(
                    // Holds the fades over the board's sides.
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .child(
                            div()
                                .id("board")
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_start()
                                .gap(COLUMN_GAP)
                                .px(WIDE_PADDING)
                                .py_3()
                                .overflow_x_scroll()
                                .track_scroll(&self.board_scroll)
                                .children(columns)
                                .map(|mut board| {
                                    // gpui otherwise turns the vertical wheel into
                                    // a horizontal scroll here, where only x
                                    // scrolls.
                                    board.style().restrict_scroll_to_axis = Some(true);
                                    board
                                }),
                        )
                        .children(edge_fades(
                            &self.board_scroll,
                            rgb(surface::BASE).into(),
                            Axis::Horizontal,
                            EDGE_FADE,
                        ))
                        .child(rerender_on_scroll_change(&self.board_scroll)),
                ),
                self.workspace_mode,
            ))
            .children(selection_box)
            .when(self.box_select.is_some(), |d| {
                d.child(box_select_listeners(
                    cx.entity(),
                    Self::box_select_moved,
                    |this, cx| {
                        if this.box_select.take().is_some() {
                            cx.notify();
                        }
                    },
                ))
            })
            .child(main_content_footer(
                div()
                    .px(FOOTER_PADDING - ROOT_PADDING)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(mode_badge(self.mode, self.workspace_mode))
                    .child(tabs),
                None,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_fields_go_round() {
        assert!(CardField::Title.step(true) == CardField::Description);
        assert!(CardField::Description.step(true) == CardField::Title);
        assert!(CardField::Title.step(false) == CardField::Description);
        assert!(CardField::Description.step(false) == CardField::Title);
    }

    #[test]
    fn deleting_columns_says_what_goes() {
        let column = |title: &str, cards: usize| Column {
            title: title.to_owned(),
            color: None,
            cards: (0..cards)
                .map(|_| Card {
                    title: String::new(),
                    description: None,
                    priority: None,
                    tasks: Tasks::new(Vec::new()),
                })
                .collect(),
        };
        let asks = |columns: &[&Column]| {
            let ConfirmDelete { title, description } = ConfirmDelete::new(columns);
            (title, description)
        };
        let (empty, one, two) = (column("To do", 0), column("Doing", 1), column("Done", 2));
        assert_eq!(
            asks(&[&empty]),
            ("Delete \"To do\"?".into(), "This can't be undone.".into())
        );
        assert_eq!(
            asks(&[&one]).1,
            "1 card will be deleted too. This can't be undone."
        );
        assert_eq!(
            asks(&[&empty, &one, &two]),
            (
                "Delete 3 columns?".into(),
                "3 cards will be deleted too. This can't be undone.".into()
            )
        );
    }
}
