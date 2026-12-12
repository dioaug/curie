mod card;
pub mod card_dialog;

use std::ops::Range;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement, IntoElement, KeyContext, ParentElement, Pixels, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, actions,
    div, prelude::FluentBuilder, px, rgb, rgba, transparent_black,
};

use crate::actions::{
    Cancel, Delete, Edit, EditAtStart, MoveDown, MoveToBottom, MoveToTop, MoveUp, NextTab,
    PrevTab, ToggleVisual,
};
use crate::components::scroll_area::ScrollArea;
use crate::components::text_input::{Submit, TextInput};
use crate::layout::main_content::{
    FOOTER_PADDING, ROOT_PADDING, WIDE_PADDING, main_content, main_content_footer,
    main_content_header, main_content_wrapper,
};
use crate::layout::mode_badge::mode_badge;
use crate::layout::view_tabs::{ViewTab, view_tabs};
use crate::mode::{Mode, WorkspaceMode};
use crate::model::board::{Board, Card, Column, shift};
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{ACCENT, selection, surface, text};
use card::{CardEditors, card};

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
    /// selected.
    mode: Mode,
    /// Where the Visual selection started: a card in the cursor's column on
    /// the Cards tab, a column on the Columns tab. It spans from here to the
    /// cursor.
    visual_anchor: usize,
    card_title_input: Entity<TextInput>,
    card_description_input: Entity<TextInput>,
    column_title_input: Entity<TextInput>,
    /// Sideways, through the columns.
    board_scroll: ScrollHandle,
    /// Each column's, down through its cards.
    column_scrolls: Vec<ScrollHandle>,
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
        let column_title_input = cx.new(|cx| TextInput::new("Title", cx).plain().fit_width());
        let _subscriptions = vec![
            // Enter in either saves and goes back to Normal.
            cx.subscribe_in(&card_title_input, window, |this, _, _: &Submit, window, cx| {
                this.enter_mode(Mode::Normal, window, cx)
            }),
            cx.subscribe_in(&card_description_input, window, |this, _, _: &Submit, window, cx| {
                this.enter_mode(Mode::Normal, window, cx)
            }),
            cx.subscribe_in(&column_title_input, window, |this, _, _: &Submit, window, cx| {
                this.enter_mode(Mode::Normal, window, cx)
            }),
            // Clicking outside the inputs leaves Edit mode, keeping the edit,
            // as does anything that takes the keys away, as in the task list.
            cx.on_focus(&focus_handle, window, |this, _, cx| this.stop_editing(cx)),
            cx.on_focus_out(&focus_handle, window, |this, _, window, cx| {
                if window.is_window_active() {
                    this.stop_editing(cx);
                }
            }),
        ];
        Self {
            focus_handle,
            title: SharedString::default(),
            workspace_mode: None,
            board,
            column: 0,
            card: 0,
            tab: BoardTab::Cards,
            mode: Mode::Normal,
            visual_anchor: 0,
            card_title_input,
            card_description_input,
            column_title_input,
            board_scroll: ScrollHandle::new(),
            column_scrolls,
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

    pub fn card(&self, column: usize, card: usize) -> Option<&Card> {
        self.board.columns.get(column)?.cards.get(card)
    }

    /// None in a column past the end, as when every column is deleted.
    fn cards_in(&self, column: usize) -> usize {
        self.board.columns.get(column).map_or(0, |column| column.cards.len())
    }

    /// Puts the cursor on `card` in `column`, or that column's last, and
    /// scrolls it into view. A Visual selection of cards stays in its
    /// column: going to another leaves it.
    fn move_cursor(&mut self, column: usize, card: usize, cx: &mut Context<Self>) {
        let column = column.min(self.board.columns.len().saturating_sub(1));
        if column != self.column && self.mode == Mode::Visual && self.tab == BoardTab::Cards {
            self.mode = Mode::Normal;
        }
        self.column = column;
        self.card = card.min(self.cards_in(self.column).saturating_sub(1));
        self.reveal_cursor(cx);
    }

    fn reveal_cursor(&mut self, cx: &mut Context<Self>) {
        self.board_scroll.scroll_to_item(self.column);
        if let Some(scroll) = self.column_scrolls.get(self.column) {
            scroll.scroll_to_item(self.card);
        }
        cx.notify();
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
        if let Some(to) = self.board.move_cards(self.column, self.selection(), down) {
            self.reselect(to);
            self.reveal_cursor(cx);
        }
    }

    /// The selection goes along, into the other column.
    fn move_cards_across(&mut self, right: bool, cx: &mut Context<Self>) {
        let selection = self.selection();
        if let Some((column, to)) = self.board.move_cards_across(self.column, selection, right) {
            self.column = column;
            self.reselect(to);
            self.reveal_cursor(cx);
        }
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
        let selection = self.selection();
        if let Some(to) = self.board.move_columns(selection.clone(), right) {
            shift(&mut self.column_scrolls, selection, right);
            self.reselect(to);
            self.reveal_cursor(cx);
        }
    }

    /// The selected cards or columns; in Normal mode, the cursor's.
    fn delete_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.selection();
        match self.tab {
            BoardTab::Cards => {
                self.board.delete_cards(self.column, selection.clone());
                self.card = selection.start;
            }
            BoardTab::Columns => {
                let end = selection.end.min(self.column_scrolls.len());
                self.column_scrolls.drain(selection.start.min(end)..end);
                self.board.delete_columns(selection.clone());
                self.column = selection.start;
            }
        }
        self.enter_mode(Mode::Normal, window, cx);
        self.move_cursor(self.column, self.card, cx);
    }

    /// Edit mode edits the cursor's card on the Cards tab, and its column's
    /// title on the Columns tab.
    fn enter_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving Edit mode, by any route, keeps the edit (like Vim).
        if mode != Mode::Edit {
            self.save_edit(cx);
        }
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
        } else {
            window.focus(&self.focus_handle);
        }
        self.mode = mode;
        cx.notify();
    }

    fn stop_editing(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::Edit {
            self.save_edit(cx);
            self.mode = Mode::Normal;
            cx.notify();
        }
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

    /// A selection is of one tab's things, so it leaves Visual mode.
    fn set_tab(&mut self, tab: BoardTab, cx: &mut Context<Self>) {
        if self.mode == Mode::Visual {
            self.mode = Mode::Normal;
        }
        self.tab = tab;
        cx.notify();
    }

    fn render_column(
        &self,
        c: usize,
        column: &Column,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Muted while the command palette or the sidebar has the keys, as
        // the task list's cursor is.
        let cursor_color = if self.workspace_mode.is_some() {
            rgb(surface::BORDER_MUTED)
        } else {
            rgb(ACCENT)
        };
        // On the Columns tab the cursor is on the whole column, not a card.
        let at_cursor = c == self.column;
        let on_cards = self.tab == BoardTab::Cards;
        let editing_column = !on_cards && at_cursor && self.mode == Mode::Edit;
        let selected_cards = (on_cards && at_cursor && self.mode == Mode::Visual)
            .then(|| self.selection());
        let selected = !on_cards && self.mode == Mode::Visual && self.selection().contains(&c);
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .px_6()
            .pt_5()
            .pb_4()
            .children(
                column
                    .color
                    .map(|color| div().flex_none().size_2().rounded_full().bg(rgb(color))),
            )
            .child(column_title(
                if editing_column {
                    self.column_title_input.clone().into_any_element()
                } else {
                    column.title.clone().into_any_element()
                },
                editing_column,
            ))
            .child(
                div()
                    .flex_none()
                    .text_sm()
                    .text_color(rgb(text::MUTED))
                    .child(column.cards.len().to_string()),
            );
        let cards = column.cards.iter().enumerate().map(|(i, item)| {
            let at_card = on_cards && at_cursor && i == self.card;
            let editing = at_card && self.mode == Mode::Edit;
            let selected = selected_cards.as_ref().is_some_and(|cards| cards.contains(&i));
            let description_focused = editing
                && self.card_description_input.focus_handle(cx).is_focused(window);
            let editors = editing.then(|| CardEditors {
                title: &self.card_title_input,
                description: &self.card_description_input,
                description_focused,
            });
            card(item, editors)
                .id(("card", i))
                .border_color(if editing {
                    // The fields' box has the accent instead.
                    rgb(surface::BORDER_MUTED)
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
                        d.bg(rgba(selection::BOARD_BG))
                    }
                })
                // Clicks on the card being edited are for its inputs.
                .when(!editing, |d| {
                    d.cursor_pointer()
                        .hover(|style| {
                            if selected {
                                style.bg(rgba(selection::BOARD_HOVER))
                            } else {
                                // White at 8%, from 6%.
                                style.bg(rgba(0xffffff14))
                            }
                        })
                        // A click leaves Visual mode, as in the task list.
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if this.mode == Mode::Visual {
                                this.enter_mode(Mode::Normal, window, cx);
                            }
                            this.move_cursor(c, i, cx);
                            this.open_card(cx);
                        }))
                })
        });
        // Where a card would go, so the cursor has somewhere to be.
        let empty = column.cards.is_empty().then(|| {
            div()
                .h_16()
                .rounded_lg()
                .border(BORDER_WIDTH)
                .border_dashed()
                .border_color(if on_cards && at_cursor {
                    cursor_color
                } else {
                    match column.color {
                        // Its color at 20%.
                        Some(color) => rgba(color << 8 | 0x33),
                        None => rgb(surface::BORDER),
                    }
                })
        });

        div()
            .id(("column", c))
            .flex_none()
            .w(COLUMN_WIDTH)
            .max_h_full()
            .flex()
            .flex_col()
            .rounded_2xl()
            // Always there, so the cursor's doesn't shift the layout.
            .border(BORDER_WIDTH)
            .border_color(if editing_column {
                // The title's box has the accent instead.
                rgb(surface::BORDER_MUTED)
            } else if (!on_cards && at_cursor) || selected {
                cursor_color
            } else {
                transparent_black().into()
            })
            .bg(match column.color {
                // Muted, as the cursor, while the workspace has the keys.
                _ if selected && self.workspace_mode.is_some() => rgba(selection::MUTED),
                _ if selected => rgba(selection::BOARD_BG),
                // Its color at 8%, over the window's.
                Some(color) => rgba(color << 8 | 0x14),
                // White at 6%, as its cards.
                None => rgba(0xffffff0f),
            })
            // A click leaves Visual mode, as a card's does.
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.mode == Mode::Visual {
                    this.enter_mode(Mode::Normal, window, cx);
                }
                this.move_cursor(c, this.card, cx)
            }))
            .child(header)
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
                    .gap_3()
                    .px_4()
                    .pb_4()
                    .scrollbar_padding(px(16.))
                    .children(cards)
                    .children(empty),
            )
            .into_any_element()
    }
}

/// Around the column title's text, inside its box's border.
const COLUMN_TITLE_PADDING_X: Pixels = px(4.);
const COLUMN_TITLE_PADDING_Y: Pixels = px(1.);
/// The text input's: as wide as its text plus the cursor after it.
const CURSOR_WIDTH: Pixels = px(2.);

/// A column's title, in a box like a card's fields while it's edited. The box
/// is there unseen otherwise, so editing shifts nothing; pulled out by its
/// padding and border, so it doesn't push the dot and the count away. Too
/// long for the column, it's cut short with an ellipsis, on one line as the
/// input is, which scrolls instead.
fn column_title(title: AnyElement, editing: bool) -> Div {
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
        .map(|d| {
            if editing {
                // The input is wider than the text by the cursor.
                d.pr(COLUMN_TITLE_PADDING_X - CURSOR_WIDTH)
                    .border_color(rgb(ACCENT))
                    .bg(rgb(surface::SUNKEN))
            } else {
                d.pr(COLUMN_TITLE_PADDING_X)
                    .border_color(transparent_black())
                    .truncate()
            }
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
        // The bands already have `ROOT_PADDING` at their sides.
        let header = div()
            .px(WIDE_PADDING - ROOT_PADDING)
            .text_xl()
            .font_weight(FontWeight::BOLD)
            .child(self.title.clone());
        let columns: Vec<_> = self
            .board
            .columns
            .iter()
            .enumerate()
            .map(|(c, column)| self.render_column(c, column, window, cx))
            .collect();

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
            move |tab, _, cx| {
                view.update(cx, |this, cx| this.set_tab(tab, cx)).ok();
            },
        );

        let mut context = KeyContext::default();
        context.add("Board");
        context.set("tab", self.tab.context_name());
        context.set("mode", self.mode.context_name());

        main_content_wrapper()
            .key_context(context)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.move_cursor(this.column, this.card + 1, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_cursor(this.column, this.card.saturating_sub(1), cx)
            }))
            .on_action(
                cx.listener(|this, _: &MoveToTop, _, cx| this.move_cursor(this.column, 0, cx)),
            )
            .on_action(cx.listener(|this, _: &MoveToBottom, _, cx| {
                this.move_cursor(this.column, usize::MAX, cx)
            }))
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
            .on_action(cx.listener(|this, _: &Delete, window, cx| {
                this.delete_selection(window, cx)
            }))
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
                cx.listener(|this, _: &NextTab, _, cx| this.set_tab(this.tab.step(true), cx)),
            )
            .on_action(
                cx.listener(|this, _: &PrevTab, _, cx| this.set_tab(this.tab.step(false), cx)),
            )
            .child(main_content_header(header, None))
            .child(main_content(
                div()
                    .id("board")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .gap_6()
                    .px(WIDE_PADDING)
                    .py_3()
                    .overflow_x_scroll()
                    .track_scroll(&self.board_scroll)
                    .children(columns)
                    .map(|mut board| {
                        // gpui otherwise turns the vertical wheel into a
                        // horizontal scroll here, where only x scrolls.
                        board.style().restrict_scroll_to_axis = Some(true);
                        board
                    }),
            ))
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
}
