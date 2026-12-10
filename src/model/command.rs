pub struct Command {
    pub name: &'static str,
    pub description: &'static str,
    pub args: &'static [Arg],
    /// What it belongs to. The list groups commands by it.
    pub group: &'static str,
}

pub struct Arg {
    pub name: &'static str,
    pub optional: bool,
}

impl Command {
    pub fn required_args(&self) -> impl Iterator<Item = &Arg> {
        self.args.iter().filter(|arg| !arg.optional)
    }

    pub fn optional_count(&self) -> usize {
        self.args.iter().filter(|arg| arg.optional).count()
    }
}

/// Examples to lay the command list out with: none of them run yet.
pub fn sample_commands() -> Vec<Command> {
    const fn arg(name: &'static str) -> Arg {
        Arg {
            name,
            optional: false,
        }
    }
    const fn optional(name: &'static str) -> Arg {
        Arg {
            name,
            optional: true,
        }
    }
    vec![
        Command {
            name: "new",
            description: "Add an entry to the sidebar",
            args: const { &[arg("title"), optional("icon"), optional("color")] },
            group: "Workspace",
        },
        Command {
            name: "filter",
            description: "Show only some of the tasks",
            args: const { &[arg("status")] },
            group: "Tasks",
        },
        Command {
            name: "clear",
            description: "Delete the done tasks",
            args: const { &[optional("before")] },
            group: "Tasks",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_split_into_required_and_optional() {
        let command = Command {
            name: "new",
            description: "",
            args: &[
                Arg {
                    name: "title",
                    optional: false,
                },
                Arg {
                    name: "icon",
                    optional: true,
                },
                Arg {
                    name: "color",
                    optional: true,
                },
            ],
            group: "",
        };
        let required: Vec<&str> = command.required_args().map(|arg| arg.name).collect();
        assert_eq!(required, ["title"]);
        assert_eq!(command.optional_count(), 2);
    }
}
