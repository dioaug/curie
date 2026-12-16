pub struct Command {
    /// One word, typed after its groups' names: `open`, in `project open`.
    pub name: &'static str,
    pub description: &'static str,
    pub args: &'static [Arg],
    /// The heading the list shows it under, among its group's items.
    pub section: Option<&'static str>,
    pub run: Run,
}

/// Commands, and groups of them, under a name typed before theirs. The list
/// shows a group's commands, then its groups: those without a section first,
/// then each section's.
pub struct Group {
    /// One word, as a command's.
    pub name: &'static str,
    pub description: &'static str,
    /// As a command's.
    pub section: Option<&'static str>,
    pub commands: Vec<Command>,
    pub groups: Vec<Group>,
}

/// What a command does, for the workspace to do it: named apart from the
/// command, which can be renamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    OpenProject,
    CompactSidebar,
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
    #[allow(dead_code, reason = "no command takes a number yet")]
    Number,
    Choice(&'static [&'static str]),
}

impl Command {
    pub fn required_args(&self) -> impl Iterator<Item = &Arg> {
        self.args.iter().filter(|arg| !arg.optional)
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

impl Group {
    /// The tree's top, which has no name of its own.
    pub fn root(commands: Vec<Command>, groups: Vec<Group>) -> Self {
        Self {
            name: "",
            description: "",
            section: None,
            commands,
            groups,
        }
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

/// A group's command or group, as the list shows it: by index into the
/// catalog's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Command(usize),
    Group(usize),
}

/// The tree of commands, flattened, so each is found by its full name.
pub struct Catalog {
    commands: Vec<ListedCommand>,
    /// The root first.
    groups: Vec<ListedGroup>,
}

pub struct ListedCommand {
    /// Its groups' names and its own, as typed: `project open`.
    pub path: String,
    /// Into the catalog's groups.
    pub group: usize,
    pub command: Command,
}

pub struct ListedGroup {
    /// As a command's; empty for the root.
    pub path: String,
    pub parent: Option<usize>,
    pub name: &'static str,
    pub description: &'static str,
    pub section: Option<&'static str>,
}

impl Catalog {
    pub const ROOT: usize = 0;

    pub fn new(root: Group) -> Self {
        let mut catalog = Self {
            commands: Vec::new(),
            groups: Vec::new(),
        };
        catalog.add(root, String::new(), None);
        catalog
    }

    fn add(&mut self, group: Group, path: String, parent: Option<usize>) {
        let index = self.groups.len();
        let prefix = if path.is_empty() {
            String::new()
        } else {
            format!("{path} ")
        };
        self.groups.push(ListedGroup {
            path,
            parent,
            name: group.name,
            description: group.description,
            section: group.section,
        });
        for command in group.commands {
            self.commands.push(ListedCommand {
                path: format!("{prefix}{}", command.name),
                group: index,
                command,
            });
        }
        for child in group.groups {
            let path = format!("{prefix}{}", child.name);
            self.add(child, path, Some(index));
        }
    }

    pub fn command(&self, i: usize) -> &Command {
        &self.commands[i].command
    }

    pub fn listed(&self, i: usize) -> &ListedCommand {
        &self.commands[i]
    }

    pub fn group(&self, i: usize) -> &ListedGroup {
        &self.groups[i]
    }

    /// The group whose names `query` starts with, each followed by a space,
    /// and the rest of it, to search that group with.
    pub fn locate<'a>(&self, query: &'a str) -> (usize, &'a str) {
        let mut group = Self::ROOT;
        let mut rest = query.trim_start();
        while let Some(end) = rest.find(char::is_whitespace) {
            let word = &rest[..end];
            let child = (0..self.groups.len()).find(|&i| {
                self.groups[i].parent == Some(group)
                    && self.groups[i].name.eq_ignore_ascii_case(word)
            });
            let Some(child) = child else {
                break;
            };
            group = child;
            rest = rest[end..].trim_start();
        }
        (group, rest)
    }

    pub fn section(&self, item: Item) -> Option<&'static str> {
        match item {
            Item::Command(i) => self.command(i).section,
            Item::Group(i) => self.group(i).section,
        }
    }

    /// `group`'s commands and groups whose names contain `search`, ignoring
    /// case. Those without a section come first, then each section's, in the
    /// order the sections first appear; in each, the commands, then the
    /// groups, in the order they're defined.
    pub fn list(&self, group: usize, search: &str) -> Vec<Item> {
        let search = search.trim().to_lowercase();
        let matches = |name: &str| name.to_lowercase().contains(&search);
        let commands = (0..self.commands.len())
            .filter(|&i| self.commands[i].group == group && matches(self.command(i).name))
            .map(Item::Command);
        let groups = (0..self.groups.len())
            .filter(|&i| self.groups[i].parent == Some(group) && matches(self.groups[i].name))
            .map(Item::Group);
        let items: Vec<Item> = commands.chain(groups).collect();
        let mut sections = vec![None];
        for &item in &items {
            let section = self.section(item);
            if !sections.contains(&section) {
                sections.push(section);
            }
        }
        sections
            .into_iter()
            .flat_map(|section| {
                items
                    .iter()
                    .copied()
                    .filter(move |&item| self.section(item) == section)
            })
            .collect()
    }

    /// Reads a command as it's typed: its full name and a space, then
    /// `Arg::to_text` for any of its arguments, each value running up to the
    /// next argument's name. Text before the first is ignored. With the
    /// values, trimmed, by index into the command's `args`.
    pub fn parse(&self, text: &str) -> Option<(usize, Vec<(usize, String)>)> {
        // The longest name that fits: a group can share a command's name.
        let (command, rest) = self
            .commands
            .iter()
            .enumerate()
            .filter_map(|(i, listed)| {
                let name = text.get(..listed.path.len())?;
                let rest = &text[name.len()..];
                (name.eq_ignore_ascii_case(&listed.path) && rest.starts_with(char::is_whitespace))
                    .then_some((i, rest))
            })
            .max_by_key(|&(i, _)| self.commands[i].path.len())?;
        Some((command, parse_args(self.command(command), rest)))
    }
}

/// Reads `Arg::to_text` for any of `command`'s arguments in `text`, as
/// `Catalog::parse` does after the name.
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

pub fn catalog() -> Catalog {
    Catalog::new(Group::root(
        vec![
            Command {
                name: "dialog",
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
                section: Some("Test"),
                run: Run::TestDialog,
            },
            Command {
                name: "notice",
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
                section: Some("Test"),
                run: Run::TestNotice,
            },
        ],
        vec![
            Group {
                name: "project",
                description: "The project file",
                section: None,
                commands: vec![Command {
                    name: "open",
                    description: "Open a project file, in place of this one",
                    args: &[],
                    section: None,
                    run: Run::OpenProject,
                }],
                groups: Vec::new(),
            },
            Group {
                name: "compactmode",
                description: "Make parts of the interface smaller",
                section: Some("Interface"),
                commands: vec![Command {
                    name: "sidebar",
                    description: "Show only the icons in the sidebar",
                    args: &[Arg {
                        name: "enabled",
                        description: "Whether the titles are hidden",
                        kind: ArgKind::Choice(&["true", "false"]),
                        optional: false,
                    }],
                    section: None,
                    run: Run::CompactSidebar,
                }],
                groups: Vec::new(),
            },
        ],
    ))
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
            section: None,
            run: Run::OpenProject,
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

    fn group(name: &'static str, commands: Vec<Command>, groups: Vec<Group>) -> Group {
        Group {
            name,
            description: "",
            section: None,
            commands,
            groups,
        }
    }

    fn named(name: &'static str) -> Command {
        Command {
            name,
            ..command(&[])
        }
    }

    #[test]
    fn parse_reads_what_to_text_writes() {
        let catalog = Catalog::new(Group::root(vec![new_command()], Vec::new()));
        let parsed = |text| catalog.parse(text);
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
    fn parse_reads_a_command_by_its_groups_names() {
        let catalog = Catalog::new(Group::root(
            vec![named("task")],
            vec![group(
                "task",
                vec![Command {
                    name: "filter",
                    ..command(const { &[arg("status", ArgKind::Text, false)] })
                }],
                Vec::new(),
            )],
        ));
        assert_eq!(catalog.listed(1).path, "task filter");
        let parsed = |text| catalog.parse(text);
        assert_eq!(
            parsed("Task Filter status=done"),
            Some((1, vec![(0, "done".into())]))
        );
        assert_eq!(parsed("task filter "), Some((1, vec![])));
        assert_eq!(parsed("task filte"), Some((0, vec![])));
        assert_eq!(parsed("task filter"), Some((0, vec![])));
        assert_eq!(parsed("taskfilter "), None);
    }

    /// The root has `new` and group `project`, which has `open` and group
    /// `backup`, which has `restore`.
    fn nested() -> Catalog {
        Catalog::new(Group::root(
            vec![named("new")],
            vec![group(
                "project",
                vec![named("open")],
                vec![group("backup", vec![named("restore")], Vec::new())],
            )],
        ))
    }

    #[test]
    fn nested_groups_name_their_commands() {
        let catalog = nested();
        assert_eq!(catalog.listed(2).path, "project backup restore");
        assert_eq!(catalog.group(2).path, "project backup");
        assert_eq!(
            catalog.parse("project backup restore ").map(|(i, _)| i),
            Some(2)
        );
    }

    #[test]
    fn locate_follows_the_groups_typed() {
        let catalog = nested();
        assert_eq!(catalog.locate(""), (Catalog::ROOT, ""));
        assert_eq!(catalog.locate("proj"), (Catalog::ROOT, "proj"));
        assert_eq!(catalog.locate("project"), (Catalog::ROOT, "project"));
        assert_eq!(catalog.locate("Project "), (1, ""));
        assert_eq!(catalog.locate("project  op"), (1, "op"));
        assert_eq!(catalog.locate("project backup re"), (2, "re"));
        // Not a group: searched for as it is.
        assert_eq!(catalog.locate("new x"), (Catalog::ROOT, "new x"));
    }

    #[test]
    fn list_shows_commands_before_groups() {
        let catalog = Catalog::new(Group::root(
            Vec::new(),
            vec![group(
                "project",
                Vec::new(),
                vec![group("a", vec![named("b")], Vec::new())],
            )],
        ));
        assert_eq!(catalog.list(Catalog::ROOT, ""), [Item::Group(1)]);
        let catalog = nested();
        assert_eq!(catalog.list(1, ""), [Item::Command(1), Item::Group(2)]);
        assert_eq!(catalog.list(1, "BACK"), [Item::Group(2)]);
        assert_eq!(
            catalog.list(Catalog::ROOT, "e"),
            [Item::Command(0), Item::Group(1)]
        );
        // Only the group's own: `restore` is further in.
        assert!(catalog.list(Catalog::ROOT, "restore").is_empty());
    }

    #[test]
    fn list_shows_sections_last() {
        let catalog = Catalog::new(Group::root(
            vec![
                Command {
                    section: Some("Test"),
                    ..named("dialog")
                },
                Command {
                    section: Some("Other"),
                    ..named("quit")
                },
                named("new"),
                Command {
                    section: Some("Test"),
                    ..named("notice")
                },
            ],
            vec![
                Group {
                    section: Some("Other"),
                    ..group("view", Vec::new(), Vec::new())
                },
                group("project", Vec::new(), Vec::new()),
                Group {
                    section: Some("Test"),
                    ..group("debug", Vec::new(), Vec::new())
                },
            ],
        ));
        assert_eq!(
            catalog.list(Catalog::ROOT, ""),
            [
                Item::Command(2),
                Item::Group(2),
                Item::Command(0),
                Item::Command(3),
                Item::Group(3),
                Item::Command(1),
                Item::Group(1),
            ]
        );
    }
}
