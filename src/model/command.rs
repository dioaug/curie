pub struct Command {
    /// What it acts on, then what it does, as in `task filter`.
    pub name: &'static str,
    pub description: &'static str,
    pub args: &'static [Arg],
    /// What it belongs to. The list groups commands by it.
    pub group: &'static str,
    pub run: Run,
}

/// What a command does, for the workspace to do it: named apart from the
/// command, which can be renamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    OpenProject,
    NewEntry,
    FilterTasks,
    ClearDone,
    TestDialog,
    TestNotice,
}

pub struct Arg {
    pub name: &'static str,
    pub description: &'static str,
    pub kind: ArgKind,
    pub optional: bool,
}

pub enum ArgKind {
    Text,
    Number,
    Choice(&'static [&'static str]),
}

impl Command {
    pub fn required_args(&self) -> impl Iterator<Item = &Arg> {
        self.args.iter().filter(|arg| !arg.optional)
    }

    /// Where the name's last word, what it does, starts: those before say
    /// what it acts on.
    pub fn verb_start(&self) -> usize {
        self.name.rfind(' ').map_or(0, |space| space + 1)
    }

    pub fn optional_count(&self) -> usize {
        self.args.iter().filter(|arg| arg.optional).count()
    }

    /// The first argument that's missing (required, with no value) or whose
    /// value isn't accepted; `values` pairs an index into `args` with the
    /// value typed for it. An optional argument left empty is just left out.
    pub fn check(&self, values: &[(usize, &str)]) -> Result<(), usize> {
        for (i, arg) in self.args.iter().enumerate() {
            let value = values
                .iter()
                .find(|(index, _)| *index == i)
                .map(|(_, value)| value.trim())
                .unwrap_or("");
            if value.is_empty() {
                if !arg.optional {
                    return Err(i);
                }
            } else if !arg.accepts(value) {
                return Err(i);
            }
        }
        Ok(())
    }

}

impl Arg {
    /// `value` as it's typed after the command's name, as in
    /// `title=Groceries`; none if it's empty.
    pub fn to_text(&self, value: &str) -> Option<String> {
        let value = value.trim();
        (!value.is_empty()).then(|| format!("{}={value}", self.name))
    }

    /// Whether a non-empty `value` will do.
    pub fn accepts(&self, value: &str) -> bool {
        let value = value.trim();
        match self.kind {
            ArgKind::Text => true,
            ArgKind::Number => value.parse::<f64>().is_ok(),
            ArgKind::Choice(choices) => choices.contains(&value),
        }
    }

    /// Its choices that start with `typed`, ignoring case; none unless it's a
    /// choice.
    pub fn choices_matching(&self, typed: &str) -> Vec<&'static str> {
        let ArgKind::Choice(choices) = self.kind else {
            return Vec::new();
        };
        let typed = typed.trim().to_lowercase();
        choices
            .iter()
            .copied()
            .filter(|choice| choice.to_lowercase().starts_with(&typed))
            .collect()
    }
}

/// Indexes of the commands whose names contain `query`, ignoring case, in
/// their order.
pub fn search(commands: &[Command], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    commands
        .iter()
        .enumerate()
        .filter(|(_, command)| command.name.to_lowercase().contains(&query))
        .map(|(i, _)| i)
        .collect()
}

/// Reads a command as it's typed: its name and a space, then
/// `Arg::to_text` for any of its arguments, each value running up to the next
/// argument's name. Text before the first is ignored. With the values,
/// trimmed, by index into the command's `args`.
pub fn parse(commands: &[Command], text: &str) -> Option<(usize, Vec<(usize, String)>)> {
    // The longest name that fits: a name is words, so one may start another.
    let (command, rest) = commands
        .iter()
        .enumerate()
        .filter_map(|(i, command)| {
            let name = text.get(..command.name.len())?;
            let rest = &text[name.len()..];
            (name.eq_ignore_ascii_case(command.name) && rest.starts_with(char::is_whitespace))
                .then_some((i, rest))
        })
        .max_by_key(|&(i, _)| commands[i].name.len())?;
    Some((command, parse_args(&commands[command], rest)))
}

/// Reads `Arg::to_text` for any of `command`'s arguments in `text`, as
/// `parse` does after the name.
pub fn parse_args(command: &Command, rest: &str) -> Vec<(usize, String)> {
    // ASCII only, so its byte offsets are the text's.
    let lower = rest.to_ascii_lowercase();
    // Where each argument's `name=` is, and where its value starts.
    let mut keys: Vec<(usize, usize, usize)> = Vec::new();
    for (index, arg) in command.args.iter().enumerate() {
        let key = format!("{}=", arg.name.to_ascii_lowercase());
        let found = lower.match_indices(&key).map(|(at, _)| at).find(|&at| {
            lower[..at]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace)
        });
        if let Some(at) = found {
            keys.push((at, index, at + key.len()));
        }
    }
    keys.sort();
    keys.iter()
        .enumerate()
        .map(|(i, &(_, index, start))| {
            let end = keys.get(i + 1).map_or(rest.len(), |next| next.0);
            (index, rest[start..end].trim().to_owned())
        })
        .collect()
}

/// Examples to lay the command list out with: only the tests run yet.
pub fn sample_commands() -> Vec<Command> {
    vec![
        Command {
            name: "project open",
            description: "Open a project file, in place of this one",
            args: &[],
            group: "Project",
            run: Run::OpenProject,
        },
        Command {
            name: "sidebar new",
            description: "Add an entry to the sidebar",
            args: &[
                Arg {
                    name: "title",
                    description: "What the sidebar shows",
                    kind: ArgKind::Text,
                    optional: false,
                },
                Arg {
                    name: "icon",
                    description: "An icon's name",
                    kind: ArgKind::Text,
                    optional: true,
                },
                Arg {
                    name: "color",
                    description: "The icon's color",
                    kind: ArgKind::Choice(&["green", "blue", "purple", "yellow", "red"]),
                    optional: true,
                },
            ],
            group: "Workspace",
            run: Run::NewEntry,
        },
        Command {
            name: "task filter",
            description: "Show only some of the tasks",
            args: &[Arg {
                name: "status",
                description: "Which tasks to show",
                kind: ArgKind::Choice(&["all", "in-progress", "done"]),
                optional: false,
            }],
            group: "Tasks",
            run: Run::FilterTasks,
        },
        Command {
            name: "task clear",
            description: "Delete the done tasks",
            args: &[Arg {
                name: "before",
                description: "Only those done at least this many days ago",
                kind: ArgKind::Number,
                optional: true,
            }],
            group: "Tasks",
            run: Run::ClearDone,
        },
        Command {
            name: "dialog test",
            description: "Open a dialog, to try it out",
            args: &[
                Arg {
                    name: "title",
                    description: "What it's headed with",
                    kind: ArgKind::Text,
                    optional: true,
                },
                Arg {
                    name: "content",
                    description: "What it says below the title",
                    kind: ArgKind::Text,
                    optional: true,
                },
            ],
            group: "Developer",
            run: Run::TestDialog,
        },
        Command {
            name: "notice test",
            description: "Show a notice, to try it out",
            args: &[
                Arg {
                    name: "title",
                    description: "What it's headed with",
                    kind: ArgKind::Text,
                    optional: true,
                },
                Arg {
                    name: "kind",
                    description: "An error stays until it's closed",
                    kind: ArgKind::Choice(&["info", "error"]),
                    optional: true,
                },
                Arg {
                    name: "detail",
                    description: "What it says under the title",
                    kind: ArgKind::Text,
                    optional: true,
                },
            ],
            group: "Developer",
            run: Run::TestNotice,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn arg(name: &'static str, kind: ArgKind, optional: bool) -> Arg {
        Arg {
            name,
            description: "",
            kind,
            optional,
        }
    }

    fn command(args: &'static [Arg]) -> Command {
        Command {
            name: "new",
            description: "",
            args,
            group: "",
            run: Run::NewEntry,
        }
    }

    #[test]
    fn args_split_into_required_and_optional() {
        let command = command(
            const {
                &[
                    arg("title", ArgKind::Text, false),
                    arg("icon", ArgKind::Text, true),
                    arg("color", ArgKind::Text, true),
                ]
            },
        );
        let required: Vec<&str> = command.required_args().map(|arg| arg.name).collect();
        assert_eq!(required, ["title"]);
        assert_eq!(command.optional_count(), 2);
    }

    #[test]
    fn accepts_follows_the_kind() {
        assert!(arg("a", ArgKind::Text, false).accepts("anything"));
        assert!(arg("a", ArgKind::Number, false).accepts(" 2.5 "));
        assert!(!arg("a", ArgKind::Number, false).accepts("two"));
        let choice = arg("a", ArgKind::Choice(&["done", "all"]), false);
        assert!(choice.accepts("done"));
        assert!(!choice.accepts("don"));
    }

    #[test]
    fn choices_matching_filters_by_start() {
        let choice = arg("a", ArgKind::Choice(&["done", "all", "Due"]), false);
        assert_eq!(choice.choices_matching("d"), ["done", "Due"]);
        assert_eq!(choice.choices_matching(""), ["done", "all", "Due"]);
    }

    #[test]
    fn check_finds_the_first_missing_or_bad_argument() {
        let command = command(
            const {
                &[
                    arg("title", ArgKind::Text, false),
                    arg("days", ArgKind::Number, true),
                ]
            },
        );
        assert_eq!(command.check(&[]), Err(0));
        assert_eq!(command.check(&[(0, "  ")]), Err(0));
        assert_eq!(command.check(&[(0, "a")]), Ok(()));
        assert_eq!(command.check(&[(0, "a"), (1, "")]), Ok(()));
        assert_eq!(command.check(&[(0, "a"), (1, "x")]), Err(1));
        assert_eq!(command.check(&[(1, "3"), (0, "a")]), Ok(()));
    }

    fn new_command() -> Command {
        command(
            const {
                &[
                    arg("title", ArgKind::Text, false),
                    arg("icon", ArgKind::Text, true),
                    arg("color", ArgKind::Choice(&["green"]), true),
                ]
            },
        )
    }

    #[test]
    fn to_text_names_the_value() {
        let command = new_command();
        assert_eq!(
            command.args[0].to_text(" Weekly groceries "),
            Some("title=Weekly groceries".into())
        );
        assert_eq!(command.args[1].to_text(" "), None);
    }

    #[test]
    fn parse_reads_what_to_text_writes() {
        let commands = [new_command()];
        let parsed = |text| parse(&commands, text);
        assert_eq!(
            parsed("new title=Weekly groceries color=green"),
            Some((0, vec![(0, "Weekly groceries".into()), (2, "green".into())]))
        );
        assert_eq!(
            parsed("NEW color=green  title=a=b "),
            Some((0, vec![(2, "green".into()), (0, "a=b".into())]))
        );
        assert_eq!(parsed("new "), Some((0, vec![])));
        // Only after a space does `title=` start an argument.
        assert_eq!(
            parsed("new icon=subtitle=x"),
            Some((0, vec![(1, "subtitle=x".into())]))
        );
        assert_eq!(parsed("new"), None);
        assert_eq!(parsed("old title=a"), None);
    }

    #[test]
    fn parse_reads_names_of_more_than_one_word() {
        let commands = [
            Command {
                name: "task",
                ..command(&[])
            },
            Command {
                name: "task filter",
                ..command(const { &[arg("status", ArgKind::Text, false)] })
            },
        ];
        let parsed = |text| parse(&commands, text);
        assert_eq!(
            parsed("Task Filter status=done"),
            Some((1, vec![(0, "done".into())]))
        );
        assert_eq!(parsed("task filter "), Some((1, vec![])));
        assert_eq!(parsed("task filte"), Some((0, vec![])));
        assert_eq!(parsed("task filter"), Some((0, vec![])));
        assert_eq!(parsed("taskfilter "), None);
    }

    #[test]
    fn search_ignores_case_and_keeps_order() {
        let commands = [
            Command {
                name: "new",
                ..command(&[])
            },
            Command {
                name: "Rename",
                ..command(&[])
            },
            Command {
                name: "clear",
                ..command(&[])
            },
        ];
        assert_eq!(search(&commands, "nAM"), [1]);
        assert_eq!(search(&commands, "e"), [0, 1, 2]);
        assert_eq!(search(&commands, ""), [0, 1, 2]);
        assert!(search(&commands, "x").is_empty());
    }
}
