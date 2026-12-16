use gpui::{
    AnyElement, App, Bounds, ClipboardItem, Context, DismissEvent, DispatchPhase, Div, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollHandle,
    SharedString, Subscription, Window, actions, canvas, div, prelude::*, px, rgb, rgba,
};

use super::command_list::{
    arg_item, choice_item, command_item, group_item, info_item, list_box, primary, section_header,
};
use crate::components::text_input::{
    Edited, Submit, TextInput, next_boundary, next_word_end, previous_boundary,
    previous_word_start,
};
use crate::layout::footer::COMMAND_HEIGHT;
use crate::model::command::{Arg, Catalog, Item, Run, parse_args};
use crate::theme::BORDER_WIDTH;
use crate::theme::colors::{ACCENT, DANGER, surface, text};

actions!(
    command_palette,
    [
        /// Highlights the list's item below, or the one above.
        SelectBelow,
        SelectAbove,
        /// Takes the list's highlighted item, or goes to the next field.
        NextField,
        PrevField,
        /// Backspace: in an empty field, removes it.
        Back,
        /// Left and Right: at a field's end, on into the next one.
        MoveLeft,
        MoveRight,
        /// Selects the whole command, to copy it as text.
        SelectAll,
        /// Copies or cuts a selection across fields, as text.
        CopyAll,
        CutAll,
        /// Shift with Left or Right, Ctrl too for a word, Home or End: from a
        /// field's edge, on into the next, as if the command were one line.
        ExtendLeft,
        ExtendRight,
        ExtendWordLeft,
        ExtendWordRight,
        ExtendHome,
        ExtendEnd,
        /// The keys a field would take, for a selection across fields: the
        /// palette has the keys then.
        MoveHome,
        MoveEnd,
        MoveWordLeft,
        MoveWordRight,
        DeleteSelection,
        PasteOver,
        Confirm,
    ]
);

/// The most it grows, up over the view, before its list scrolls.
const MAX_HEIGHT: Pixels = px(530.);
/// Left clear above it in a short window, and below it in the footer.
const WINDOW_MARGIN: Pixels = px(64.);

/// Command mode's input, in the footer, and the list above it, like Discord's
/// slash commands. The input's text starts with `:`, as in Vim; erasing that emits
/// `DismissEvent`. The rest searches the commands. Picking one puts a field for
/// each argument it needs in the input, and a count of the optional ones;
/// past the fields, the list offers the rest. A selection can run from one
/// field into the next, as on one line; it copies as the command is typed,
/// so pasting that picks the command and fills its fields.
pub struct CommandPalette {
    focus_handle: FocusHandle,
    commands: Catalog,
    /// The search, after the names of the groups it's in; once a command is
    /// picked, its full name.
    query: Entity<TextInput>,
    picked: Option<usize>,
    fields: Vec<Field>,
    /// After the fields: what's typed there searches the optional arguments.
    tail: Entity<TextInput>,
    /// A selection across inputs. Only while it spans more than one, and
    /// then the palette itself has the keys; within one, the input keeps it.
    span: Option<Span>,
    /// A drag from one of the inputs, while the button is down.
    drag: Option<Drag>,
    /// Where the selection began before a click, for Shift and a click.
    before_click: Option<Caret>,
    /// The field whose box was clicked, for the input box's listener, which
    /// runs after the box's.
    clicked_field: Option<usize>,
    /// Among the list's items that can be picked, from the bottom up.
    selected: usize,
    list_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

/// An argument of the picked command, and its value.
struct Field {
    /// Into the command's `args`.
    index: usize,
    arg: &'static Arg,
    input: Entity<TextInput>,
    _subscriptions: [Subscription; 2],
}

/// Enter, with every argument the command needs, and each accepted.
pub struct RunCommand {
    pub run: Run,
    /// Each argument's name and value; those left empty aren't here.
    pub values: Vec<(&'static str, SharedString)>,
}

impl RunCommand {
    /// The argument `name`'s value, if one was given.
    pub fn value(&self, name: &str) -> Option<SharedString> {
        self.values
            .iter()
            .find(|(arg, _)| *arg == name)
            .map(|(_, value)| value.clone())
    }
}

impl EventEmitter<RunCommand> for CommandPalette {}
/// The `:` was erased.
impl EventEmitter<DismissEvent> for CommandPalette {}

/// Which input has the keys; ordered as they're shown.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Position {
    Search,
    /// The picked command's name.
    Name,
    Field(usize),
    Tail,
}

/// A place in one of the inputs: a byte offset into its text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Caret {
    position: Position,
    offset: usize,
}

/// A selection: where it began, and where it was moved to.
#[derive(Clone, Copy)]
struct Span {
    anchor: Caret,
    head: Caret,
}

impl Span {
    fn ordered(self) -> (Caret, Caret) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }
}

#[derive(Clone, Copy)]
struct Drag {
    anchor: Caret,
    /// Once it has left the input it began in, the palette selects, not
    /// that input.
    taken: bool,
}

/// How far a key moves the cursor.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Char,
    Word,
    /// Home or End.
    Edge,
}

/// Where `step` from `offset` goes in `text`.
fn step_in(text: &str, offset: usize, step: Step, forward: bool) -> usize {
    match (step, forward) {
        (Step::Char, false) => previous_boundary(text, offset),
        (Step::Char, true) => next_boundary(text, offset),
        (Step::Word, false) => previous_word_start(text, offset),
        (Step::Word, true) => next_word_end(text, offset),
        (Step::Edge, false) => 0,
        (Step::Edge, true) => text.len(),
    }
}

#[derive(Clone, Copy)]
enum Row {
    Header(&'static str),
    /// Over rows without a header, below a group with one.
    Gap,
    /// Into `commands`.
    Command(usize),
    Group(usize),
    Choice(&'static str),
    /// A missing argument to add, and where it is in the command's `args`.
    Option(usize, &'static Arg),
    Info(&'static Arg),
}

impl Row {
    fn can_pick(self) -> bool {
        matches!(
            self,
            Row::Command(_) | Row::Group(_) | Row::Choice(_) | Row::Option(..)
        )
    }
}

/// The other way up, for a list that starts at the input, below it: the first
/// row is the last. A header stays above its rows; those without one, which
/// come first, get a gap above them, not to look like part of the next group.
fn bottom_up(rows: Vec<Row>) -> Vec<Row> {
    let mut flipped = Vec::with_capacity(rows.len());
    let mut header = None;
    for row in rows {
        if matches!(row, Row::Header(_)) {
            let above = header.replace(row);
            flipped.extend(above.or((!flipped.is_empty()).then_some(Row::Gap)));
        } else {
            flipped.push(row);
        }
    }
    flipped.extend(header);
    flipped.reverse();
    flipped
}

impl CommandPalette {
    pub fn new(commands: Catalog, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextInput::new("", cx).plain());
        let tail = cx.new(|cx| TextInput::new("", cx).plain().fit_width());
        let _subscriptions = vec![
            cx.subscribe_in(&query, window, |this, _, _: &Submit, window, cx| {
                this.enter(window, cx)
            }),
            cx.subscribe_in(&query, window, |this, _, _: &Edited, window, cx| {
                this.query_edited(window, cx)
            }),
            cx.subscribe_in(&tail, window, |this, _, _: &Submit, window, cx| {
                this.enter(window, cx)
            }),
            cx.subscribe_in(&tail, window, |this, _, _: &Edited, window, cx| {
                this.tail_edited(window, cx)
            }),
        ];
        Self {
            focus_handle: cx.focus_handle(),
            commands,
            query,
            picked: None,
            fields: Vec::new(),
            tail,
            span: None,
            drag: None,
            before_click: None,
            clicked_field: None,
            selected: 0,
            list_scroll: ScrollHandle::new(),
            _subscriptions,
        }
    }

    /// Back to just the `:`, which takes the keys.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.query.update(cx, |query, cx| query.set_text(":", cx));
        self.unpick(cx);
        self.focus(Position::Search, window, cx);
    }

    /// Back to searching, with the query as it is.
    fn unpick(&mut self, cx: &mut Context<Self>) {
        self.set_picked(None, cx);
        self.fields.clear();
        self.tail.update(cx, |tail, cx| tail.clear(cx));
        self.span = None;
        self.drag = None;
    }

    /// The name is shown as a word among the fields once picked, rather
    /// than filling the line; its groups' names fainter than its own.
    fn set_picked(&mut self, picked: Option<usize>, cx: &mut Context<Self>) {
        self.picked = picked;
        // After the `:`.
        let faded = picked.map(|command| {
            let path = &self.commands.listed(command).path;
            1..1 + path.rfind(' ').map_or(0, |space| space + 1)
        });
        self.query.update(cx, |query, cx| {
            query.set_fit_width(picked.is_some(), cx);
            query.set_faded(faded, cx);
        });
    }

    /// Picks `command`, with `values` (by index into its `args`) in its
    /// fields; the keys go to the first one it needs that's empty.
    fn pick(
        &mut self,
        command: usize,
        values: Vec<(usize, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.unpick(cx);
        self.set_picked(Some(command), cx);
        let args = self.commands.command(command).args;
        let given = |index: usize| {
            values
                .iter()
                .find(|(i, _)| *i == index)
                .map(|(_, value)| value.clone())
        };
        for (index, arg) in args.iter().enumerate() {
            let value = given(index);
            if !arg.optional || value.is_some() {
                let field = Field::new(index, arg, window, cx);
                if let Some(value) = value {
                    field
                        .input
                        .update(cx, |input, cx| input.set_text(value, cx));
                }
                self.fields.push(field);
            }
        }
        // Required first, as the list shows them; then the optional ones
        // given, in the order of `args`.
        self.fields.sort_by_key(|field| field.arg.optional);
        let name = format!(":{}", self.commands.listed(command).path);
        self.query.update(cx, |query, cx| query.set_text(name, cx));
        let empty = self
            .fields
            .iter()
            .position(|field| !field.arg.optional && field.input.read(cx).text().trim().is_empty());
        self.focus(empty.map_or(Position::Tail, Position::Field), window, cx);
    }

    /// A field for one of the `missing` arguments, which takes the keys.
    fn add_field(
        &mut self,
        index: usize,
        arg: &'static Arg,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.insert_field(index, arg, window, cx);
        self.tail.update(cx, |tail, cx| tail.clear(cx));
        self.focus(Position::Field(at), window, cx);
    }

    /// After the fields already there, but a required one before the
    /// optional ones; returns where.
    fn insert_field(
        &mut self,
        index: usize,
        arg: &'static Arg,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        let at = if arg.optional {
            self.fields.len()
        } else {
            self.fields
                .iter()
                .position(|field| field.arg.optional)
                .unwrap_or(self.fields.len())
        };
        self.fields.insert(at, Field::new(index, arg, window, cx));
        at
    }

    /// `name=` typed past the fields, or pasted there with values: each
    /// argument named gets its field, with its value, and the last named
    /// takes the keys.
    fn fill_fields(
        &mut self,
        values: Vec<(usize, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(command) = self.picked else {
            return;
        };
        let Some(&(last, _)) = values.last() else {
            return;
        };
        for (index, value) in values {
            let i = match self.fields.iter().position(|field| field.index == index) {
                Some(i) => i,
                None => {
                    let arg = &self.commands.command(command).args[index];
                    self.insert_field(index, arg, window, cx)
                }
            };
            // Just `name=` for a field already there keeps its value.
            if !value.is_empty() {
                self.fields[i]
                    .input
                    .update(cx, |input, cx| input.set_text(value, cx));
            }
        }
        self.tail.update(cx, |tail, cx| tail.clear(cx));
        if let Some(i) = self.fields.iter().position(|field| field.index == last) {
            self.focus(Position::Field(i), window, cx);
        }
    }

    /// Gives `position` the keys, with the cursor at the end of its text.
    fn focus(&mut self, position: Position, window: &mut Window, cx: &mut Context<Self>) {
        self.end_span(cx);
        let input = self.input(position).clone();
        window.focus(&input.focus_handle(cx));
        input.update(cx, |input, cx| input.move_to(input.text().len(), cx));
        self.reset_selection(cx);
    }

    /// As `focus`, with the cursor at the start.
    fn focus_start(&mut self, position: Position, window: &mut Window, cx: &mut Context<Self>) {
        self.focus(position, window, cx);
        self.input(position)
            .update(cx, |input, cx| input.move_to(0, cx));
    }

    fn focus_caret(&mut self, caret: Caret, window: &mut Window, cx: &mut Context<Self>) {
        self.focus(caret.position, window, cx);
        self.input(caret.position)
            .update(cx, |input, cx| input.move_to(caret.offset, cx));
    }

    fn input(&self, position: Position) -> &Entity<TextInput> {
        match position {
            Position::Search | Position::Name => &self.query,
            Position::Field(i) => &self.fields[i].input,
            Position::Tail => &self.tail,
        }
    }

    fn inputs(&self) -> impl Iterator<Item = &Entity<TextInput>> {
        std::iter::once(&self.query)
            .chain(self.fields.iter().map(|field| &field.input))
            .chain(std::iter::once(&self.tail))
    }

    /// Each input's position, in order.
    fn positions(&self) -> Vec<Position> {
        if self.picked.is_none() {
            return vec![Position::Search];
        }
        let mut positions = vec![Position::Name];
        positions.extend((0..self.fields.len()).map(Position::Field));
        positions.push(Position::Tail);
        positions
    }

    /// Read from the focus rather than kept, so a click on a field can't
    /// leave it out of step. With a selection across inputs, where it was
    /// moved to.
    fn position(&self, window: &Window, cx: &App) -> Position {
        if self.picked.is_none() {
            return Position::Search;
        }
        if let Some(span) = self.span {
            return span.head.position;
        }
        if self.query.focus_handle(cx).is_focused(window) {
            return Position::Name;
        }
        self.fields
            .iter()
            .position(|field| field.input.focus_handle(cx).is_focused(window))
            .map_or(Position::Tail, Position::Field)
    }

    /// The field after field `i`, or the first, or past the last.
    fn after_field(&self, i: Option<usize>) -> Position {
        let next = i.map_or(0, |i| i + 1);
        if next < self.fields.len() {
            Position::Field(next)
        } else {
            Position::Tail
        }
    }

    fn before(&self, position: Position) -> Option<Position> {
        match position {
            Position::Search | Position::Name => None,
            Position::Field(0) => Some(Position::Name),
            Position::Field(i) => Some(Position::Field(i - 1)),
            Position::Tail => Some(
                self.fields
                    .len()
                    .checked_sub(1)
                    .map_or(Position::Name, Position::Field),
            ),
        }
    }

    fn after(&self, position: Position) -> Option<Position> {
        match position {
            Position::Search | Position::Tail => None,
            Position::Name => Some(self.after_field(None)),
            Position::Field(i) => Some(self.after_field(Some(i))),
        }
    }

    fn reset_selection(&mut self, cx: &mut Context<Self>) {
        self.selected = 0;
        self.list_scroll.scroll_to_bottom();
        cx.notify();
    }

    fn query_edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.query.read(cx).text().clone();
        let Some(query) = query.strip_prefix(':') else {
            cx.emit(DismissEvent);
            return;
        };
        // A space after a command's name picks it, as in Discord; so does
        // pasting one with its arguments, as copied (its `:` too, maybe).
        let parsed = self
            .commands
            .parse(query.strip_prefix(':').unwrap_or(query));
        if let Some(picked) = self.picked {
            // A space after the picked name keeps what's typed, and brings
            // back any required field that was removed.
            if let Some((command, values)) = &parsed
                && *command == picked
                && values.is_empty()
            {
                let values = self
                    .values(cx)
                    .into_iter()
                    .map(|(index, value)| (index, value.to_string()))
                    .collect();
                self.pick(picked, values, window, cx);
                return;
            }
            // Any other change to the name is searching again.
            self.unpick(cx);
        }
        match parsed {
            Some((command, values)) => self.pick(command, values, window, cx),
            None => self.reset_selection(cx),
        }
    }

    fn tail_edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.tail.read(cx).text().clone();
        if let Some(command) = self.picked {
            let values = parse_args(self.commands.command(command), &typed);
            if !values.is_empty() {
                self.fill_fields(values, window, cx);
                return;
            }
        }
        if let Some(name) = typed.strip_suffix(' ')
            && let Some((index, arg)) = self
                .missing()
                .into_iter()
                .find(|(_, arg)| arg.name.eq_ignore_ascii_case(name.trim()))
        {
            self.add_field(index, arg, window, cx);
            return;
        }
        self.reset_selection(cx);
    }

    /// The picked command's arguments without a field: the optional ones
    /// not added yet, and any required one whose field was removed.
    fn missing(&self) -> Vec<(usize, &'static Arg)> {
        let Some(command) = self.picked else {
            return Vec::new();
        };
        self.commands
            .command(command)
            .args
            .iter()
            .enumerate()
            .filter(|&(index, _)| !self.fields.iter().any(|field| field.index == index))
            .collect()
    }

    /// Each field's value, by index into the command's `args`.
    fn values(&self, cx: &App) -> Vec<(usize, SharedString)> {
        self.fields
            .iter()
            .map(|field| (field.index, field.input.read(cx).text().clone()))
            .collect()
    }

    /// As they're shown, from the top.
    fn rows(&self, position: Position, cx: &App) -> Vec<Row> {
        let mut rows = Vec::new();
        match position {
            Position::Search => {
                let query = self.query.read(cx).text();
                let query = query.strip_prefix(':').unwrap_or(query);
                let (group, search) = self.commands.locate(query);
                let mut section = None;
                for item in self.commands.list(group, search) {
                    // Those without a section come first, so need no header.
                    let item_section = self.commands.section(item);
                    if item_section != section {
                        section = item_section;
                        rows.extend(section.map(Row::Header));
                    }
                    rows.push(match item {
                        Item::Command(i) => Row::Command(i),
                        Item::Group(i) => Row::Group(i),
                    });
                }
            }
            Position::Name => {
                if let Some(command) = self.picked {
                    rows.extend(self.commands.command(command).section.map(Row::Header));
                    rows.push(Row::Command(command));
                }
            }
            Position::Field(i) => {
                let field = &self.fields[i];
                let choices = field.arg.choices_matching(field.input.read(cx).text());
                if choices.is_empty() {
                    rows.push(Row::Info(field.arg));
                } else {
                    rows.push(Row::Header(field.arg.name));
                    rows.extend(choices.into_iter().map(Row::Choice));
                }
            }
            Position::Tail => {
                let typed = self.tail.read(cx).text().trim().to_lowercase();
                let missing: Vec<(usize, &'static Arg)> = self
                    .missing()
                    .into_iter()
                    .filter(|(_, arg)| arg.name.to_lowercase().starts_with(&typed))
                    .collect();
                for (optional, header) in
                    [(false, "Required arguments"), (true, "Optional arguments")]
                {
                    let group: Vec<Row> = missing
                        .iter()
                        .filter(|(_, arg)| arg.optional == optional)
                        .map(|&(index, arg)| Row::Option(index, arg))
                        .collect();
                    if !group.is_empty() {
                        rows.push(Row::Header(header));
                        rows.extend(group);
                    }
                }
            }
        }
        bottom_up(rows)
    }

    /// The highlighted row, and where it is among `rows`.
    fn highlighted(&self, rows: &[Row]) -> Option<(usize, Row)> {
        let count = rows.iter().filter(|row| row.can_pick()).count();
        rows.iter()
            .copied()
            .enumerate()
            .filter(|(_, row)| row.can_pick())
            .rev()
            .nth(self.selected.min(count.checked_sub(1)?))
    }

    fn move_selection(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows(self.position(window, cx), cx);
        let count = rows.iter().filter(|row| row.can_pick()).count();
        if count == 0 {
            return;
        }
        let from = self.selected.min(count - 1);
        self.selected = if down {
            (from + count - 1) % count
        } else {
            (from + 1) % count
        };
        if let Some((row, _)) = self.highlighted(&rows) {
            // Going up, the group's header comes into view too.
            let header_above = row > 0 && matches!(rows[row - 1], Row::Header(_));
            let target = if self.selected > from && header_above {
                row - 1
            } else {
                row
            };
            self.list_scroll.scroll_to_item(target);
        }
        cx.notify();
    }

    /// A command row clicked or taken: picking the one already picked
    /// keeps its fields.
    fn take_command(&mut self, command: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.picked == Some(command) {
            self.focus(self.after_field(None), window, cx);
        } else {
            self.pick(command, Vec::new(), window, cx);
        }
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.position(window, cx);
        let highlighted = self
            .highlighted(&self.rows(position, cx))
            .map(|(_, row)| row);
        match (position, highlighted) {
            (Position::Search, Some(Row::Command(command))) => {
                self.pick(command, Vec::new(), window, cx);
                if self.commands.command(command).args.is_empty() {
                    self.run(window, cx);
                }
            }
            (Position::Search, Some(Row::Group(group))) => self.enter_group(group, window, cx),
            (Position::Search, _) => {}
            (Position::Field(i), Some(Row::Choice(choice)))
                if !self.fields[i]
                    .arg
                    .accepts(self.fields[i].input.read(cx).text()) =>
            {
                self.take_choice(i, choice, window, cx)
            }
            (Position::Tail, Some(Row::Option(index, arg)))
                if !self.tail.read(cx).text().trim().is_empty() =>
            {
                self.add_field(index, arg, window, cx)
            }
            _ => self.run(window, cx),
        }
    }

    /// Emits `RunCommand`; or, if an argument is missing or not accepted,
    /// gives its field the keys.
    fn run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = self.picked else {
            return;
        };
        let command = self.commands.command(command);
        let values = self.values(cx);
        let typed: Vec<(usize, &str)> = values
            .iter()
            .map(|(index, value)| (*index, value.as_ref()))
            .collect();
        match command.check(&typed) {
            Ok(()) => {
                let values = values
                    .iter()
                    .filter(|(_, value)| !value.trim().is_empty())
                    .map(|(index, value)| {
                        (command.args[*index].name, value.trim().to_owned().into())
                    })
                    .collect();
                cx.emit(RunCommand {
                    run: command.run,
                    values,
                });
            }
            Err(index) => match self.fields.iter().position(|field| field.index == index) {
                Some(i) => self.focus(Position::Field(i), window, cx),
                // A required one whose field was removed.
                None => self.add_field(index, &command.args[index], window, cx),
            },
        }
    }

    /// Lists `group`'s items, as typing its name and a space would.
    fn enter_group(&mut self, group: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = format!(":{} ", self.commands.group(group).path);
        self.query.update(cx, |query, cx| query.set_text(text, cx));
        self.focus(Position::Search, window, cx);
    }

    /// Fills field `i` with `choice` and goes on to the next.
    fn take_choice(
        &mut self,
        i: usize,
        choice: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.fields[i]
            .input
            .update(cx, |input, cx| input.set_text(choice, cx));
        self.focus(self.after_field(Some(i)), window, cx);
    }

    fn next_field(&mut self, _: &NextField, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.position(window, cx);
        let highlighted = self
            .highlighted(&self.rows(position, cx))
            .map(|(_, row)| row);
        match (position, highlighted) {
            (Position::Search, Some(Row::Command(command))) => {
                self.pick(command, Vec::new(), window, cx)
            }
            (Position::Search, Some(Row::Group(group))) => self.enter_group(group, window, cx),
            (Position::Name, _) => self.focus(self.after_field(None), window, cx),
            (Position::Field(i), Some(Row::Choice(choice))) => {
                self.take_choice(i, choice, window, cx)
            }
            (Position::Field(i), _) => self.focus(self.after_field(Some(i)), window, cx),
            (Position::Tail, Some(Row::Option(index, arg))) => {
                self.add_field(index, arg, window, cx)
            }
            _ => {}
        }
    }

    fn prev_field(&mut self, _: &PrevField, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(before) = self.before(self.position(window, cx)) {
            self.focus(before, window, cx);
        }
    }

    fn move_left(&mut self, _: &MoveLeft, window: &mut Window, cx: &mut Context<Self>) {
        if self.span.is_some() {
            self.collapse(None, false, window, cx);
            return;
        }
        let position = self.position(window, cx);
        let at_start = self.input(position).read(cx).selected_range() == (0..0);
        match self.before(position) {
            Some(before) if at_start => self.focus(before, window, cx),
            _ => cx.propagate(),
        }
    }

    fn move_right(&mut self, _: &MoveRight, window: &mut Window, cx: &mut Context<Self>) {
        if self.span.is_some() {
            self.collapse(None, true, window, cx);
            return;
        }
        let position = self.position(window, cx);
        let input = self.input(position).read(cx);
        let end = input.text().len();
        let at_end = input.selected_range() == (end..end);
        match self.after(position) {
            Some(after) if at_end => self.focus_start(after, window, cx),
            _ => cx.propagate(),
        }
    }

    /// Backspace, but in an empty field: it's removed, and the keys go out
    /// past the fields, as before it was added. Past the fields, they go
    /// back into the last one, or the command's name.
    fn back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.position(window, cx);
        if matches!(position, Position::Search | Position::Name)
            || !self.input(position).read(cx).text().is_empty()
        {
            cx.propagate();
            return;
        }
        match position {
            Position::Field(i) => {
                self.fields.remove(i);
                self.focus(Position::Tail, window, cx);
            }
            _ => {
                if let Some(before) = self.before(position) {
                    self.focus(before, window, cx);
                }
            }
        }
    }

    /// Only once a command is picked: before, it's all one text anyway.
    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        if self.picked.is_none() {
            cx.propagate();
            return;
        }
        let end = self.tail.read(cx).text().len();
        self.select(
            Caret {
                position: Position::Name,
                offset: 0,
            },
            Caret {
                position: Position::Tail,
                offset: end,
            },
            window,
            cx,
        );
    }

    /// The selection's ends: those across inputs, or the focused input's.
    fn ends(&self, window: &Window, cx: &App) -> Span {
        if let Some(span) = self.span {
            return span;
        }
        let position = self.position(window, cx);
        let input = self.input(position).read(cx);
        Span {
            anchor: Caret {
                position,
                offset: input.selection_anchor(),
            },
            head: Caret {
                position,
                offset: input.cursor_offset(),
            },
        }
    }

    /// Selects from `anchor` to `head`. Across inputs, each shows its part,
    /// and the palette takes the keys, for none of them has the selection.
    fn select(&mut self, anchor: Caret, head: Caret, window: &mut Window, cx: &mut Context<Self>) {
        if anchor.position == head.position {
            self.end_span(cx);
            let input = self.input(head.position).clone();
            window.focus(&input.focus_handle(cx));
            input.update(cx, |input, cx| input.select(anchor.offset, head.offset, cx));
            cx.notify();
            return;
        }
        let span = Span { anchor, head };
        let (start, end) = span.ordered();
        self.span = Some(span);
        window.focus(&self.focus_handle);
        for position in self.positions() {
            self.input(position).clone().update(cx, |input, cx| {
                let len = input.text().len();
                if position < start.position || position > end.position {
                    input.move_to(len, cx);
                    return;
                }
                let from = if position == start.position { start.offset } else { 0 };
                let to = if position == end.position { end.offset } else { len };
                input.select(from, to, cx);
            });
        }
        cx.notify();
    }

    /// Leaves each input with just its cursor; the keys stay where they are.
    fn end_span(&mut self, cx: &mut Context<Self>) {
        if self.span.take().is_none() {
            return;
        }
        let inputs: Vec<Entity<TextInput>> = self.inputs().cloned().collect();
        for input in inputs {
            input.update(cx, |input, cx| {
                let head = input.cursor_offset();
                input.move_to(head, cx)
            });
        }
        cx.notify();
    }

    /// Moves the selection's head by `step`. From an input's edge, it goes
    /// on into the next, as a cursor does with Left and Right.
    fn extend(&mut self, step: Step, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Span { anchor, head } = self.ends(window, cx);
        let head = self.step_within(head, step, forward, cx).or_else(|| {
            self.neighbor(head.position, forward, cx)
                .map(|next| self.step_into(next, step, forward, cx))
        });
        if let Some(head) = head {
            self.select(anchor, head, window, cx);
        }
    }

    /// Ctrl with Left or Right: from an input's edge, on into the next.
    fn move_word(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.span.is_some() {
            self.collapse(Some(Step::Word), forward, window, cx);
            return;
        }
        let head = self.ends(window, cx).head;
        if self.step_within(head, Step::Word, forward, cx).is_some() {
            cx.propagate();
            return;
        }
        match self.adjacent(head.position, forward) {
            Some(next) => {
                let caret = self.step_into(next, Step::Word, forward, cx);
                self.focus_caret(caret, window, cx);
            }
            None => cx.propagate(),
        }
    }

    /// Where `step` from `caret` goes in its own input; none from its edge.
    fn step_within(&self, caret: Caret, step: Step, forward: bool, cx: &App) -> Option<Caret> {
        let text = self.input(caret.position).read(cx).text();
        let edge = if forward { text.len() } else { 0 };
        (caret.offset != edge).then(|| Caret {
            offset: step_in(text, caret.offset, step, forward),
            ..caret
        })
    }

    /// Where `step` goes on into `next` from the input before it. Into it is
    /// a step by itself, as if the gap between them were a character; a word
    /// or the edge goes on through it.
    fn step_into(&self, next: Position, step: Step, forward: bool, cx: &App) -> Caret {
        let text = self.input(next).read(cx).text();
        let from = if forward { 0 } else { text.len() };
        let offset = if step == Step::Char {
            from
        } else {
            step_in(text, from, step, forward)
        };
        Caret {
            position: next,
            offset,
        }
    }

    fn adjacent(&self, position: Position, forward: bool) -> Option<Position> {
        if forward {
            self.after(position)
        } else {
            self.before(position)
        }
    }

    /// The input a selection goes on into. Past the fields only when
    /// something's typed there: else there's nothing to see selected.
    fn neighbor(&self, position: Position, forward: bool, cx: &App) -> Option<Position> {
        let next = self.adjacent(position, forward)?;
        (next != Position::Tail || !self.tail.read(cx).text().is_empty()).then_some(next)
    }

    /// A key that moves the cursor, with a selection across inputs: Left or
    /// Right goes to its start or end; the others, from where it was moved to.
    fn collapse(&mut self, step: Option<Step>, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(span) = self.span else {
            cx.propagate();
            return;
        };
        let (start, end) = span.ordered();
        let caret = match step {
            None if forward => end,
            None => start,
            Some(step) => self
                .step_within(span.head, step, forward, cx)
                .or_else(|| {
                    let next = self.adjacent(span.head.position, forward);
                    next.filter(|_| step == Step::Word)
                        .map(|next| self.step_into(next, step, forward, cx))
                })
                .unwrap_or(span.head),
        };
        self.focus_caret(caret, window, cx);
    }

    /// Erases a selection across inputs. The inputs at its ends keep what's
    /// outside it; the fields between are removed, but a required one stays,
    /// emptied. The keys go to where it began.
    fn delete_span(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(span) = self.span else {
            return;
        };
        let (mut start, end) = span.ordered();
        // Begun at an input's end, what's typed over it goes in the next:
        // into the first field, say, rather than onto the command's name.
        if start.offset == self.input(start.position).read(cx).text().len()
            && let Some(next) = self.after(start.position)
        {
            start = Caret {
                position: next,
                offset: 0,
            };
        }
        let name = self.query.read(cx).text().clone();
        if start.position == Position::Name && start.offset < name.len() {
            // Part of the name gone, the rest is text to search with, as if
            // typed. The `:` stays: without it, the palette closes.
            let kept = start.offset.max(1);
            let text = format!("{}{}", &name[..kept], self.text_after(end, cx));
            self.unpick(cx);
            self.query.update(cx, |query, cx| query.set_text(text, cx));
            self.query_edited(window, cx);
            if self.picked.is_none() {
                let caret = Caret {
                    position: Position::Search,
                    offset: kept,
                };
                self.focus_caret(caret, window, cx);
            }
            return;
        }
        self.end_span(cx);
        let start_input = self.input(start.position).clone();
        let end_input = self.input(end.position).clone();
        let before = start_input.read(cx).text()[..start.offset].to_owned();
        let after = end_input.read(cx).text()[end.offset..].to_owned();
        if start.position == end.position {
            start_input.update(cx, |input, cx| input.set_text(before + &after, cx));
        } else {
            if start.position != Position::Name {
                start_input.update(cx, |input, cx| input.set_text(before, cx));
            }
            end_input.update(cx, |input, cx| input.set_text(after, cx));
        }
        // From the last, so the indexes of those before stay right.
        for position in self.positions().into_iter().rev() {
            if let Position::Field(i) = position
                && start.position < position
                && position < end.position
            {
                if self.fields[i].arg.optional {
                    self.fields.remove(i);
                } else {
                    self.fields[i].input.update(cx, |input, cx| input.clear(cx));
                }
            }
        }
        self.focus_caret(start, window, cx);
    }

    /// What follows `end`, as it's typed: the rest of its input, each field
    /// after it as `name=value`, and what's typed past them.
    fn text_after(&self, end: Caret, cx: &App) -> String {
        let mut text = self.input(end.position).read(cx).text()[end.offset..].to_owned();
        for position in self.positions() {
            if position <= end.position {
                continue;
            }
            let value = self.input(position).read(cx).text().trim();
            let part = match position {
                Position::Field(i) => self.fields[i].arg.to_text(value),
                _ => (!value.is_empty()).then(|| value.to_owned()),
            };
            if let Some(part) = part {
                text.push(' ');
                text.push_str(&part);
            }
        }
        text
    }

    /// A selection across inputs as it's typed: a field whose name is
    /// selected too comes as `Arg::to_text` writes it.
    fn span_text(&self, cx: &App) -> Option<String> {
        let (start, end) = self.span?.ordered();
        let parts: Vec<String> = self
            .positions()
            .into_iter()
            .filter(|&position| start.position <= position && position <= end.position)
            .filter_map(|position| {
                let text = self.input(position).read(cx).text();
                let from = if position == start.position { start.offset } else { 0 };
                let to = if position == end.position { end.offset } else { text.len() };
                let value = text[from..to].trim();
                match position {
                    Position::Field(i) if position != start.position => {
                        self.fields[i].arg.to_text(value)
                    }
                    _ => (!value.is_empty()).then(|| value.to_owned()),
                }
            })
            .collect();
        Some(parts.join(" "))
    }

    /// Typing or pasting over a selection across inputs: it's erased, and
    /// the text goes where it began.
    fn replace_span(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_span(window, cx);
        let input = self.input(self.position(window, cx)).clone();
        input.update(cx, |input, cx| input.replace_text_in_range(None, text, window, cx));
    }

    /// Whether field `i`'s name is selected: the selection began before it.
    fn name_selected(&self, i: usize) -> bool {
        self.span.is_some_and(|span| {
            let (start, end) = span.ordered();
            start.position < Position::Field(i) && Position::Field(i) <= end.position
        })
    }

    fn copy_all(&mut self, _: &CopyAll, _: &mut Window, cx: &mut Context<Self>) {
        match self.span_text(cx) {
            Some(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            None => cx.propagate(),
        }
    }

    fn cut_all(&mut self, _: &CutAll, window: &mut Window, cx: &mut Context<Self>) {
        match self.span_text(cx) {
            Some(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.delete_span(window, cx);
            }
            None => cx.propagate(),
        }
    }

    fn paste_over(&mut self, _: &PasteOver, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        match text {
            Some(text) if self.span.is_some() => {
                self.replace_span(&text.replace('\n', " "), window, cx)
            }
            _ => cx.propagate(),
        }
    }

    /// A key typed over a selection across inputs. Only keys nothing else
    /// took come here.
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if self.span.is_none() || modifiers.control || modifiers.platform || modifiers.function {
            return;
        }
        let Some(text) = keystroke.key_char.clone() else {
            return;
        };
        cx.stop_propagation();
        self.replace_span(&text, window, cx);
    }

    /// The caret a click at `point` would give: on the line nearest it, in
    /// the last input that starts left of it, or else the line's first.
    fn caret_at(&self, point: Point<Pixels>, cx: &App) -> Option<Caret> {
        let placed: Vec<(Position, Bounds<Pixels>)> = self
            .positions()
            .into_iter()
            .filter_map(|position| Some((position, self.input(position).read(cx).bounds()?)))
            .collect();
        let distance =
            |bounds: &Bounds<Pixels>| (bounds.top() - point.y).max(point.y - bounds.bottom());
        let (_, nearest) = placed
            .iter()
            .min_by_key(|(_, bounds)| distance(bounds))?;
        // Those beside it, though their heights differ.
        let line: Vec<&(Position, Bounds<Pixels>)> = placed
            .iter()
            .filter(|(_, bounds)| bounds.top() < nearest.bottom() && nearest.top() < bounds.bottom())
            .collect();
        let (position, _) = line
            .iter()
            .rev()
            .find(|(_, bounds)| bounds.left() <= point.x)
            .or(line.first())?;
        Some(self.caret_in(*position, point, cx))
    }

    /// Where in `position`'s text a click at `point` goes, as if level with
    /// it: left of it, the start; right, the end.
    fn caret_in(&self, position: Position, point: Point<Pixels>, cx: &App) -> Caret {
        let input = self.input(position).read(cx);
        let y = input.bounds().map_or(point.y, |bounds| bounds.center().y);
        Caret {
            position,
            offset: input.offset_for_position(gpui::point(point.x, y)),
        }
    }

    /// After the input clicked has put its cursor there: Shift and a click
    /// in another input selects on to it, and a drag may go on into others.
    /// Anywhere else in the box, the cursor goes to the text nearest.
    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Else the palette itself would take the keys.
        window.prevent_default();
        let before_click = self.before_click.take();
        let clicked_field = self.clicked_field.take();
        let on_input = self.inputs().any(|input| {
            input
                .read(cx)
                .bounds()
                .is_some_and(|bounds| bounds.contains(&event.position))
        });
        let clicked = match clicked_field {
            // Its name or around its value: that value's.
            Some(i) if !on_input => Some(self.caret_in(Position::Field(i), event.position, cx)),
            _ => self.caret_at(event.position, cx),
        };
        if event.modifiers.shift
            && let (Some(anchor), Some(head)) = (before_click, clicked)
            && (self.span.is_some() || anchor.position != head.position || !on_input)
        {
            self.input(head.position)
                .update(cx, |input, _| input.stop_selecting());
            self.select(anchor, head, window, cx);
            self.drag = Some(Drag {
                anchor,
                taken: true,
            });
            return;
        }
        if !on_input && let Some(clicked) = clicked {
            self.focus_caret(clicked, window, cx);
            // No input saw the click, so a drag is the palette's to follow.
            self.drag = Some(Drag {
                anchor: clicked,
                taken: true,
            });
            return;
        }
        if self.picked.is_none() {
            return;
        }
        self.end_span(cx);
        // The list follows the input clicked.
        self.reset_selection(cx);
        let Span { anchor, .. } = self.ends(window, cx);
        self.drag = Some(Drag {
            anchor,
            taken: false,
        });
        cx.notify();
    }

    fn drag_to(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // Released where it wasn't seen, e.g. outside the window.
            self.drag = None;
            cx.notify();
            return;
        }
        let Some(head) = self.caret_at(event.position, cx) else {
            return;
        };
        if !drag.taken {
            // Within the input it began in, the input selects, by word too
            // after a double click.
            if head.position == drag.anchor.position {
                return;
            }
            self.input(drag.anchor.position)
                .update(cx, |input, _| input.stop_selecting());
            self.drag = Some(Drag {
                taken: true,
                ..drag
            });
        }
        self.select(drag.anchor, head, window, cx);
    }

    fn render_input(&self, position: Position, cx: &mut Context<Self>) -> AnyElement {
        if self.picked.is_none() {
            return self.query.clone().into_any_element();
        }
        let optional = self
            .missing()
            .iter()
            .filter(|(_, arg)| arg.optional)
            .count();
        let mut chips: Vec<Div> = self
            .fields
            .iter()
            .enumerate()
            .map(|(i, field)| self.chip(i, field, position == Position::Field(i), cx))
            .collect();
        let last = chips.pop();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(text::PRIMARY))
                    .child(self.query.clone()),
            )
            .children(chips)
            // Kept on one line, no wider than it: else a value too long for
            // the line leaves the cursor past the fields alone on the next.
            .child(
                div()
                    .flex_grow()
                    .max_w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children(last)
                    .child(div().flex_none().child(self.tail.clone()))
                    // After the cursor, as a hint of what's left, as in Discord.
                    .when(optional > 0, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(primary(0.5))
                                .child(format!("+{optional} optional")),
                        )
                    }),
            )
            .into_any_element()
    }

    /// The argument's name, then its value: bordered in red while the value
    /// isn't accepted.
    fn chip(&self, i: usize, field: &Field, active: bool, cx: &mut Context<Self>) -> Div {
        let value = field.input.read(cx).text();
        let invalid = !value.trim().is_empty() && !field.arg.accepts(value);
        let border = if invalid {
            rgb(DANGER)
        } else if active {
            // White at 40%.
            rgba(0xffffff66)
        } else {
            // White at 15%.
            rgba(0xffffff26)
        };
        div()
            // Wider than the line, it's squeezed to fit and its value scrolls.
            .min_w_0()
            .flex()
            .items_center()
            .rounded_md()
            .border(BORDER_WIDTH)
            .border_color(border)
            .text_sm()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, _| this.clicked_field = Some(i)),
            )
            .child(
                div()
                    .flex_none()
                    .px_1p5()
                    // Inside the border's curve.
                    .rounded_l(px(4.))
                    .bg(if self.name_selected(i) {
                        // As a text input's selection: part of what's copied.
                        rgba(ACCENT << 8 | 0x66)
                    } else {
                        // White at 8%.
                        rgba(0xffffff14)
                    })
                    .text_color(primary(0.8))
                    .child(field.arg.name),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .px_1p5()
                    .text_color(rgb(text::PRIMARY))
                    .child(field.input.clone()),
            )
    }

    /// Follows a drag outside the input box too, until the button's let go.
    fn drag_listener(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let on_move = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        on_move
                            .update(cx, |this, cx| this.drag_to(event, window, cx))
                            .ok();
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        this.update(cx, |this, cx| {
                            this.drag = None;
                            cx.notify();
                        })
                        .ok();
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    fn render_list(&self, rows: &[Row], position: Position, cx: &mut Context<Self>) -> AnyElement {
        let highlighted = self.highlighted(rows).map(|(row, _)| row);
        let rows = rows
            .iter()
            .enumerate()
            .map(|(row, &kind)| {
                let selected = highlighted == Some(row);
                match kind {
                    Row::Header(name) => section_header(name)
                        .when(row > 0, |d| d.mt_4())
                        .into_any_element(),
                    Row::Gap => div().flex_none().h_4().into_any_element(),
                    Row::Command(command) => command_item(
                        ("command", command),
                        self.commands.command(command),
                        selected,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.take_command(command, window, cx)
                    }))
                    .into_any_element(),
                    Row::Group(group) => {
                        group_item(("group", group), self.commands.group(group), selected)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.enter_group(group, window, cx)
                            }))
                            .into_any_element()
                    }
                    Row::Choice(choice) => choice_item(("choice", row), choice, selected)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Position::Field(i) = position {
                                this.take_choice(i, choice, window, cx)
                            }
                        }))
                        .into_any_element(),
                    Row::Option(index, arg) => arg_item(("option", index), arg, selected)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_field(index, arg, window, cx)
                        }))
                        .into_any_element(),
                    Row::Info(arg) => info_item(arg).into_any_element(),
                }
            })
            .collect();
        list_box(&self.list_scroll, rows).into_any_element()
    }
}

impl Field {
    fn new(
        index: usize,
        arg: &'static Arg,
        window: &mut Window,
        cx: &mut Context<CommandPalette>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new("", cx).plain().fit_width());
        let _subscriptions = [
            cx.subscribe_in(&input, window, |this, _, _: &Submit, window, cx| {
                this.enter(window, cx)
            }),
            // The choices offered follow what's typed.
            cx.subscribe(&input, |this, _, _: &Edited, cx| this.reset_selection(cx)),
        ];
        Self {
            index,
            arg,
            input,
            _subscriptions,
        }
    }
}

impl Focusable for CommandPalette {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CommandPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let position = self.position(window, cx);
        let rows = self.rows(position, cx);
        let list = (!rows.is_empty()).then(|| self.render_list(&rows, position, cx));
        let max_height = MAX_HEIGHT.min(window.viewport_size().height - WINDOW_MARGIN);
        div()
            .track_focus(&self.focus_handle)
            .key_context("CommandPalette")
            .on_action(
                cx.listener(|this, _: &SelectBelow, window, cx| {
                    this.move_selection(true, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &SelectAbove, window, cx| {
                this.move_selection(false, window, cx)
            }))
            .on_action(cx.listener(Self::next_field))
            .on_action(cx.listener(Self::prev_field))
            .on_action(cx.listener(Self::back))
            .on_action(cx.listener(Self::move_left))
            .on_action(cx.listener(Self::move_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::copy_all))
            .on_action(cx.listener(Self::cut_all))
            .on_action(cx.listener(Self::paste_over))
            .on_action(cx.listener(|this, _: &ExtendLeft, window, cx| {
                this.extend(Step::Char, false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ExtendRight, window, cx| {
                this.extend(Step::Char, true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ExtendWordLeft, window, cx| {
                this.extend(Step::Word, false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ExtendWordRight, window, cx| {
                this.extend(Step::Word, true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ExtendHome, window, cx| {
                this.extend(Step::Edge, false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ExtendEnd, window, cx| {
                this.extend(Step::Edge, true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveHome, window, cx| {
                this.collapse(Some(Step::Edge), false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveEnd, window, cx| {
                this.collapse(Some(Step::Edge), true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveWordLeft, window, cx| {
                this.move_word(false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveWordRight, window, cx| {
                this.move_word(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &DeleteSelection, window, cx| {
                if this.span.is_some() {
                    this.delete_span(window, cx)
                } else {
                    cx.propagate()
                }
            }))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.enter(window, cx)))
            .on_key_down(cx.listener(Self::key_down))
            // Up from the bottom of its place in the footer.
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .max_h(max_height)
            .flex()
            .flex_col()
            .gap_2()
            // Keeps the pointer from the view under it, and the keys in the
            // input, for a click on the list or the gap.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .when_some(list, |d, list| {
                d.child(
                    div()
                        // Shrinks to fit, so the list scrolls.
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .rounded_xl()
                        .shadow_lg()
                        .child(list),
                )
            })
            .child(
                div()
                    .flex_none()
                    .min_h(COMMAND_HEIGHT)
                    .px_2()
                    .py(px(3.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .text_sm()
                    .rounded_xl()
                    .border(BORDER_WIDTH)
                    .border_color(rgb(ACCENT))
                    .bg(rgb(surface::BASE))
                    .cursor_text()
                    .capture_any_mouse_down(cx.listener(|this, _, window, cx| {
                        if this.picked.is_some() {
                            this.before_click = Some(this.ends(window, cx).anchor);
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .child(self.render_input(position, cx))
                    .when(self.drag.is_some(), |d| d.child(self.drag_listener(cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_goes_up_from_the_input_with_headers_above_their_rows() {
        let flipped = |rows: Vec<Row>| -> Vec<String> {
            bottom_up(rows)
                .into_iter()
                .map(|row| match row {
                    Row::Header(name) => name.to_owned(),
                    Row::Gap => "gap".to_owned(),
                    Row::Command(i) => i.to_string(),
                    _ => unreachable!(),
                })
                .collect()
        };
        assert_eq!(
            flipped(vec![
                Row::Command(0),
                Row::Header("A"),
                Row::Command(1),
                Row::Command(2),
                Row::Header("B"),
                Row::Command(3),
            ]),
            ["B", "3", "A", "2", "1", "gap", "0"]
        );
        assert_eq!(flipped(vec![Row::Header("A"), Row::Command(0)]), ["A", "0"]);
        assert!(flipped(Vec::new()).is_empty());
    }
}
