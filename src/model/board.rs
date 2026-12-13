use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::hex_color;
use super::task::{Filter, Tasks};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Low,
    Medium,
    High,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Card {
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<Priority>,
    #[serde(default)]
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

#[derive(Clone, Serialize, Deserialize)]
pub struct Column {
    pub title: String,
    /// An `0xrrggbb` color, as a sidebar entry's.
    #[serde(with = "hex_color", default)]
    pub color: Option<u32>,
    #[serde(default)]
    pub cards: Vec<Card>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Board {
    pub columns: Vec<Column>,
}

/// Cards next to each other in a column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardRun {
    pub column: usize,
    pub cards: Range<usize>,
}

impl Board {
    /// What a new board starts with: its columns, empty.
    pub fn starter() -> Self {
        let column = |title: &str, color| Column {
            title: title.to_owned(),
            color,
            cards: Vec::new(),
        };
        Self {
            columns: vec![
                column("To Do", None),
                column("In Progress", Some(0xfab387)),
                column("In Review", Some(0x89dceb)),
            ],
        }
    }

    /// Moves column `column`'s `cards` past the card below them, or above;
    /// returns where they went, or `None` at the end.
    pub fn move_cards(
        &mut self,
        column: usize,
        cards: Range<usize>,
        down: bool,
    ) -> Option<Range<usize>> {
        shift(&mut self.columns.get_mut(column)?.cards, cards, down)
    }

    /// Moves each of `runs` of columns past the column on its right, or its
    /// left: see `shift_runs`.
    pub fn move_column_runs(
        &mut self,
        runs: &[Range<usize>],
        right: bool,
    ) -> Option<Vec<Range<usize>>> {
        shift_runs(&mut self.columns, runs, right)
    }

    /// As `move_cards`, each run, in a column of its own. Returns where they
    /// went, in the same order; or `None`, moving none, if one is at its end.
    pub fn move_card_runs(&mut self, runs: &[CardRun], down: bool) -> Option<Vec<CardRun>> {
        let movable = runs.iter().all(|run| {
            let len = self.columns.get(run.column).map_or(0, |column| column.cards.len());
            let room = if down { run.cards.end < len } else { run.cards.start > 0 };
            !run.cards.is_empty() && run.cards.end <= len && room
        });
        if !movable {
            return None;
        }
        runs.iter()
            .map(|run| {
                let cards = self.move_cards(run.column, run.cards.clone(), down)?;
                Some(CardRun { column: run.column, cards })
            })
            .collect()
    }

    /// Moves the cards of `runs`, each in a column of its own, together into
    /// the column past the furthest on the right, or on the left: in the
    /// order of their columns, at the height of the furthest's, or last if
    /// that one is shorter. Returns where each run went, in the same order;
    /// or `None` at the end.
    pub fn move_card_runs_across(
        &mut self,
        runs: &[CardRun],
        right: bool,
    ) -> Option<Vec<CardRun>> {
        let valid = runs.iter().all(|run| {
            let len = self.columns.get(run.column).map_or(0, |column| column.cards.len());
            !run.cards.is_empty() && run.cards.end <= len
        });
        let furthest = if right {
            runs.iter().max_by_key(|run| run.column)?
        } else {
            runs.iter().min_by_key(|run| run.column)?
        };
        let to_column = if right {
            (furthest.column + 1 < self.columns.len()).then_some(furthest.column + 1)?
        } else {
            furthest.column.checked_sub(1)?
        };
        if !valid {
            return None;
        }
        let at = furthest.cards.start.min(self.columns[to_column].cards.len());
        let mut order: Vec<usize> = (0..runs.len()).collect();
        order.sort_by_key(|&i| runs[i].column);
        let mut moved = runs.to_vec();
        let mut gathered = Vec::new();
        for i in order {
            let start = at + gathered.len();
            gathered.extend(self.columns[runs[i].column].cards.drain(runs[i].cards.clone()));
            moved[i] = CardRun {
                column: to_column,
                cards: start..at + gathered.len(),
            };
        }
        self.columns[to_column].cards.splice(at..at, gathered);
        Some(moved)
    }

    /// Each run, in a column of its own; as `delete_cards`, ignores cards
    /// past a column's end.
    pub fn delete_card_runs(&mut self, runs: &[CardRun]) {
        for run in runs {
            self.delete_cards(run.column, run.cards.clone());
        }
    }

    /// Ignores cards past the column's end.
    pub fn delete_cards(&mut self, column: usize, cards: Range<usize>) {
        if let Some(column) = self.columns.get_mut(column) {
            let end = cards.end.min(column.cards.len());
            column.cards.drain(cards.start.min(end)..end);
        }
    }

    /// Each of `runs` of columns: see `remove_runs`.
    pub fn delete_columns(&mut self, runs: &[Range<usize>]) {
        remove_runs(&mut self.columns, runs);
    }
}

/// Moves `range` of `items` past the item after it, or before it; returns
/// where it went, or `None` at the end.
pub fn shift<T>(items: &mut [T], range: Range<usize>, forward: bool) -> Option<Range<usize>> {
    if range.is_empty() || range.end > items.len() {
        return None;
    }
    if forward {
        if range.end == items.len() {
            return None;
        }
        items[range.start..range.end + 1].rotate_right(1);
        Some(range.start + 1..range.end + 1)
    } else {
        let before = range.start.checked_sub(1)?;
        items[before..range.end].rotate_left(1);
        Some(before..range.end - 1)
    }
}

/// As `shift`, each of `runs`, with items between them. Returns where they
/// went, in the same order; or `None`, moving none, if one is at the end.
pub fn shift_runs<T>(
    items: &mut [T],
    runs: &[Range<usize>],
    forward: bool,
) -> Option<Vec<Range<usize>>> {
    let movable = runs.iter().all(|run| {
        let room = if forward { run.end < items.len() } else { run.start > 0 };
        !run.is_empty() && run.end <= items.len() && room
    });
    if !movable {
        return None;
    }
    runs.iter().map(|run| shift(items, run.clone(), forward)).collect()
}

/// Removes each of `runs` from `items`, ignoring what's past the end.
pub fn remove_runs<T>(items: &mut Vec<T>, runs: &[Range<usize>]) {
    let mut runs = runs.to_vec();
    // The last first, so the others' items stay where they are.
    runs.sort_by_key(|run| std::cmp::Reverse(run.start));
    for run in runs {
        let end = run.end.min(items.len());
        items.drain(run.start.min(end)..end);
    }
}

/// `indexes`, rising, as runs of indexes next to each other.
pub fn runs_of(indexes: impl IntoIterator<Item = usize>) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for i in indexes {
        match runs.last_mut() {
            Some(run) if run.end == i => run.end = i + 1,
            _ => runs.push(i..i + 1),
        }
    }
    runs
}

/// `runs` as one a column, in column order: those in the same column
/// joined, from the first's start to the last's end.
pub fn join_runs(runs: &[CardRun]) -> Vec<CardRun> {
    let mut joined: Vec<CardRun> = Vec::new();
    let mut sorted = runs.to_vec();
    sorted.sort_by_key(|run| (run.column, run.cards.start));
    for run in sorted {
        match joined.last_mut() {
            Some(last) if last.column == run.column => last.cards.end = run.cards.end,
            _ => joined.push(run),
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::task::Task;
    use crate::theme::colors;

    /// A board with every field filled in somewhere.
    fn sample_board() -> Board {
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
    fn move_cards_goes_past_a_neighbour() {
        let mut board = board();
        assert_eq!(board.move_cards(0, 0..1, true), Some(1..2));
        assert_eq!(titles(&board, 0), ["b", "a", "c"]);
        assert_eq!(board.move_cards(0, 1..2, false), Some(0..1));
        assert_eq!(board.move_cards(0, 2..3, true), None);
        assert_eq!(board.move_cards(0, 0..1, false), None);
        assert_eq!(board.move_cards(0, 0..2, true), Some(1..3));
        assert_eq!(titles(&board, 0), ["c", "a", "b"]);
        assert_eq!(board.move_cards(0, 1..3, false), Some(0..2));
        assert_eq!(titles(&board, 0), ["a", "b", "c"]);
        assert_eq!(board.move_cards(1, 0..1, true), None);
    }

    #[test]
    fn move_column_runs_goes_past_a_neighbour() {
        let mut board = board();
        assert_eq!(board.move_column_runs(&[0..1], true), Some(vec![1..2]));
        assert_eq!(titles(&board, 0), ["d"]);
        assert_eq!(titles(&board, 1), ["a", "b", "c"]);
        assert_eq!(board.move_column_runs(&[1..2], true), None);
        assert_eq!(board.move_column_runs(&[0..1], false), None);
        assert_eq!(board.move_column_runs(&[0..2], true), None);
        assert_eq!(board.move_column_runs(&[1..2], false), Some(vec![0..1]));
        assert_eq!(titles(&board, 0), ["a", "b", "c"]);
    }

    #[test]
    fn shift_runs_keeps_the_gaps_or_moves_none() {
        let mut items = [0, 1, 2, 3, 4, 5];
        assert_eq!(shift_runs(&mut items, &[0..2, 3..4], true), Some(vec![1..3, 4..5]));
        assert_eq!(items, [2, 0, 1, 4, 3, 5]);
        assert_eq!(shift_runs(&mut items, &[1..3, 5..6], true), None);
        assert_eq!(shift_runs(&mut items, &[0..1, 4..5], false), None);
        assert_eq!(items, [2, 0, 1, 4, 3, 5]);
    }

    #[test]
    fn remove_runs_and_runs_of() {
        let mut items = vec![0, 1, 2, 3, 4, 5];
        remove_runs(&mut items, &[0..2, 3..4, 5..9]);
        assert_eq!(items, [2, 4]);
        assert_eq!(runs_of([0, 1, 3, 5, 6]), [0..2, 3..4, 5..7]);
        assert_eq!(runs_of([]), Vec::<Range<usize>>::new());
    }

    fn run(column: usize, cards: Range<usize>) -> CardRun {
        CardRun { column, cards }
    }

    #[test]
    fn move_card_runs_moves_all_or_none() {
        let mut board = board();
        let runs = [run(0, 1..2), run(1, 0..1)];
        assert_eq!(board.move_card_runs(&runs, true), None);
        assert_eq!(titles(&board, 0), ["a", "b", "c"]);
        assert_eq!(board.move_card_runs(&runs, false), None);
        let runs = [run(0, 0..2)];
        assert_eq!(board.move_card_runs(&runs, true), Some(vec![run(0, 1..3)]));
        assert_eq!(titles(&board, 0), ["c", "a", "b"]);
    }

    #[test]
    fn move_card_runs_across_keeps_one_run_at_its_height_or_last() {
        let mut board = board();
        let moved = board.move_card_runs_across(&[run(0, 0..1)], true);
        assert_eq!(moved, Some(vec![run(1, 0..1)]));
        assert_eq!(titles(&board, 1), ["a", "d"]);
        let moved = board.move_card_runs_across(&[run(0, 0..2)], true);
        assert_eq!(moved, Some(vec![run(1, 0..2)]));
        assert_eq!(titles(&board, 0), Vec::<&str>::new());
        assert_eq!(titles(&board, 1), ["b", "c", "a", "d"]);
        assert_eq!(board.move_card_runs_across(&[run(1, 3..4)], true), None);
        assert_eq!(board.move_card_runs_across(&[run(0, 0..1)], false), None);
        let moved = board.move_card_runs_across(&[run(1, 2..4)], false);
        assert_eq!(moved, Some(vec![run(0, 0..2)]));
        assert_eq!(titles(&board, 0), ["a", "d"]);
    }

    #[test]
    fn move_card_runs_across_gathers_them_past_the_furthest() {
        let mut board = board();
        board.columns.push(Column {
            title: String::new(),
            color: None,
            cards: vec![Card {
                title: "e".to_owned(),
                description: None,
                priority: None,
                tasks: Tasks::new(Vec::new()),
            }],
        });
        // From the cursor's end, as the view keeps them.
        let runs = [run(1, 0..1), run(0, 1..3)];
        assert_eq!(board.move_card_runs_across(&runs, false), None);
        let moved = board.move_card_runs_across(&runs, true);
        assert_eq!(moved, Some(vec![run(2, 2..3), run(2, 0..2)]));
        assert_eq!(titles(&board, 0), ["a"]);
        assert_eq!(titles(&board, 1), Vec::<&str>::new());
        assert_eq!(titles(&board, 2), ["b", "c", "d", "e"]);
        assert_eq!(join_runs(&moved.unwrap()), [run(2, 0..3)]);
    }

    #[test]
    fn delete_card_runs_deletes_each() {
        let mut board = board();
        board.delete_card_runs(&[run(0, 1..3), run(1, 0..1)]);
        assert_eq!(titles(&board, 0), ["a"]);
        assert_eq!(titles(&board, 1), Vec::<&str>::new());
    }

    #[test]
    fn delete_ignores_what_is_past_the_end() {
        let mut board = board();
        board.delete_cards(0, 1..3);
        assert_eq!(titles(&board, 0), ["a"]);
        board.delete_cards(0, 0..5);
        assert_eq!(titles(&board, 0), Vec::<&str>::new());
        board.delete_cards(7, 0..1);
        board.delete_columns(&[1..4]);
        assert_eq!(board.columns.len(), 1);
        board.delete_columns(&[0..1]);
        assert!(board.columns.is_empty());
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

    fn round_trip(board: &Board) -> serde_json::Value {
        let json = serde_json::to_value(board).unwrap();
        let loaded: Board = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&loaded).unwrap(), json);
        json
    }

    #[test]
    fn a_full_board_goes_round() {
        let json = round_trip(&sample_board());
        assert_eq!(json["columns"][1]["color"], "#fab387");
    }

    #[test]
    fn a_card_with_nothing_but_a_title_goes_round() {
        let board = Board {
            columns: vec![Column {
                title: "To Do".to_owned(),
                color: None,
                cards: vec![Card {
                    title: "Bare".to_owned(),
                    description: None,
                    priority: None,
                    tasks: Tasks::default(),
                }],
            }],
        };
        let json = round_trip(&board);
        assert!(json["columns"][0]["color"].is_null());
    }

    #[test]
    fn a_priority_is_saved_by_name() {
        assert_eq!(serde_json::to_value(Priority::High).unwrap(), "high");
    }

    #[test]
    fn optional_fields_can_be_left_out_of_a_file() {
        let board: Board = serde_json::from_str(
            r#"{ "columns": [{ "title": "To Do", "cards": [{ "title": "Bare" }] }] }"#,
        )
        .unwrap();
        let card = &board.columns[0].cards[0];
        assert!(board.columns[0].color.is_none());
        assert!(card.description.is_none() && card.priority.is_none() && card.tasks.is_empty());
    }

    #[test]
    fn a_color_that_isn_t_hex_is_refused() {
        let json = r##"{ "columns": [{ "title": "To Do", "color": "#61af", "cards": [] }] }"##;
        assert!(serde_json::from_str::<Board>(json).is_err());
    }
}
