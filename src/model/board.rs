use super::task::{Filter, Task, Tasks};
use crate::theme::colors;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    Low,
    Medium,
    High,
}

pub struct Card {
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<Priority>,
    pub tasks: Tasks,
}

impl Card {
    /// The share of its tasks done, 0 to 1; none done when it has none.
    pub fn progress(&self) -> f32 {
        if self.tasks.is_empty() {
            return 0.;
        }
        self.tasks.count(Filter::Done) as f32 / self.tasks.len() as f32
    }
}

pub struct Column {
    pub title: String,
    /// An `0xrrggbb` color, as a sidebar entry's.
    pub color: Option<u32>,
    pub cards: Vec<Card>,
}

pub struct Board {
    pub columns: Vec<Column>,
}

impl Board {
    /// Swaps column `column`'s card `card` with the one below it, or above;
    /// returns where it went, or `None` at the end.
    pub fn move_card(&mut self, column: usize, card: usize, down: bool) -> Option<usize> {
        let cards = &mut self.columns.get_mut(column)?.cards;
        let to = if down {
            (card + 1 < cards.len()).then_some(card + 1)?
        } else {
            card.checked_sub(1)?
        };
        cards.swap(card, to);
        Some(to)
    }

    /// Swaps column `column` with the one on its right, or its left;
    /// returns where it went, or `None` at the end.
    pub fn move_column(&mut self, column: usize, right: bool) -> Option<usize> {
        let to = if right {
            (column + 1 < self.columns.len()).then_some(column + 1)?
        } else {
            column.checked_sub(1)?
        };
        self.columns.swap(column, to);
        Some(to)
    }

    /// Moves column `column`'s card `card` to the column on the right, or on
    /// the left, at the same height, or last if that one is shorter;
    /// returns where it went, or `None` at the end.
    pub fn move_card_across(
        &mut self,
        column: usize,
        card: usize,
        right: bool,
    ) -> Option<(usize, usize)> {
        let to_column = if right {
            (column + 1 < self.columns.len()).then_some(column + 1)?
        } else {
            column.checked_sub(1)?
        };
        if card >= self.columns[column].cards.len() {
            return None;
        }
        let moved = self.columns[column].cards.remove(card);
        let cards = &mut self.columns[to_column].cards;
        let to = card.min(cards.len());
        cards.insert(to, moved);
        Some((to_column, to))
    }
}

/// Some cards to lay the board out with.
pub fn sample_board() -> Board {
    fn card(
        title: &str,
        description: Option<&str>,
        priority: Option<Priority>,
        tasks: &[(&str, bool)],
    ) -> Card {
        let tasks = tasks
            .iter()
            .map(|&(text, done)| {
                let mut task = Task::new(text);
                task.set_done(done);
                task
            })
            .collect();
        Card {
            title: title.to_owned(),
            description: description.map(str::to_owned),
            priority,
            tasks: Tasks::new(tasks),
        }
    }
    Board {
        columns: vec![
            Column {
                title: "To Do".to_owned(),
                color: None,
                cards: vec![
                    card(
                        "Lorem ipsum dolor sit amet",
                        Some("Consectetur adipiscing elit, sed do eiusmod tempor incididunt."),
                        Some(Priority::Medium),
                        &[
                            ("Ut labore et dolore", false),
                            ("Magna aliqua ut enim ad minim veniam", false),
                        ],
                    ),
                    card(
                        "Quis nostrud exercitation ullamco",
                        None,
                        None,
                        &[("Laboris nisi ut aliquip", false)],
                    ),
                    card(
                        "Duis aute irure dolor",
                        None,
                        Some(Priority::Medium),
                        &[
                            ("In reprehenderit", true),
                            ("Voluptate velit esse", false),
                            ("Cillum dolore", false),
                            ("Eu fugiat nulla pariatur", false),
                        ],
                    ),
                ],
            },
            Column {
                title: "In Progress".to_owned(),
                color: Some(0xfab387),
                cards: vec![
                    card(
                        "Excepteur sint occaecat cupidatat",
                        Some("Non proident, sunt in culpa qui officia deserunt mollit."),
                        Some(Priority::High),
                        &[
                            ("Anim id est laborum", true),
                            ("Curabitur pretium tincidunt", true),
                            ("Nulla gravida orci a odio", true),
                            ("Nullam varius turpis", false),
                            ("Et commodo pharetra", false),
                        ],
                    ),
                    card(
                        "Integer in mauris eu nibh",
                        None,
                        Some(Priority::Medium),
                        &[
                            ("Euismod gravida", true),
                            ("Duis ac tellus et risus", true),
                            ("Vulputate vehicula", false),
                            ("Donec lobortis risus", false),
                            ("A elit etiam tempor", false),
                        ],
                    ),
                    card(
                        "Ut ullamcorper ligula eu tempor",
                        None,
                        Some(Priority::Low),
                        &[
                            ("Congue eros est", true),
                            ("Euismod turpis id tincidunt", false),
                            ("Sapien risus", false),
                            ("A quam maecenas", false),
                        ],
                    ),
                ],
            },
            Column {
                title: "In Review".to_owned(),
                color: Some(0x89dceb),
                cards: vec![
                    card(
                        "Fermentum consequat mi",
                        Some("Donec fermentum, pellentesque malesuada nulla a mi."),
                        Some(Priority::Low),
                        &[("Duis sapien sem", true), ("Aliquet nec commodo", true)],
                    ),
                    card(
                        "Aliquam faucibus elit",
                        None,
                        None,
                        &[
                            ("Ut dictum aliquet", true),
                            ("Felis nisl", true),
                            ("Adipiscing sapien", true),
                        ],
                    ),
                ],
            },
            Column {
                title: "Done".to_owned(),
                color: Some(colors::ACCENT),
                cards: Vec::new(),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(board: &Board, column: usize) -> Vec<&str> {
        board.columns[column]
            .cards
            .iter()
            .map(|card| card.title.as_str())
            .collect()
    }

    fn board() -> Board {
        let card = |title: &str| Card {
            title: title.to_owned(),
            description: None,
            priority: None,
            tasks: Tasks::new(Vec::new()),
        };
        let column = |cards: Vec<Card>| Column {
            title: String::new(),
            color: None,
            cards,
        };
        Board {
            columns: vec![
                column(vec![card("a"), card("b"), card("c")]),
                column(vec![card("d")]),
            ],
        }
    }

    #[test]
    fn move_card_swaps_with_a_neighbour() {
        let mut board = board();
        assert_eq!(board.move_card(0, 0, true), Some(1));
        assert_eq!(titles(&board, 0), ["b", "a", "c"]);
        assert_eq!(board.move_card(0, 1, false), Some(0));
        assert_eq!(board.move_card(0, 2, true), None);
        assert_eq!(board.move_card(0, 0, false), None);
        assert_eq!(titles(&board, 0), ["a", "b", "c"]);
    }

    #[test]
    fn move_card_across_keeps_its_height_or_goes_last() {
        let mut board = board();
        assert_eq!(board.move_card_across(0, 0, true), Some((1, 0)));
        assert_eq!(titles(&board, 1), ["a", "d"]);
        assert_eq!(board.move_card_across(0, 1, true), Some((1, 1)));
        assert_eq!(titles(&board, 1), ["a", "c", "d"]);
        assert_eq!(board.move_card_across(1, 2, true), None);
        assert_eq!(board.move_card_across(0, 0, false), None);
        assert_eq!(board.move_card_across(1, 2, false), Some((0, 1)));
        assert_eq!(titles(&board, 0), ["b", "d"]);
    }

    #[test]
    fn move_column_swaps_with_a_neighbour() {
        let mut board = board();
        assert_eq!(board.move_column(0, true), Some(1));
        assert_eq!(titles(&board, 0), ["d"]);
        assert_eq!(titles(&board, 1), ["a", "b", "c"]);
        assert_eq!(board.move_column(1, true), None);
        assert_eq!(board.move_column(0, false), None);
        assert_eq!(board.move_column(1, false), Some(0));
        assert_eq!(titles(&board, 0), ["a", "b", "c"]);
    }

    #[test]
    fn progress_is_the_share_done() {
        let mut tasks = Tasks::new(vec![Task::new("a"), Task::new("b")]);
        tasks.get_mut(0).unwrap().set_done(true);
        let card = Card {
            title: String::new(),
            description: None,
            priority: None,
            tasks,
        };
        assert_eq!(card.progress(), 0.5);
        let empty = Card {
            tasks: Tasks::new(Vec::new()),
            ..card
        };
        assert_eq!(empty.progress(), 0.);
    }
}
