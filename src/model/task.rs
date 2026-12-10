use std::time::Instant;

use crate::components::checkbox::CHECK_DURATION;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    InProgress,
    Done,
}

impl Filter {
    pub const ALL: [Filter; 3] = [Filter::All, Filter::InProgress, Filter::Done];

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::InProgress => "In Progress",
            Filter::Done => "Done",
        }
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
    pub done: bool,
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

    pub fn set_done(&mut self, done: bool) {
        if done && !self.done {
            self.completed_at = Some(Instant::now());
        }
        self.done = done;
    }

    pub fn toggle_done(&mut self) {
        self.set_done(!self.done);
    }

    /// Completed recently enough that its checkmark is still drawing in.
    pub fn just_completed(&self) -> bool {
        self.done
            && self
                .completed_at
                .is_some_and(|at| at.elapsed() < CHECK_DURATION)
    }
}

pub fn sample_tasks() -> Vec<Task> {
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
    TEXTS
        .iter()
        .enumerate()
        .map(|(i, text)| Task {
            done: i % 3 == 2,
            ..Task::new(*text)
        })
        .collect()
}
