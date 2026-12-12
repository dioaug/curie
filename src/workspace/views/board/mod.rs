mod card;
pub mod card_dialog;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement, IntoElement, KeyContext, ParentElement, Pixels, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, actions,
    div, prelude::FluentBuilder, px, rgb, rgba, transparent_black,
};

use crate::actions::{
    Cancel, Edit, EditAtStart, MoveDown, MoveToBottom, MoveToTop, MoveUp, NextTab, PrevTab,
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
use crate::model::board::{Board, Card, Column};
use crate::theme::colors::{ACCENT, surface, text};
use card::{CardEditors, card};

actions!(
    board,
    [
        /// The cursor to the column on the left, or on the right.
        PrevColumn,
        NextColumn,
        /// The cursor's card past its neighbour, or into the next column.
        MoveCardDown,
        MoveCardUp,
        MoveCardLeft,
        MoveCardRight,
        /// The cursor's card, in a dialog.
        OpenCard,
        /// The cursor's column past its neighbour, on the Columns tab.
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
    /// Normal, or Edit while the cursor's card is edited.
    mode: Mode,
    title_input: Entity<TextInput>,
    description_input: Entity<TextInput>,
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
        let title_input = cx.new(|cx| TextInput::new("Title", cx).plain().wrap());
        let description_input = cx.new(|cx| TextInput::new("Description", cx).plain().wrap());
        let _subscriptions = vec![
            // Enter in either saves and goes back to Normal.
            cx.subscribe_in(&title_input, window, |this, _, _: &Submit, window, cx| {
                this.enter_mode(Mode::Normal, window, cx)
            }),
            cx.subscribe_in(&description_input, window, |this, _, _: &Submit, window, cx| {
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
            title_input,
            description_input,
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

    fn cards_in(&self, column: usize) -> usize {
        self.board.columns[column].cards.len()
    }

    /// Puts the cursor on `card` in `column`, or that column's last, and
    /// scrolls it into view.
    fn move_cursor(&mut self, column: usize, card: usize, cx: &mut Context<Self>) {
        self.column = column.min(self.board.columns.len().saturating_sub(1));
        self.card = card.min(self.cards_in(self.column).saturating_sub(1));
        self.board_scroll.scroll_to_item(self.column);
        self.column_scrolls[self.column].scroll_to_item(self.card);
        cx.notify();
    }

    fn move_card(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(to) = self.board.move_card(self.column, self.card, down) {
            self.move_cursor(self.column, to, cx);
        }
    }

    fn move_card_across(&mut self, right: bool, cx: &mut Context<Self>) {
        if let Some((column, card)) = self.board.move_card_across(self.column, self.card, right) {
            self.move_cursor(column, card, cx);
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

    fn move_column(&mut self, right: bool, cx: &mut Context<Self>) {
        if let Some(to) = self.board.move_column(self.column, right) {
            self.column_scrolls.swap(self.column, to);
            self.move_cursor(to, self.card, cx);
        }
    }

    /// Edit mode edits the cursor's card, on the Cards tab.
    fn enter_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving Edit mode, by any route, keeps the edit (like Vim).
        if mode != Mode::Edit {
            self.save_edit(cx);
        }
        if mode == Mode::Edit {
            let Some(card) = self.card(self.column, self.card) else {
                return;
            };
            if self.tab != BoardTab::Cards {
                return;
            }
            let (title, description) = (card.title.clone(), card.description.clone());
            self.title_input
                .update(cx, |input, cx| input.set_text(title, cx));
            self.description_input
                .update(cx, |input, cx| input.set_text(description.unwrap_or_default(), cx));
            window.focus(&self.title_input.focus_handle(cx));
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

    /// Emptying the title keeps the old one, as a task's text; emptying the
    /// description removes it.
    fn save_edit(&mut self, cx: &App) {
        if self.mode != Mode::Edit {
            return;
        }
        let title = self.title_input.read(cx).text().trim().to_owned();
        let description = self.description_input.read(cx).text().trim().to_owned();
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

    fn step_field(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let current = if self.description_input.focus_handle(cx).is_focused(window) {
            CardField::Description
        } else {
            CardField::Title
        };
        let input = match current.step(forward) {
            CardField::Title => &self.title_input,
            CardField::Description => &self.description_input,
        };
        window.focus(&input.focus_handle(cx));
    }

    fn set_tab(&mut self, tab: BoardTab, cx: &mut Context<Self>) {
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
                    .map(|color| div().size_2().rounded_full().bg(rgb(color))),
            )
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(text::PRIMARY))
                    .child(column.title.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(text::MUTED))
                    .child(column.cards.len().to_string()),
            );
        let cards = column.cards.iter().enumerate().map(|(i, item)| {
            let at_card = on_cards && at_cursor && i == self.card;
            let editing = at_card && self.mode == Mode::Edit;
            let editors = editing.then(|| CardEditors {
                title: &self.title_input,
                description: &self.description_input,
                description_focused: self.description_input.focus_handle(cx).is_focused(window),
            });
            card(item, editors)
                .id(("card", i))
                .border_color(if editing {
                    // The fields' box has the accent instead.
                    rgb(surface::BORDER_MUTED)
                } else if at_card {
                    cursor_color
                } else {
                    transparent_black().into()
                })
                // Clicks on the card being edited are for its inputs.
                .when(!editing, |d| {
                    d.cursor_pointer()
                        // White at 8%, from 6%.
                        .hover(|style| style.bg(rgba(0xffffff14)))
                        .on_click(cx.listener(move |this, _, _, cx| {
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
                .border_2()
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
            .border_2()
            .border_color(if !on_cards && at_cursor {
                cursor_color
            } else {
                transparent_black().into()
            })
            .bg(match column.color {
                // Its color at 8%, over the window's.
                Some(color) => rgba(color << 8 | 0x14),
                // White at 6%, as its cards.
                None => rgba(0xffffff0f),
            })
            .on_click(cx.listener(move |this, _, _, cx| this.move_cursor(c, this.card, cx)))
            .child(header)
            .child(
                ScrollArea::new(("cards", c))
                    .track_scroll(&self.column_scrolls[c])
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
            .on_action(cx.listener(|this, _: &MoveCardDown, _, cx| this.move_card(true, cx)))
            .on_action(cx.listener(|this, _: &MoveCardUp, _, cx| this.move_card(false, cx)))
            .on_action(
                cx.listener(|this, _: &MoveCardLeft, _, cx| this.move_card_across(false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveCardRight, _, cx| this.move_card_across(true, cx)),
            )
            .on_action(cx.listener(|this, _: &OpenCard, _, cx| this.open_card(cx)))
            .on_action(cx.listener(|this, _: &Edit, window, cx| {
                this.enter_mode(Mode::Edit, window, cx)
            }))
            .on_action(cx.listener(|this, _: &EditAtStart, window, cx| {
                this.enter_mode(Mode::Edit, window, cx);
                if this.mode == Mode::Edit {
                    this.title_input.update(cx, |input, cx| input.move_to(0, cx));
                }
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
                cx.listener(|this, _: &MoveColumnLeft, _, cx| this.move_column(false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveColumnRight, _, cx| this.move_column(true, cx)),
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
