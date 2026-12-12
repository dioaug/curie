//! A single-line text input, adapted from gpui's `examples/input.rs`.
//! Emits [`Submit`] on Enter.

use std::ops::Range;
use std::time::Duration;

use gpui::{
    App, AvailableSpace, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, DispatchPhase,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle,
    Focusable, GlobalElementId, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, Style, Task, TextAlign,
    TextRun, UTF16Selection, UnderlineStyle, Window, WrappedLine, actions, div, fill, hsla, point,
    prelude::*, px, relative, rgb, rgba, size,
};
use unicode_segmentation::*;

use crate::theme::BORDER_WIDTH;

const CONTEXT: &str = "TextInput";
const BLINK_INTERVAL: Duration = Duration::from_millis(500);
const CURSOR_WIDTH: Pixels = px(2.);
const CURSOR_HEIGHT_RATIO: f32 = 0.7;

actions!(
    text_input,
    [
        Backspace,
        DeleteWordLeft,
        Delete,
        Left,
        Right,
        WordLeft,
        WordRight,
        SelectLeft,
        SelectRight,
        SelectWordLeft,
        SelectWordRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        Paste,
        Cut,
        Copy,
        Enter,
    ]
);

/// Call once at startup.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some(CONTEXT)),
        KeyBinding::new("ctrl-backspace", DeleteWordLeft, Some(CONTEXT)),
        KeyBinding::new("delete", Delete, Some(CONTEXT)),
        KeyBinding::new("left", Left, Some(CONTEXT)),
        KeyBinding::new("right", Right, Some(CONTEXT)),
        KeyBinding::new("shift-left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("shift-right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("ctrl-left", WordLeft, Some(CONTEXT)),
        KeyBinding::new("ctrl-right", WordRight, Some(CONTEXT)),
        KeyBinding::new("ctrl-shift-left", SelectWordLeft, Some(CONTEXT)),
        KeyBinding::new("ctrl-shift-right", SelectWordRight, Some(CONTEXT)),
        KeyBinding::new("home", Home, Some(CONTEXT)),
        KeyBinding::new("end", End, Some(CONTEXT)),
        KeyBinding::new("shift-home", SelectHome, Some(CONTEXT)),
        KeyBinding::new("shift-end", SelectEnd, Some(CONTEXT)),
        // "secondary" is ctrl on Linux/Windows and cmd on macOS.
        KeyBinding::new("secondary-a", SelectAll, Some(CONTEXT)),
        KeyBinding::new("secondary-v", Paste, Some(CONTEXT)),
        KeyBinding::new("secondary-c", Copy, Some(CONTEXT)),
        KeyBinding::new("secondary-x", Cut, Some(CONTEXT)),
        KeyBinding::new("enter", Enter, Some(CONTEXT)),
    ]);
}

/// The word (or run of whitespace/punctuation) containing byte `offset`.
/// An offset at the end of the text selects the last word.
fn word_range_at(text: &str, offset: usize) -> Range<usize> {
    let mut last = offset..offset;
    for (start, segment) in text.split_word_bound_indices() {
        last = start..start + segment.len();
        if offset < last.end {
            break;
        }
    }
    last
}

/// Where Ctrl+Backspace deletes back to, and Ctrl+Left moves to, from byte
/// `offset`: skips any whitespace left of the cursor, then the word (or
/// punctuation) before it.
pub fn previous_word_start(text: &str, offset: usize) -> usize {
    text[..offset]
        .split_word_bound_indices()
        .rev()
        .find(|(_, segment)| !segment.trim().is_empty())
        .map_or(0, |(start, _)| start)
}

/// Where Ctrl+Right moves to from byte `offset`; the mirror of
/// [`previous_word_start`].
pub fn next_word_end(text: &str, offset: usize) -> usize {
    text[offset..]
        .split_word_bound_indices()
        .find(|(_, segment)| !segment.trim().is_empty())
        .map_or(text.len(), |(start, segment)| {
            offset + start + segment.len()
        })
}

/// Where Left moves to from byte `offset`: one character (grapheme) back.
pub fn previous_boundary(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .rev()
        .find_map(|(idx, _)| (idx < offset).then_some(idx))
        .unwrap_or(0)
}

/// Where Right moves to from byte `offset`.
pub fn next_boundary(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .find_map(|(idx, _)| (idx > offset).then_some(idx))
        .unwrap_or(text.len())
}

/// How opaque `set_faded` text is.
const FADED: f32 = 0.7;

/// Emitted when the user presses Enter, carrying the current text.
pub struct Submit(pub SharedString);

/// Emitted when the user changes the text (not when `set_text` or `clear` do).
pub struct Edited;

/// What a mouse drag extends the selection by, set by the click that started it.
enum SelectMode {
    /// Single click: by character.
    Char,
    /// Double click: by word, always keeping the double-clicked word selected.
    Word(Range<usize>),
    /// Triple click: everything is selected, dragging does nothing.
    All,
}

pub struct TextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<TextLayout>,
    last_bounds: Option<Bounds<Pixels>>,
    last_line_height: Pixels,
    is_selecting: bool,
    select_mode: SelectMode,
    /// How far the text is scrolled left, so the cursor stays visible.
    scroll_x: Pixels,
    cursor_visible: bool,
    _blink_task: Task<()>,
    /// As of the last render: see `render`.
    was_focused: bool,
    plain: bool,
    wrap: bool,
    fit_width: bool,
    /// Drawn fainter, at `FADED` opacity.
    faded: Option<Range<usize>>,
}

impl EventEmitter<Submit> for TextInput {}
impl EventEmitter<Edited> for TextInput {}

impl TextInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            focus_handle: cx.focus_handle(),
            content: SharedString::default(),
            placeholder: placeholder.into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            last_line_height: px(0.),
            is_selecting: false,
            select_mode: SelectMode::Char,
            scroll_x: px(0.),
            cursor_visible: true,
            _blink_task: Task::ready(()),
            was_focused: false,
            plain: false,
            wrap: false,
            fit_width: false,
            faded: None,
        };
        this.restart_blink(cx);
        this
    }

    /// Draws the input as bare text, without its box, e.g. for editing text
    /// in place.
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// As wide as its text (and the cursor after it), rather than filling its
    /// parent's width: e.g. for a value inside a box that fits it. Squeezed
    /// narrower, it scrolls as any input does.
    pub fn fit_width(mut self) -> Self {
        self.fit_width = true;
        self
    }

    /// Wraps long text onto more lines, growing taller, instead of scrolling
    /// sideways; so it lays out just like a wrapping text label.
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    pub fn text(&self) -> &SharedString {
        &self.content
    }

    /// As `fit_width`, for an input already made.
    pub fn set_fit_width(&mut self, fit_width: bool, cx: &mut Context<Self>) {
        self.fit_width = fit_width;
        cx.notify();
    }

    /// Draws the bytes in `range` fainter, until it's set again.
    pub fn set_faded(&mut self, range: Option<Range<usize>>, cx: &mut Context<Self>) {
        self.faded = range;
        cx.notify();
    }

    /// Byte offsets into the text; empty, it's the cursor.
    pub fn selected_range(&self) -> Range<usize> {
        self.selected_range.clone()
    }

    /// Replaces the text and puts the cursor at the end.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.content = text.into();
        let end = self.content.len();
        self.selected_range = end..end;
        self.selection_reversed = false;
        self.marked_range = None;
        self.scroll_x = px(0.);
        self.restart_blink(cx);
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_text("", cx);
    }

    /// Shows the cursor and restarts the blink timer, so the cursor stays
    /// solid while the user is typing or moving it.
    fn restart_blink(&mut self, cx: &mut Context<Self>) {
        self.cursor_visible = true;
        // Replacing the task drops (cancels) the previous blink loop.
        self._blink_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK_INTERVAL).await;
                let updated = this.update(cx, |this, cx| {
                    this.cursor_visible = !this.cursor_visible;
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
        });
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx)
        }
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    fn word_left(&mut self, _: &WordLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(previous_word_start(&self.content, self.cursor_offset()), cx);
    }

    fn word_right(&mut self, _: &WordRight, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(next_word_end(&self.content, self.cursor_offset()), cx);
    }

    fn select_word_left(&mut self, _: &SelectWordLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(previous_word_start(&self.content, self.cursor_offset()), cx);
    }

    fn select_word_right(&mut self, _: &SelectWordRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(next_word_end(&self.content, self.cursor_offset()), cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }

    fn select_home(&mut self, _: &SelectHome, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(0, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.content.len(), cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete_word_left(
        &mut self,
        _: &DeleteWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_range.is_empty() {
            self.select_to(previous_word_start(&self.content, self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Submit(self.content.clone()));
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.is_selecting = true;
        match event.click_count {
            2 => {
                let word = self.word_range_at(self.char_index_for_mouse_position(event.position));
                self.select_range(word.clone(), false, cx);
                self.select_mode = SelectMode::Word(word);
            }
            n if n >= 3 => {
                self.select_range(0..self.content.len(), false, cx);
                self.select_mode = SelectMode::All;
            }
            _ => {
                self.select_mode = SelectMode::Char;
                let index = self.index_for_mouse_position(event.position);
                if event.modifiers.shift {
                    self.select_to(index, cx);
                } else {
                    self.move_to(index, cx)
                }
            }
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.is_selecting {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            // The button was released somewhere we didn't see (e.g. outside the window).
            self.is_selecting = false;
            return;
        }
        match &self.select_mode {
            SelectMode::Char => self.select_to(self.index_for_mouse_position(event.position), cx),
            SelectMode::Word(anchor) => {
                let anchor = anchor.clone();
                let word = self.word_range_at(self.char_index_for_mouse_position(event.position));
                if word.start < anchor.start {
                    self.select_range(word.start..anchor.end, true, cx);
                } else {
                    self.select_range(anchor.start..word.end.max(anchor.end), false, cx);
                }
            }
            SelectMode::All => {}
        }
    }

    fn select_range(&mut self, range: Range<usize>, reversed: bool, cx: &mut Context<Self>) {
        self.selected_range = range;
        self.selection_reversed = reversed;
        self.restart_blink(cx);
        cx.notify();
    }

    fn word_range_at(&self, offset: usize) -> Range<usize> {
        word_range_at(&self.content, offset)
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text.replace('\n', " "), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    pub fn select_all_text(&mut self, cx: &mut Context<Self>) {
        self.select_range(0..self.content.len(), false, cx);
    }

    pub fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.restart_blink(cx);
        cx.notify()
    }

    /// Selects from `anchor` to `head`, where the cursor goes.
    pub fn select(&mut self, anchor: usize, head: usize, cx: &mut Context<Self>) {
        if head < anchor {
            self.select_range(head..anchor, true, cx)
        } else {
            self.select_range(anchor..head, false, cx)
        }
    }

    /// The selection's fixed end, opposite the cursor.
    pub fn selection_anchor(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.end
        } else {
            self.selected_range.start
        }
    }

    /// Where the text was last drawn, in the window.
    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.last_bounds
    }

    /// Where a click at `position`, in the window, puts the cursor.
    pub fn offset_for_position(&self, position: Point<Pixels>) -> usize {
        self.index_for_mouse_position(position)
    }

    /// Ends a drag that began in the input, for something else to take over.
    pub fn stop_selecting(&mut self) {
        self.is_selecting = false;
    }

    pub fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    /// The pointer position relative to the text's top-left corner, or the
    /// offset to use if it's above (0) or below (the end) the text.
    fn local_position(&self, position: Point<Pixels>) -> Result<Point<Pixels>, usize> {
        let Some(bounds) = self.last_bounds.as_ref() else {
            return Err(0);
        };
        if self.content.is_empty() || position.y < bounds.top() {
            return Err(0);
        }
        if position.y >= bounds.bottom() {
            return Err(self.content.len());
        }
        Ok(point(
            position.x - bounds.left() + self.scroll_x,
            position.y - bounds.top(),
        ))
    }

    /// The character boundary nearest the pointer: where a click puts the cursor.
    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let Some(layout) = self.last_layout.as_ref() else {
            return 0;
        };
        match self.local_position(position) {
            Ok(local) => layout.closest_index_for_position(local, self.last_line_height),
            Err(index) => index,
        }
    }

    /// The character under the pointer: which word a double-click hits.
    fn char_index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let Some(layout) = self.last_layout.as_ref() else {
            return 0;
        };
        match self.local_position(position) {
            Ok(local) => layout.char_index_for_position(local, self.last_line_height),
            Err(index) => index,
        }
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        self.restart_blink(cx);
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        previous_boundary(&self.content, offset)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        next_boundary(&self.content, offset)
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        self.restart_blink(cx);
        cx.emit(Edited);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .map(|new_range| new_range.start + range.start..new_range.end + range.end)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());

        self.restart_blink(cx);
        cx.emit(Edited);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        let line_height = self.last_line_height;
        let origin = point(bounds.left() - self.scroll_x, bounds.top());
        let start = layout.position_for_index(range.start, line_height);
        let end = layout.position_for_index(range.end, line_height);
        // Only the first line of a range that wraps.
        let end_x = if end.y == start.y { end.x } else { start.x };
        Some(Bounds::from_corners(
            origin + start,
            origin + point(end_x, start.y + line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        if self.content.is_empty() {
            return Some(0);
        }
        let local = self.last_bounds?.localize(&point)?;
        let layout = self.last_layout.as_ref()?;
        let utf8_index = layout.char_index_for_position(
            gpui::point(local.x + self.scroll_x, local.y),
            self.last_line_height,
        );
        Some(self.offset_to_utf16(utf8_index))
    }
}

/// The text laid out either on one line (scrolling sideways) or wrapped.
enum TextLayout {
    Line(ShapedLine),
    Wrapped(WrappedLine),
}

impl TextLayout {
    /// Top-left of the character at `index`, relative to the text's origin.
    fn position_for_index(&self, index: usize, line_height: Pixels) -> Point<Pixels> {
        match self {
            TextLayout::Line(line) => point(line.x_for_index(index), px(0.)),
            TextLayout::Wrapped(line) => line
                .position_for_index(index, line_height)
                .unwrap_or_default(),
        }
    }

    fn closest_index_for_position(&self, position: Point<Pixels>, line_height: Pixels) -> usize {
        match self {
            TextLayout::Line(line) => line.closest_index_for_x(position.x),
            // Err is the start or end of the line when the position is beside it.
            TextLayout::Wrapped(line) => line
                .closest_index_for_position(position, line_height)
                .unwrap_or_else(|index| index),
        }
    }

    fn char_index_for_position(&self, position: Point<Pixels>, line_height: Pixels) -> usize {
        match self {
            TextLayout::Line(_) if position.x < px(0.) => 0,
            TextLayout::Line(line) => line.index_for_x(position.x).unwrap_or(line.len),
            TextLayout::Wrapped(line) => line
                .index_for_position(position, line_height)
                .unwrap_or_else(|index| index),
        }
    }

    fn paint(&self, origin: Point<Pixels>, line_height: Pixels, window: &mut Window, cx: &mut App) {
        match self {
            TextLayout::Line(line) => line.paint(origin, line_height, window, cx),
            TextLayout::Wrapped(line) => {
                line.paint(origin, line_height, TextAlign::Left, None, window, cx)
            }
        }
        .unwrap();
    }
}

/// Unrounded, unlike `Window::line_height`: as gpui's own text uses, so a
/// wrapped task is as tall in the editor as it is when shown.
fn line_height(window: &Window) -> Pixels {
    let style = window.text_style();
    let font_size = style.font_size.to_pixels(window.rem_size());
    style.line_height.to_pixels(font_size.into(), window.rem_size())
}

struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    layout: Option<TextLayout>,
    cursor: Option<PaintQuad>,
    /// One quad per line the selection covers.
    selection: Vec<PaintQuad>,
    /// Screen position of the text's start, after horizontal scrolling.
    origin: Point<Pixels>,
}

impl TextElement {
    /// Returns the new horizontal scroll: the smallest change from `scroll_x`
    /// that keeps the cursor in view, without scrolling past the end of the text.
    fn scroll_to_show_cursor(
        scroll_x: Pixels,
        cursor_x: Pixels,
        line_width: Pixels,
        view_width: Pixels,
    ) -> Pixels {
        let mut scroll_x = scroll_x;
        if cursor_x < scroll_x {
            scroll_x = cursor_x;
        } else if cursor_x + CURSOR_WIDTH > scroll_x + view_width {
            scroll_x = cursor_x + CURSOR_WIDTH - view_width;
        }
        // After deleting text, don't leave empty space on the right.
        let max_scroll = line_width + CURSOR_WIDTH - view_width;
        if scroll_x > max_scroll {
            scroll_x = max_scroll;
        }
        if scroll_x < px(0.) { px(0.) } else { scroll_x }
    }

    /// The text to draw (the placeholder when empty) and its styling.
    fn text_and_runs(&self, window: &Window, cx: &App) -> (SharedString, Vec<TextRun>) {
        let input = self.input.read(cx);
        let style = window.text_style();

        let (display_text, text_color) = if input.content.is_empty() {
            (input.placeholder.clone(), hsla(0., 0., 1., 0.35))
        } else {
            (input.content.clone(), style.color)
        };

        let len = display_text.len();
        let marked = input.marked_range.clone();
        let faded = input.faded.clone().filter(|_| !input.content.is_empty());
        // A run between each place the style changes.
        let mut edges = vec![0, len];
        for range in [&marked, &faded].into_iter().flatten() {
            edges.extend([range.start.min(len), range.end.min(len)]);
        }
        edges.sort();
        edges.dedup();
        // Empty text still needs its one run, of nothing.
        if edges.len() == 1 {
            edges.push(0);
        }
        let runs = edges
            .windows(2)
            .map(|edge| {
                let within = |range: &Option<Range<usize>>| {
                    range.as_ref().is_some_and(|range| range.contains(&edge[0]))
                };
                TextRun {
                    len: edge[1] - edge[0],
                    font: style.font(),
                    color: if within(&faded) {
                        text_color.opacity(FADED)
                    } else {
                        text_color
                    },
                    background_color: None,
                    underline: within(&marked).then_some(UnderlineStyle {
                        color: Some(text_color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    strikethrough: None,
                }
            })
            .collect();
        (display_text, runs)
    }
}

impl IntoElement for TextElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let line_height = line_height(window);

        if self.input.read(cx).fit_width {
            let (text, runs) = self.text_and_runs(window, cx);
            let font_size = window.text_style().font_size.to_pixels(window.rem_size());
            let line = window
                .text_system()
                .shape_line(text, font_size, &runs, None);
            // Rounded up: a width rounded down in layout would leave the
            // cursor a fraction outside, and the text scrolled by it.
            style.size.width = (line.width + CURSOR_WIDTH).ceil().into();
            style.min_size.width = px(0.).into();
            style.size.height = line_height.into();
            return (window.request_layout(style, [], cx), ());
        }
        if !self.input.read(cx).wrap {
            style.size.height = line_height.into();
            return (window.request_layout(style, [], cx), ());
        }

        // As tall as the text is once wrapped to the width it gets. The text
        // style is read now: it isn't in effect anymore when this is measured.
        let (text, runs) = self.text_and_runs(window, cx);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let layout_id =
            window.request_measured_layout(style, move |known, available, window, _| {
                let wrap_width = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    _ => None,
                });
                let lines = window
                    .text_system()
                    .shape_text(text.clone(), font_size, &runs, wrap_width, None)
                    .unwrap_or_default();
                let width = wrap_width.unwrap_or_else(|| {
                    lines
                        .iter()
                        .map(|line| line.width())
                        .fold(
                            px(0.),
                            |widest, width| if width > widest { width } else { widest },
                        )
                });
                let rows: usize = lines
                    .iter()
                    .map(|line| line.wrap_boundaries().len() + 1)
                    .sum();
                size(width, line_height * rows.max(1))
            });
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let (display_text, runs) = self.text_and_runs(window, cx);
        let input = self.input.read(cx);
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let cursor_visible = input.cursor_visible;
        let wrap = input.wrap;
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let line_height = line_height(window);

        let layout = if wrap {
            // The text never contains newlines, so it shapes as one line.
            let line = window
                .text_system()
                .shape_text(
                    display_text,
                    font_size,
                    &runs,
                    Some(bounds.size.width),
                    None,
                )
                .ok()
                .and_then(|lines| lines.into_iter().next())
                .unwrap_or_default();
            TextLayout::Wrapped(line)
        } else {
            let line = window
                .text_system()
                .shape_line(display_text, font_size, &runs, None);
            let scroll_x = Self::scroll_to_show_cursor(
                input.scroll_x,
                line.x_for_index(cursor),
                line.width,
                bounds.size.width,
            );
            self.input.update(cx, |input, _| input.scroll_x = scroll_x);
            TextLayout::Line(line)
        };

        let scroll_x = self.input.read(cx).scroll_x;
        let origin = point(bounds.left() - scroll_x, bounds.top());

        let (selection, cursor) = if selected_range.is_empty() {
            let cursor_quad = cursor_visible.then(|| {
                let position = origin + layout.position_for_index(cursor, line_height);
                let height = line_height * CURSOR_HEIGHT_RATIO;
                let top = position.y + (line_height - height) / 2.;
                fill(
                    Bounds::new(point(position.x, top), size(CURSOR_WIDTH, height)),
                    rgb(crate::theme::colors::ACCENT),
                )
            });
            (Vec::new(), cursor_quad)
        } else {
            let start = layout.position_for_index(selected_range.start, line_height);
            let end = layout.position_for_index(selected_range.end, line_height);
            let right = bounds.size.width;
            // Each line from the start's to the end's: the first starts at the
            // selection start, the last ends at the selection end, and any
            // in between are covered fully.
            let mut quads = Vec::new();
            let mut y = start.y;
            loop {
                let last = y >= end.y;
                let from = if y == start.y { start.x } else { px(0.) };
                let to = if last { end.x } else { right };
                quads.push(fill(
                    Bounds::from_corners(
                        origin + point(from, y),
                        origin + point(to, y + line_height),
                    ),
                    rgba(crate::theme::colors::ACCENT << 8 | 0x66), // accent at 40% opacity
                ));
                if last {
                    break;
                }
                y += line_height;
            }
            (quads, None)
        };

        PrepaintState {
            layout: Some(layout),
            cursor,
            selection,
            origin,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );

        // Window-level listener so drag-selection continues outside the input.
        let input = self.input.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, cx| {
            if phase == DispatchPhase::Bubble {
                input.update(cx, |input, cx| input.on_drag(event, cx));
            }
        });

        let layout = prepaint.layout.take().unwrap();
        let line_height = line_height(window);
        // Clip to the text area so scrolled-away text doesn't spill into the
        // padding; widened by the cursor so it shows at the very end of a line.
        let mut clip = bounds;
        clip.size.width += CURSOR_WIDTH;
        window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
            for selection in prepaint.selection.drain(..) {
                window.paint_quad(selection)
            }
            layout.paint(prepaint.origin, line_height, window, cx);

            if focus_handle.is_focused(window)
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });

        self.input.update(cx, |input, _cx| {
            input.last_layout = Some(layout);
            input.last_bounds = Some(bounds);
            input.last_line_height = line_height;
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Gaining focus shows the cursor, wherever the blink was: the input
        // renders then, to draw it.
        let focused = self.focus_handle.is_focused(window);
        if focused && !self.was_focused {
            self.restart_blink(cx);
        }
        self.was_focused = focused;
        div()
            .flex()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete_word_left))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::enter))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .map(|d| {
                if self.fit_width {
                    // So the text's width can shrink to what's left.
                    d.flex().min_w_0()
                } else {
                    d.w_full()
                }
            })
            .when(!self.plain, |d| {
                d.px_3()
                    .py_2()
                    .rounded_lg()
                    .border(BORDER_WIDTH)
                    .border_color(rgb(crate::theme::colors::ACCENT))
                    .bg(rgb(crate::theme::colors::surface::RAISED1))
            })
            .overflow_hidden()
            .child(TextElement { input: cx.entity() })
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_range() {
        let text = "buy oat-milk now";
        assert_eq!(word_range_at(text, 0), 0..3); // "buy"
        assert_eq!(word_range_at(text, 2), 0..3);
        assert_eq!(word_range_at(text, 3), 3..4); // the space
        assert_eq!(word_range_at(text, 5), 4..7); // "oat"
        assert_eq!(word_range_at(text, 7), 7..8); // "-"
        assert_eq!(word_range_at(text, text.len()), 13..16); // past end: "now"
        assert_eq!(word_range_at("", 0), 0..0);
        assert_eq!(word_range_at("héllo wörld", 8), 7..13); // multi-byte chars
    }

    #[test]
    fn previous_word() {
        let text = "buy oat-milk  now";
        assert_eq!(previous_word_start(text, text.len()), 14); // "now"
        assert_eq!(previous_word_start(text, 14), 8); // skips spaces, then "milk"
        assert_eq!(previous_word_start(text, 10), 8); // mid-word: "mi"
        assert_eq!(previous_word_start(text, 8), 7); // "-"
        assert_eq!(previous_word_start(text, 3), 0); // "buy"
        assert_eq!(previous_word_start("   ", 3), 0); // only spaces: delete them all
        assert_eq!(previous_word_start("", 0), 0);
        assert_eq!(previous_word_start("héllo wörld", 13), 7); // multi-byte chars
    }

    #[test]
    fn next_word() {
        let text = "buy oat-milk  now";
        assert_eq!(next_word_end(text, 0), 3); // "buy"
        assert_eq!(next_word_end(text, 3), 7); // skips the space, then "oat"
        assert_eq!(next_word_end(text, 1), 3); // mid-word: "uy"
        assert_eq!(next_word_end(text, 7), 8); // "-"
        assert_eq!(next_word_end(text, 12), 17); // skips spaces, then "now"
        assert_eq!(next_word_end("   ", 0), 3); // only spaces: skip them all
        assert_eq!(next_word_end(text, text.len()), text.len());
        assert_eq!(next_word_end("héllo wörld", 0), 6); // multi-byte chars
    }

    #[test]
    fn scroll_follows_cursor() {
        let scroll = TextElement::scroll_to_show_cursor;
        // Short text: never scrolls.
        assert_eq!(scroll(px(0.), px(50.), px(80.), px(100.)), px(0.));
        // Cursor past the right edge: scroll just enough to show it.
        assert_eq!(scroll(px(0.), px(150.), px(200.), px(100.)), px(52.));
        // Cursor left of the view: scroll back to it.
        assert_eq!(scroll(px(80.), px(30.), px(200.), px(100.)), px(30.));
        // Cursor already visible: keep the current scroll.
        assert_eq!(scroll(px(40.), px(90.), px(200.), px(100.)), px(40.));
        // Text shrank: don't leave a gap on the right.
        assert_eq!(scroll(px(100.), px(110.), px(120.), px(100.)), px(22.));
    }
}
