use std::ops::{Index, IndexMut};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    InProgress,
    Done,
}

impl Filter {
    pub const ALL: [Filter; 3] = [Filter::All, Filter::InProgress, Filter::Done];

    /// The next one along `ALL`, as the tabs show them; the last stays.
    pub fn step(self, forward: bool) -> Filter {
        let i = Self::ALL
            .iter()
            .position(|&filter| filter == self)
            .unwrap_or(0);
        let i = if forward {
            (i + 1).min(Self::ALL.len() - 1)
        } else {
            i.saturating_sub(1)
        };
        Self::ALL[i]
    }

    pub fn matches(self, task: &Task) -> bool {
        match self {
            Filter::All => true,
            Filter::InProgress => !task.done,
            Filter::Done => task.done,
        }
    }
}

pub struct Task {
    pub text: String,
    // Private so `completed_at` can't fall out of step with it.
    done: bool,
    completed_at: Option<Instant>,
}

impl Task {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            done: false,
            completed_at: None,
        }
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// `None` while it isn't done, and for tasks that started out done.
    pub fn completed_at(&self) -> Option<Instant> {
        self.completed_at
    }

    pub fn set_done(&mut self, done: bool) {
        if done != self.done {
            self.completed_at = done.then(Instant::now);
        }
        self.done = done;
    }

    pub fn toggle_done(&mut self) {
        self.set_done(!self.done);
    }
}

pub struct Tasks {
    tasks: Vec<Task>,
}

impl Tasks {
    pub fn new(tasks: Vec<Task>) -> Self {
        Self { tasks }
    }

    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Task> {
        self.tasks.iter()
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut Task> {
        self.tasks.get_mut(index)
    }

    pub fn count(&self, filter: Filter) -> usize {
        self.tasks
            .iter()
            .filter(|task| filter.matches(task))
            .count()
    }

    pub fn insert(&mut self, index: usize, text: impl Into<String>) {
        self.tasks.insert(index, Task::new(text));
    }

    /// `indices` can be in any order: removing from the back first keeps the
    /// rest pointing at the same tasks.
    pub fn remove(&mut self, indices: &[usize]) {
        let mut indices = indices.to_vec();
        indices.sort_unstable();
        indices.dedup();
        for i in indices.into_iter().rev() {
            self.tasks.remove(i);
        }
    }

    /// The tasks between shift by one to make room, so moving down lands
    /// after the task that was at `to`, and moving up before it.
    pub fn move_to(&mut self, from: usize, to: usize) {
        let task = self.tasks.remove(from);
        self.tasks.insert(to, task);
    }

    /// Moves each task in `slots` (ascending indexes) to the next slot, and
    /// the last to the first; or the other way unless `down`. Tasks outside
    /// `slots` stay put, so a filtered list's rows can move past each other
    /// around the hidden tasks between them.
    pub fn rotate(&mut self, slots: &[usize], down: bool) {
        if down {
            for pair in slots.windows(2).rev() {
                self.tasks.swap(pair[0], pair[1]);
            }
        } else {
            for pair in slots.windows(2) {
                self.tasks.swap(pair[0], pair[1]);
            }
        }
    }
}

impl Index<usize> for Tasks {
    type Output = Task;

    fn index(&self, index: usize) -> &Task {
        &self.tasks[index]
    }
}

impl IndexMut<usize> for Tasks {
    fn index_mut(&mut self, index: usize) -> &mut Task {
        &mut self.tasks[index]
    }
}

pub fn sample_tasks() -> Tasks {
    const TEXTS: [&str; 30] = [
        "Lorem ipsum dolor sit amet",
        "Consectetur adipiscing elit",
        "Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua",
        "Ut enim ad minim veniam",
        "Quis nostrud exercitation ullamco laboris",
        "Nisi ut aliquip ex ea commodo consequat",
        "Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur",
        "Excepteur sint occaecat cupidatat non proident",
        "Sunt in culpa qui officia deserunt mollit anim id est laborum",
        "Curabitur pretium tincidunt lacus",
        "Nulla gravida orci a odio",
        "Nullam varius, turpis et commodo pharetra, est eros bibendum elit, nec luctus magna felis sollicitudin mauris",
        "Integer in mauris eu nibh euismod gravida",
        "Duis ac tellus et risus vulputate vehicula",
        "Donec lobortis risus a elit",
        "Etiam tempor",
        "Ut ullamcorper, ligula eu tempor congue, eros est euismod turpis",
        "Id tincidunt sapien risus a quam",
        "Maecenas fermentum consequat mi",
        "Donec fermentum, pellentesque malesuada nulla a mi",
        "Duis sapien sem, aliquet nec, commodo eget, consequat quis, neque",
        "Aliquam faucibus, elit ut dictum aliquet",
        "Felis nisl adipiscing sapien, sed malesuada diam lacus eget erat",
        "Cras mollis scelerisque nunc",
        "Nullam arcu",
        "Aliquam consequat",
        "Curabitur augue lorem, dapibus quis, laoreet et, pretium ac, nisi",
        "Aenean magna nisl, mollis quis, molestie eu, feugiat in, orci",
        "In hac habitasse platea dictumst",
        "Fusce convallis, mauris imperdiet gravida bibendum",
    ];
    let tasks = TEXTS
        .iter()
        .enumerate()
        .map(|(i, text)| Task {
            done: i % 3 == 2,
            ..Task::new(*text)
        })
        .collect();
    Tasks::new(tasks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tasks(texts: &[&str]) -> Tasks {
        Tasks::new(texts.iter().map(|&text| Task::new(text)).collect())
    }

    fn texts(tasks: &Tasks) -> Vec<&str> {
        tasks.tasks.iter().map(|task| task.text.as_str()).collect()
    }

    #[test]
    fn insert_puts_the_task_at_the_index() {
        let mut list = tasks(&["a", "b"]);
        list.insert(1, "new");
        list.insert(3, "last");
        assert_eq!(texts(&list), ["a", "new", "b", "last"]);
    }

    #[test]
    fn remove_takes_indices_in_any_order() {
        let mut list = tasks(&["a", "b", "c", "d", "e"]);
        list.remove(&[3, 0, 3, 1]);
        assert_eq!(texts(&list), ["c", "e"]);
    }

    #[test]
    fn move_to_down_lands_after_the_target() {
        let mut list = tasks(&["a", "b", "c", "d"]);
        list.move_to(0, 2);
        assert_eq!(texts(&list), ["b", "c", "a", "d"]);
    }

    #[test]
    fn move_to_up_lands_before_the_target() {
        let mut list = tasks(&["a", "b", "c", "d"]);
        list.move_to(3, 1);
        assert_eq!(texts(&list), ["a", "d", "b", "c"]);
    }

    #[test]
    fn rotate_down_moves_a_group_past_its_neighbour() {
        // "b" and "c" are selected, "d" is the next row.
        let mut list = tasks(&["a", "b", "c", "d"]);
        list.rotate(&[1, 2, 3], true);
        assert_eq!(texts(&list), ["a", "d", "b", "c"]);
    }

    #[test]
    fn rotate_up_moves_a_group_past_its_neighbour() {
        // "c" and "d" are selected, "b" is the row before.
        let mut list = tasks(&["a", "b", "c", "d"]);
        list.rotate(&[1, 2, 3], false);
        assert_eq!(texts(&list), ["a", "c", "d", "b"]);
    }

    #[test]
    fn rotate_leaves_hidden_tasks_in_place() {
        // A filter hides "x" and "y": only slots 0, 2 and 4 are rows.
        let mut list = tasks(&["a", "x", "b", "y", "c"]);
        list.rotate(&[0, 2, 4], true);
        assert_eq!(texts(&list), ["c", "x", "a", "y", "b"]);
        list.rotate(&[0, 2, 4], false);
        assert_eq!(texts(&list), ["a", "x", "b", "y", "c"]);
    }

    #[test]
    fn completed_at_follows_done() {
        let mut task = Task::new("a");
        assert!(task.completed_at().is_none());
        task.set_done(true);
        let at = task.completed_at();
        assert!(task.is_done() && at.is_some());
        task.set_done(true);
        assert_eq!(
            task.completed_at(),
            at,
            "marking it done again keeps the time"
        );
        task.toggle_done();
        assert!(!task.is_done() && task.completed_at().is_none());
    }

    #[test]
    fn count_follows_the_filter() {
        let mut list = tasks(&["a", "b", "c"]);
        list[1].set_done(true);
        assert_eq!(list.count(Filter::All), 3);
        assert_eq!(list.count(Filter::InProgress), 2);
        assert_eq!(list.count(Filter::Done), 1);
    }

    #[test]
    fn filter_steps_stop_at_the_ends() {
        assert!(Filter::All.step(true) == Filter::InProgress);
        assert!(Filter::InProgress.step(true) == Filter::Done);
        assert!(Filter::Done.step(true) == Filter::Done);
        assert!(Filter::Done.step(false) == Filter::InProgress);
        assert!(Filter::All.step(false) == Filter::All);
    }
}
