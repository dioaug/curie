use std::time::Instant;

use gpui::{Axis, Bounds, Context, MouseButton, MouseMoveEvent, Pixels, Point, Window, point, px};

use super::{BoardTab, BoardView};
use crate::components::box_select::{box_between, past_threshold, touch};
use crate::components::scroll_area::{clamp_px, scroll_at_edge, scroll_y};
use crate::mode::Mode;
use crate::model::board::{CardRun, runs_of};

/// A selection box being drawn with the mouse.
pub(super) struct BoxSelect {
    /// Where it was pressed, on screen at the time: see `BoardView::box_start`.
    start: Point<Pixels>,
    area: BoxArea,
    /// How far what it moves with was scrolled when it was pressed: its
    /// column's cards, down, or the board, sideways.
    start_scroll: Pixels,
    current: Point<Pixels>,
    /// Set once the pointer has moved far enough, so a plain click on empty
    /// space doesn't select anything.
    pub(super) active: bool,
    /// When its column last scrolled for the box, to scroll by the time
    /// since.
    scrolled_at: Option<Instant>,
}

/// Where a box was started, which says what it can select.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BoxArea {
    /// Outside the columns, or anywhere on the Columns tab: the columns it
    /// covers there; on the Cards tab, the cards it covers that are in view,
    /// in any column. The board scrolls as the box reaches its sides.
    Board,
    /// In this column's cards, off any card: only its cards, which scroll as
    /// the box reaches their top or bottom.
    Cards(usize),
}

impl BoardView {
    /// How far the board is scrolled sideways, as the next layout will have
    /// it: see `scroll_y`.
    fn board_x(&self) -> Pixels {
        let max = self.board_scroll.max_offset().width;
        clamp_px(self.board_scroll.offset().x, -max, px(0.))
    }

    /// Column `column` on screen.
    fn column_bounds(&self, column: usize) -> Option<Bounds<Pixels>> {
        // An item's bounds don't have its own list's scroll in them.
        let bounds = self.board_scroll.bounds_for_item(column)?;
        Some(bounds + point(self.board_x(), px(0.)))
    }

    /// Card `card` of column `column` on screen, in view or not. The board's
    /// sideways scroll is in its bounds already, as its column's list is in
    /// the board.
    fn card_bounds(&self, column: usize, card: usize) -> Option<Bounds<Pixels>> {
        let scroll = self.column_scrolls.get(column)?;
        Some(scroll.bounds_for_item(card)? + point(px(0.), scroll_y(scroll)))
    }

    /// Where the box was pressed, on screen now: it moves with what it was
    /// started in as that scrolls, so it can be out of view.
    fn box_start(&self, select: &BoxSelect) -> Point<Pixels> {
        let moved = match select.area {
            BoxArea::Board => point(self.board_x() - select.start_scroll, px(0.)),
            BoxArea::Cards(column) => {
                point(px(0.), scroll_y(&self.column_scrolls[column]) - select.start_scroll)
            }
        };
        select.start + moved
    }

    /// The box, kept inside what it was started in: the board, or its
    /// column's cards. With `visible_only` false, its start can be past
    /// there, scrolled out of view.
    pub(super) fn box_select_bounds(
        &self,
        select: &BoxSelect,
        visible_only: bool,
    ) -> Bounds<Pixels> {
        let area = match select.area {
            BoxArea::Board => self.board_scroll.bounds(),
            BoxArea::Cards(column) => self.column_scrolls[column].bounds(),
        };
        let clamp = |point: Point<Pixels>, clamp_scrolled: bool| {
            let x = clamp_px(point.x, area.left(), area.right());
            let y = clamp_px(point.y, area.top(), area.bottom());
            match select.area {
                _ if clamp_scrolled => Point::new(x, y),
                BoxArea::Board => Point::new(point.x, y),
                BoxArea::Cards(_) => Point::new(x, point.y),
            }
        };
        box_between(clamp(self.box_start(select), visible_only), clamp(select.current, true))
    }

    /// From empty space: on the Cards tab, outside the columns or in a
    /// column's cards, off them; anywhere on the Columns tab, where a column
    /// is what's selected.
    pub(super) fn start_box_select(&mut self, position: Point<Pixels>) {
        if !matches!(self.mode, Mode::Normal | Mode::Visual)
            || !self.board_scroll.bounds().contains(&position)
        {
            return;
        }
        let column = (0..self.board.columns.len()).find(|&column| {
            self.column_bounds(column).is_some_and(|bounds| bounds.contains(&position))
        });
        let area = match (self.tab, column) {
            (BoardTab::Columns, _) | (BoardTab::Cards, None) => BoxArea::Board,
            (BoardTab::Cards, Some(column)) => {
                let in_cards = self.column_scrolls[column].bounds().contains(&position);
                let on_card = (0..self.cards_in(column)).any(|card| {
                    self.card_bounds(column, card).is_some_and(|card| card.contains(&position))
                });
                if !in_cards || on_card {
                    return;
                }
                BoxArea::Cards(column)
            }
        };
        let start_scroll = match area {
            BoxArea::Board => self.board_x(),
            BoxArea::Cards(column) => scroll_y(&self.column_scrolls[column]),
        };
        self.box_select = Some(BoxSelect {
            start: position,
            area,
            start_scroll,
            current: position,
            active: false,
            scrolled_at: None,
        });
    }

    /// Selects (in Visual mode) what the box covers, with the cursor at the
    /// corner it's being drawn to.
    fn update_box_select(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(select) = self.box_select.as_mut() else {
            return;
        };
        select.current = position;
        if !select.active {
            if !past_threshold(select.start, select.current) {
                return;
            }
            select.active = true;
        }
        self.select_in_box(window, cx);
        // Drawn even when it covers nothing.
        cx.notify();
    }

    fn select_in_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(select) = self.box_select.as_ref() else {
            return;
        };
        let (start, current) = (self.box_start(select), select.current);
        let (rightward, downward) = (current.x >= start.x, current.y >= start.y);
        let bounds = self.box_select_bounds(select, false);
        match self.tab {
            BoardTab::Columns => {
                let runs = runs_of((0..self.board.columns.len()).filter(|&column| {
                    self.column_bounds(column).is_some_and(|column| touch(&column, &bounds))
                }));
                let cursor_run = if rightward { runs.last() } else { runs.first() };
                let Some(run) = cursor_run.cloned() else {
                    return self.leave_visual(window, cx);
                };
                let last = run.end - 1;
                let (anchor, cursor) =
                    if rightward { (run.start, last) } else { (last, run.start) };
                self.column = cursor;
                self.card = self.card.min(self.cards_in(cursor).saturating_sub(1));
                if self.mode != Mode::Visual {
                    self.enter_mode(Mode::Visual, window, cx);
                }
                self.visual_anchor = anchor;
                // All next to each other is a plain Visual selection.
                self.box_columns = (runs.len() > 1).then_some(runs);
            }
            BoardTab::Cards => {
                let runs = self.cards_touched(select.area, &bounds);
                let cursor_run = if rightward { runs.last() } else { runs.first() };
                let Some(run) = cursor_run.cloned() else {
                    return self.leave_visual(window, cx);
                };
                let last = run.cards.end - 1;
                let (anchor, cursor) =
                    if downward { (run.cards.start, last) } else { (last, run.cards.start) };
                (self.column, self.card) = (run.column, cursor);
                if self.mode != Mode::Visual {
                    self.enter_mode(Mode::Visual, window, cx);
                }
                self.visual_anchor = anchor;
                // One column's is a plain Visual selection.
                self.box_runs = (runs.len() > 1).then_some(runs);
            }
        }
    }

    /// In each column, the cards `bounds` covers: from the board, only those
    /// in view.
    fn cards_touched(&self, area: BoxArea, bounds: &Bounds<Pixels>) -> Vec<CardRun> {
        let columns = match area {
            BoxArea::Board => 0..self.board.columns.len(),
            BoxArea::Cards(column) => column..column + 1,
        };
        columns
            .filter_map(|column| {
                let view = self.column_scrolls[column].bounds();
                let touched = |&card: &usize| {
                    self.card_bounds(column, card).is_some_and(|card| match area {
                        BoxArea::Board => {
                            let shown = card.intersect(&view);
                            shown.size.height > px(0.) && touch(&shown, bounds)
                        }
                        BoxArea::Cards(_) => touch(&card, bounds),
                    })
                };
                let mut cards = (0..self.cards_in(column)).filter(touched);
                let first = cards.next()?;
                let last = cards.last().unwrap_or(first);
                Some(CardRun { column, cards: first..last + 1 })
            })
            .collect()
    }

    fn leave_visual(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Visual {
            self.enter_mode(Mode::Normal, window, cx);
        }
    }

    pub(super) fn box_select_moved(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.box_select.is_none() {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            // Released somewhere we didn't hear about.
            self.box_select = None;
            cx.notify();
            return;
        }
        self.update_box_select(event.position, window, cx);
    }

    /// Scrolls the board while a box drawn on it is held at its left or
    /// right, or a column's cards while one drawn in them is held at their
    /// top or bottom, growing the selection as more scroll in.
    pub(super) fn scroll_for_box_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(select) = self.box_select.as_mut().filter(|select| select.active) else {
            return;
        };
        let (scroll, at, axis) = match select.area {
            BoxArea::Board => (&self.board_scroll, select.current.x, Axis::Horizontal),
            BoxArea::Cards(column) => {
                (&self.column_scrolls[column], select.current.y, Axis::Vertical)
            }
        };
        if scroll_at_edge(scroll, at, axis, &mut select.scrolled_at) {
            // Not while rendering: it can change the mode. With the pointer
            // as it is then: mouse moves may have come in since.
            cx.on_next_frame(window, |this, window, cx| {
                if let Some(pointer) = this.box_select.as_ref().map(|select| select.current) {
                    this.update_box_select(pointer, window, cx)
                }
            });
            window.request_animation_frame();
        }
    }
}
