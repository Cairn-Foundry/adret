//! The text field, the text area and the search field.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, KeyBinding, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, Role, ScrollEvent,
    SharedString, Style, TextAlign, TextRun, TextStyle, UTF16Selection, UnderlineStyle, Window,
    WrappedLine, actions, div, fill, point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    components::{
        button::{ButtonSize, ButtonVariant, IconButton},
        key_caps::KeyCaps,
        status::Loader,
    },
    icon::{Icon, IconName},
    labels::Labels,
    metrics::{radius, size as sizes, space},
    surface::inner_line,
    text_buffer::TextBuffer,
    theme::ActiveTheme,
    typography::TextStyles,
};

const CONTEXT: &str = "AdretInput";
const MULTILINE_CONTEXT: &str = "AdretInput multiline";
/// A text area where Enter sends, and Shift with Enter starts a line.
const SENDING_CONTEXT: &str = "AdretInput multiline sending";
/// Takes the place of each character of a hidden password.
const BULLET: &str = "\u{2022}";
const CARET_WIDTH: Pixels = px(1.5);
const SELECTION_ALPHA: f32 = 0.24;

actions!(
    adret_input,
    [
        Backspace,
        BackspaceWord,
        Delete,
        DeleteWord,
        Left,
        Right,
        WordLeft,
        WordRight,
        Up,
        Down,
        LineStart,
        LineEnd,
        SelectLeft,
        SelectRight,
        SelectWordLeft,
        SelectWordRight,
        SelectUp,
        SelectDown,
        SelectLineStart,
        SelectLineEnd,
        SelectAll,
        Cut,
        Copy,
        Paste,
        Undo,
        Redo,
        NewLine,
        Submit,
    ]
);

pub(crate) fn bind_keys(cx: &mut App) {
    let input = Some(CONTEXT);
    let multiline = Some("AdretInput && multiline");
    let sending = Some("AdretInput && sending");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, input),
        KeyBinding::new("shift-backspace", Backspace, input),
        KeyBinding::new("delete", Delete, input),
        KeyBinding::new("left", Left, input),
        KeyBinding::new("right", Right, input),
        KeyBinding::new("home", LineStart, input),
        KeyBinding::new("end", LineEnd, input),
        KeyBinding::new("shift-left", SelectLeft, input),
        KeyBinding::new("shift-right", SelectRight, input),
        KeyBinding::new("shift-home", SelectLineStart, input),
        KeyBinding::new("shift-end", SelectLineEnd, input),
        KeyBinding::new("enter", Submit, input),
        // Submit lets the key go on, to the next binding too: this one must not match as well.
        KeyBinding::new(
            "enter",
            NewLine,
            Some("AdretInput && multiline && !sending"),
        ),
        KeyBinding::new("up", Up, multiline),
        KeyBinding::new("down", Down, multiline),
        KeyBinding::new("shift-up", SelectUp, multiline),
        KeyBinding::new("shift-down", SelectDown, multiline),
        KeyBinding::new("shift-enter", NewLine, sending),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-a", SelectAll, input),
            KeyBinding::new("cmd-x", Cut, input),
            KeyBinding::new("cmd-c", Copy, input),
            KeyBinding::new("cmd-v", Paste, input),
            KeyBinding::new("cmd-z", Undo, input),
            KeyBinding::new("cmd-shift-z", Redo, input),
            KeyBinding::new("cmd-enter", Submit, multiline),
            KeyBinding::new("alt-left", WordLeft, input),
            KeyBinding::new("alt-right", WordRight, input),
            KeyBinding::new("alt-shift-left", SelectWordLeft, input),
            KeyBinding::new("alt-shift-right", SelectWordRight, input),
            KeyBinding::new("alt-backspace", BackspaceWord, input),
            KeyBinding::new("alt-delete", DeleteWord, input),
            KeyBinding::new("cmd-left", LineStart, input),
            KeyBinding::new("cmd-right", LineEnd, input),
            KeyBinding::new("cmd-shift-left", SelectLineStart, input),
            KeyBinding::new("cmd-shift-right", SelectLineEnd, input),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-a", SelectAll, input),
            KeyBinding::new("ctrl-x", Cut, input),
            KeyBinding::new("ctrl-c", Copy, input),
            KeyBinding::new("ctrl-v", Paste, input),
            KeyBinding::new("ctrl-z", Undo, input),
            KeyBinding::new("ctrl-shift-z", Redo, input),
            KeyBinding::new("ctrl-enter", Submit, multiline),
            KeyBinding::new("ctrl-left", WordLeft, input),
            KeyBinding::new("ctrl-right", WordRight, input),
            KeyBinding::new("ctrl-shift-left", SelectWordLeft, input),
            KeyBinding::new("ctrl-shift-right", SelectWordRight, input),
            KeyBinding::new("ctrl-backspace", BackspaceWord, input),
            KeyBinding::new("ctrl-delete", DeleteWord, input),
            KeyBinding::new("ctrl-y", Redo, input),
        ]);
    }
}

/// What happened in a [`TextInput`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// The text changed, whether typed, pasted or cleared.
    Changed,
    /// Enter in a single line, or the modifier and Enter in a text area.
    Submitted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Line,
    Area {
        rows: usize,
        max_rows: Option<usize>,
    },
    Search,
    Password {
        is_revealed: bool,
    },
    Number,
}

/// What a number field accepts.
#[derive(Debug, Clone, Copy)]
struct NumberRules {
    min: f64,
    max: f64,
    step: f64,
}

impl Default for NumberRules {
    fn default() -> Self {
        Self {
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.,
        }
    }
}

impl NumberRules {
    fn accepts(&self, value: f64) -> bool {
        (self.min..=self.max).contains(&value)
    }

    /// The text once `steps` are added, with as many decimals as the most precise of the two.
    fn stepped(&self, text: &str, steps: f64) -> String {
        let decimals = |text: &str| text.split_once('.').map_or(0, |(_, end)| end.len());
        let precision = decimals(text).max(decimals(&self.step.to_string()));
        let start = text.parse().unwrap_or(0_f64);
        let value = (start + self.step * steps).max(self.min).min(self.max);
        format!("{value:.precision$}")
    }
}

/// An editable text. Create it with `cx.new(|cx| TextInput::new("Title", cx))`.
pub struct TextInput {
    buffer: TextBuffer,
    kind: Kind,
    label: SharedString,
    placeholder: SharedString,
    icon: Option<IconName>,
    shortcut: Option<KeyCaps>,
    suffix: Option<SharedString>,
    number: NumberRules,
    is_bare: bool,
    is_on_glass: bool,
    is_disabled: bool,
    is_loading: bool,
    is_invalid: bool,
    is_selecting: bool,
    sends_on_enter: bool,
    /// The caret moved since the last frame, so the text must scroll to it.
    follows_caret: bool,
    scroll: Point<Pixels>,
    layout: Option<TextLayout>,
    focus_handle: FocusHandle,
}

impl EventEmitter<InputEvent> for TextInput {}

impl TextInput {
    /// A single line of text. `label` is read by assistive technology.
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self::with_kind(Kind::Line, label.into(), cx)
    }

    /// Several lines, at least `rows` of them. Grows with its content.
    pub fn area(label: impl Into<SharedString>, rows: usize, cx: &mut Context<Self>) -> Self {
        let kind = Kind::Area {
            rows: rows.max(1),
            max_rows: None,
        };
        Self::with_kind(kind, label.into(), cx)
    }

    /// The message of a [`crate::components::chat::Composer`]: it grows up to eight lines, Enter
    /// sends it and Shift with Enter starts a line.
    pub fn composer(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let label = label.into();
        Self::area(label.clone(), 1, cx)
            .placeholder(label)
            .max_rows(8)
            .submit_on_enter()
            .bare()
    }

    /// A secret: hidden until the user asks to see it, and never copied while it is hidden.
    pub fn password(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self::with_kind(Kind::Password { is_revealed: false }, label.into(), cx)
    }

    /// A number, with a point for the decimals. The up and down arrows change it by one step.
    ///
    /// Read it with [`TextInput::number_value`].
    pub fn number(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self::with_kind(Kind::Number, label.into(), cx)
    }

    /// Filters what is on screen. Escape clears it.
    pub fn search(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut input = Self::with_kind(Kind::Search, label.into(), cx);
        input.icon = Some(IconName::Search);
        input.placeholder = input.label.clone();
        input
    }

    fn with_kind(kind: Kind, label: SharedString, cx: &mut Context<Self>) -> Self {
        Self {
            buffer: TextBuffer::default(),
            kind,
            label,
            placeholder: SharedString::default(),
            icon: None,
            shortcut: None,
            suffix: None,
            number: NumberRules::default(),
            is_bare: false,
            is_on_glass: false,
            is_disabled: false,
            is_loading: false,
            is_invalid: false,
            is_selecting: false,
            sends_on_enter: false,
            follows_caret: true,
            scroll: Point::default(),
            layout: None,
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    #[must_use]
    pub fn value(mut self, text: impl Into<SharedString>) -> Self {
        self.buffer.reset(text.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shown at the end of the field while it is empty.
    #[must_use]
    pub fn shortcut(mut self, shortcut: KeyCaps) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// What follows the text, such as the unit of a number.
    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<SharedString>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    /// The smallest and largest numbers accepted by a number field. Another one marks the field as
    /// invalid.
    #[must_use]
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.number.min = min;
        self.number.max = max.max(min);
        self
    }

    /// What an arrow adds to a number field.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.number.step = step;
        self
    }

    /// Stop a text area from growing above this many rows: it scrolls instead.
    #[must_use]
    pub fn max_rows(mut self, rows: usize) -> Self {
        if let Kind::Area { max_rows, .. } = &mut self.kind {
            *max_rows = Some(rows);
        }
        self
    }

    /// In a text area, submit on Enter alone, and start a line with Shift and Enter.
    #[must_use]
    pub fn submit_on_enter(mut self) -> Self {
        self.sends_on_enter = true;
        self
    }

    /// For a field on a floating surface, such as a popover.
    #[must_use]
    pub fn on_glass(mut self) -> Self {
        self.is_on_glass = true;
        self
    }

    /// No outline and no padding, for a field inside a surface that already looks like one.
    ///
    /// The text style is the one of the parent.
    #[must_use]
    pub fn bare(mut self) -> Self {
        self.is_bare = true;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.is_loading = loading;
        self
    }

    /// Thicken the outline. Say what is wrong with [`Field::error`].
    #[must_use]
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.is_invalid = invalid;
        self
    }

    #[must_use]
    pub fn text(&self) -> &SharedString {
        self.buffer.text()
    }

    /// Replace the text without emitting [`InputEvent::Changed`].
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.buffer.reset(text.into());
        self.follows_caret = true;
        cx.notify();
    }

    /// The number typed in a number field, when it is one and it is in the range.
    #[must_use]
    pub fn number_value(&self) -> Option<f64> {
        let value = self.buffer.text().parse().ok()?;
        self.number.accepts(value).then_some(value)
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.buffer.select(0..self.buffer.text().len());
        self.follows_caret = true;
        cx.notify();
    }

    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    pub(crate) fn set_on_glass(&mut self, on_glass: bool, cx: &mut Context<Self>) {
        self.is_on_glass = on_glass;
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.is_disabled = disabled;
        cx.notify();
    }

    pub fn set_loading(&mut self, loading: bool, cx: &mut Context<Self>) {
        self.is_loading = loading;
        cx.notify();
    }

    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        self.is_invalid = invalid;
        cx.notify();
    }

    fn is_multiline(&self) -> bool {
        matches!(self.kind, Kind::Area { .. })
    }

    /// Whether bullets are drawn instead of the text.
    fn is_hidden(&self) -> bool {
        self.kind == Kind::Password { is_revealed: false }
    }

    /// What is drawn for the text.
    fn shown_text(&self) -> SharedString {
        let text = self.buffer.text();
        if self.is_hidden() {
            BULLET.repeat(text.graphemes(true).count()).into()
        } else {
            text.clone()
        }
    }

    /// Where an offset of the text is in what is drawn.
    fn to_shown(&self, offset: usize) -> usize {
        if self.is_hidden() {
            let before = &self.buffer.text()[..offset];
            before.graphemes(true).count() * BULLET.len()
        } else {
            offset
        }
    }

    /// The offset of the text under an offset of what is drawn.
    fn offset_of_shown(&self, shown: usize) -> usize {
        let text = self.buffer.text();
        if self.is_hidden() {
            text.grapheme_indices(true)
                .nth(shown / BULLET.len())
                .map_or(text.len(), |(offset, _)| offset)
        } else {
            shown
        }
    }

    /// A hidden text is one word: the caret must not tell where its words start.
    fn previous_word(&self) -> usize {
        if self.is_hidden() {
            0
        } else {
            self.buffer.previous_word(self.buffer.cursor())
        }
    }

    fn next_word(&self) -> usize {
        if self.is_hidden() {
            self.buffer.text().len()
        } else {
            self.buffer.next_word(self.buffer.cursor())
        }
    }

    fn has_wrong_number(&self) -> bool {
        self.kind == Kind::Number && !self.buffer.text().is_empty() && self.number_value().is_none()
    }

    fn moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.follows_caret = true;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.follows_caret = true;
        window.notify_text_input_changed(&self.focus_handle);
        cx.emit(InputEvent::Changed);
        cx.notify();
    }

    fn move_to(&mut self, offset: usize, extend: bool, window: &Window, cx: &mut Context<Self>) {
        if extend {
            self.buffer.select_to(offset);
        } else {
            self.buffer.move_to(offset);
        }
        self.moved(window, cx);
    }

    fn insert(&mut self, text: &str, window: &Window, cx: &mut Context<Self>) {
        if self.is_disabled {
            return;
        }
        let text = self.sanitize(text);
        self.buffer.replace(None, &text);
        self.changed(window, cx);
    }

    fn sanitize(&self, text: &str) -> String {
        let text = text.replace("\r\n", "\n");
        match self.kind {
            Kind::Area { .. } => text,
            // The comma stays, and makes the field invalid: it separates the decimals in some
            // languages and the thousands in others, so dropping it could change the number.
            Kind::Number => text
                .chars()
                .filter(|character| matches!(character, '0'..='9' | '-' | '.' | ','))
                .collect(),
            Kind::Line | Kind::Search | Kind::Password { .. } => text.replace('\n', " "),
        }
    }

    fn clear(&mut self, window: &Window, cx: &mut Context<Self>) {
        let everything = 0..self.buffer.text().len();
        self.buffer.replace(Some(everything), "");
        self.changed(window, cx);
    }

    fn erase_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.buffer.selection().is_empty() {
            if offset == self.buffer.cursor() {
                return;
            }
            self.buffer.select_to(offset);
        }
        self.insert("", window, cx);
    }

    fn vertical_target(&self, rows: f32) -> usize {
        let Some(layout) = &self.layout else {
            return self.buffer.cursor();
        };
        let position = layout.position(self.buffer.cursor());
        let target = position.y + layout.line_height * (rows + 0.5);
        if target < Pixels::ZERO {
            0
        } else if target > layout.height() {
            self.buffer.text().len()
        } else {
            layout.index(point(position.x, target))
        }
    }

    fn on_copy(&mut self, cx: &mut Context<Self>) {
        if self.is_hidden() {
            return;
        }
        if let Some(text) = self.buffer.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        self.layout.as_ref().map_or(0, |layout| {
            self.offset_of_shown(layout.index(position - layout.bounds.origin + self.scroll))
        })
    }

    /// How far the text can scroll down.
    fn max_scroll_y(&self) -> Pixels {
        self.layout.as_ref().map_or(Pixels::ZERO, |layout| {
            (layout.height() - layout.bounds.size.height).max(Pixels::ZERO)
        })
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height()).y;
        let target = (self.scroll.y - delta)
            .max(Pixels::ZERO)
            .min(self.max_scroll_y());
        if target != self.scroll.y {
            self.scroll.y = target;
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_disabled {
            return;
        }
        let index = self.index_at(event.position);
        match event.click_count {
            1 => {
                self.is_selecting = true;
                self.move_to(index, event.modifiers.shift, window, cx);
            }
            2 if !self.is_hidden() => {
                self.buffer.select(self.buffer.word_at(index));
                self.moved(window, cx);
            }
            _ => {
                let line = self.buffer.line_start(index)..self.buffer.line_end(index);
                self.buffer.select(line);
                self.moved(window, cx);
            }
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.move_to(self.index_at(event.position), true, window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let clears = self.kind == Kind::Search
            && event.keystroke.key == "escape"
            && !self.buffer.text().is_empty();
        if clears {
            self.clear(window, cx);
            cx.stop_propagation();
        }
        let steps = match event.keystroke.key.as_str() {
            "up" => 1.,
            "down" => -1.,
            _ => return,
        };
        if self.kind == Kind::Number && !self.is_disabled && !event.keystroke.modifiers.modified() {
            cx.stop_propagation();
            let text = self.number.stepped(self.buffer.text(), steps);
            self.buffer
                .replace(Some(0..self.buffer.text().len()), &text);
            self.changed(window, cx);
        }
    }

    fn reveal_button(&self, is_revealed: bool, cx: &mut Context<Self>) -> IconButton {
        let labels = Labels::get(cx);
        let label = if is_revealed {
            labels.hide_password.clone()
        } else {
            labels.show_password.clone()
        };
        IconButton::new("reveal", IconName::Eye, label)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Small)
            .toggled(is_revealed)
            .when(self.is_on_glass, IconButton::on_glass)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.kind = Kind::Password {
                    is_revealed: !is_revealed,
                };
                this.follows_caret = true;
                cx.notify();
            }))
    }

    fn trailing(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.is_loading {
            return Some(Loader::new().into_any_element());
        }
        if let Kind::Password { is_revealed } = self.kind
            && !self.is_disabled
        {
            let reveal = self.reveal_button(is_revealed, cx);
            return Some(div().mr(px(-6.)).child(reveal).into_any_element());
        }
        if let Some(suffix) = &self.suffix {
            return Some(suffix.clone().into_any_element());
        }
        if self.kind == Kind::Search && !self.buffer.text().is_empty() && !self.is_disabled {
            let label = Labels::get(cx).clear.clone();
            let clear = IconButton::new("clear", IconName::Close, label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.clear(window, cx);
                    window.focus(&this.focus_handle, cx);
                }));
            return Some(div().mr(px(-6.)).child(clear).into_any_element());
        }
        let shortcut = self.shortcut.clone()?;
        self.buffer
            .text()
            .is_empty()
            .then(|| shortcut.into_any_element())
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        // The platform may show or keep what it reads here.
        if self.is_hidden() {
            return None;
        }
        let range = self.buffer.to_utf8(range);
        adjusted_range.replace(self.buffer.to_utf16(range.clone()));
        Some(self.buffer.text()[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.buffer.to_utf16(self.buffer.selection()),
            reversed: self.buffer.is_reversed(),
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer.select(self.buffer.to_utf8(range));
        self.moved(window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text().encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer
            .marked()
            .map(|range| self.buffer.to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.unmark();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The platform types the character of Enter when no one stopped the key after Submit.
        let is_enter = matches!(text, "\n" | "\r");
        if is_enter && (self.sends_on_enter || !self.is_multiline()) {
            return;
        }
        let range = range.map(|range| self.buffer.to_utf8(range));
        let text = self.sanitize(text);
        self.buffer.replace(range, &text);
        self.changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|range| self.buffer.to_utf8(range));
        self.buffer.compose(range, text, selection);
        self.changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let range = self.buffer.to_utf8(range);
        let origin = bounds.origin - self.scroll;
        let start = layout.position(self.to_shown(range.start));
        let end = layout.position(self.to_shown(range.end));
        let width = if end.y == start.y {
            end.x - start.x
        } else {
            bounds.size.width - start.x
        };
        Some(Bounds::new(origin + start, size(width, layout.line_height)))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let index = self.index_at(point);
        Some(self.buffer.to_utf16(index..index).start)
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let is_focused = self.focus_handle.is_focused(window) && !self.is_disabled;
        let trailing = self.trailing(cx);
        let (ink, icon_ink, low_ink) = match (self.is_disabled, self.is_on_glass) {
            (true, false) => (theme.ink.disabled, theme.ink.disabled, theme.ink.disabled),
            (true, true) => {
                let ink = theme.glass.ink_low.opacity(0.55);
                (ink, ink, ink)
            }
            (false, true) => (
                theme.glass.ink_high,
                theme.glass.ink_mid,
                theme.glass.ink_low,
            ),
            (false, false) => (theme.ink.high, theme.ink.mid, theme.ink.low),
        };
        let is_invalid = self.is_invalid || self.has_wrong_number();
        let context = match (self.is_multiline(), self.sends_on_enter) {
            (true, true) => SENDING_CONTEXT,
            (true, false) => MULTILINE_CONTEXT,
            (false, _) => CONTEXT,
        };

        div()
            .id("input")
            .role(match self.kind {
                Kind::Line => Role::TextInput,
                Kind::Area { .. } => Role::MultilineTextInput,
                Kind::Search => Role::SearchInput,
                Kind::Password { .. } => Role::PasswordInput,
                Kind::Number => Role::NumberInput,
            })
            .aria_label(self.label.clone())
            .aria_value(self.shown_text())
            .when(!self.is_disabled, |input| {
                input
                    .key_context(context)
                    .track_focus(&self.focus_handle)
                    .cursor(CursorStyle::IBeam)
            })
            .when(self.is_disabled, |input| input.cursor_not_allowed())
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(|this, _: &Left, window, cx| {
                let selection = this.buffer.selection();
                let target = if selection.is_empty() {
                    this.buffer.previous_grapheme(selection.start)
                } else {
                    selection.start
                };
                this.move_to(target, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Right, window, cx| {
                let selection = this.buffer.selection();
                let target = if selection.is_empty() {
                    this.buffer.next_grapheme(selection.end)
                } else {
                    selection.end
                };
                this.move_to(target, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &WordLeft, window, cx| {
                this.move_to(this.previous_word(), false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &WordRight, window, cx| {
                this.move_to(this.next_word(), false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Up, window, cx| {
                this.move_to(this.vertical_target(-1.), false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Down, window, cx| {
                this.move_to(this.vertical_target(1.), false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &LineStart, window, cx| {
                let target = this.buffer.line_start(this.buffer.cursor());
                this.move_to(target, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &LineEnd, window, cx| {
                let target = this.buffer.line_end(this.buffer.cursor());
                this.move_to(target, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
                let target = this.buffer.previous_grapheme(this.buffer.cursor());
                this.move_to(target, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
                let target = this.buffer.next_grapheme(this.buffer.cursor());
                this.move_to(target, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectWordLeft, window, cx| {
                this.move_to(this.previous_word(), true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, window, cx| {
                this.move_to(this.next_word(), true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectUp, window, cx| {
                this.move_to(this.vertical_target(-1.), true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectDown, window, cx| {
                this.move_to(this.vertical_target(1.), true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLineStart, window, cx| {
                let target = this.buffer.line_start(this.buffer.cursor());
                this.move_to(target, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLineEnd, window, cx| {
                let target = this.buffer.line_end(this.buffer.cursor());
                this.move_to(target, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                this.buffer.select(0..this.buffer.text().len());
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Backspace, window, cx| {
                let target = this.buffer.previous_grapheme(this.buffer.cursor());
                this.erase_to(target, window, cx);
            }))
            .on_action(cx.listener(|this, _: &BackspaceWord, window, cx| {
                this.erase_to(this.previous_word(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &Delete, window, cx| {
                let target = this.buffer.next_grapheme(this.buffer.cursor());
                this.erase_to(target, window, cx);
            }))
            .on_action(cx.listener(|this, _: &DeleteWord, window, cx| {
                this.erase_to(this.next_word(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.on_copy(cx)))
            .on_action(cx.listener(|this, _: &Cut, window, cx| {
                if this.buffer.selected_text().is_some() && !this.is_hidden() {
                    this.on_copy(cx);
                    this.insert("", window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, window, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.insert(&text, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Undo, window, cx| {
                if this.buffer.undo() {
                    this.changed(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Redo, window, cx| {
                if this.buffer.redo() {
                    this.changed(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &NewLine, window, cx| this.insert("\n", window, cx)))
            .on_action(cx.listener(|this, _: &Submit, _, cx| {
                // Enter then accepts the word that an input method is composing.
                if this.buffer.marked().is_some() {
                    return;
                }
                cx.emit(InputEvent::Submitted);
                // A surface around the field may also listen to Enter.
                cx.propagate();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_scroll(cx.listener(Self::on_scroll))
            .flex()
            .items_center()
            .gap(space::S2)
            .w_full()
            .text_color(ink)
            .when(!self.is_bare, |input| {
                let (ring, rest) = if self.is_on_glass {
                    (theme.glass.focus_ring, theme.glass.line_control)
                } else {
                    (theme.focus.ring, theme.line.control)
                };
                let line = match (self.is_disabled, is_invalid, is_focused) {
                    (true, _, _) => inner_line(theme.line.strong, px(1.)),
                    (false, _, true) => inner_line(ring, px(2.)),
                    (false, true, false) => inner_line(theme.state.danger.mark, px(2.)),
                    (false, false, false) => inner_line(rest, px(1.)),
                };
                let hover_line = inner_line(icon_ink, px(1.));
                input
                    .text_body()
                    .px(space::S2)
                    .rounded(radius::CONTROL)
                    .when(!self.is_on_glass, |input| {
                        input.bg(if self.is_disabled {
                            theme.surface.disabled
                        } else {
                            theme.surface.well
                        })
                    })
                    .shadow(vec![line])
                    .when(!self.is_disabled && !is_invalid && !is_focused, |input| {
                        input.hover(move |style| style.shadow(vec![hover_line]))
                    })
            })
            .map(|input| match self.kind {
                Kind::Area { .. } => input
                    .items_start()
                    .when(!self.is_bare, |input| input.py(px(6.))),
                _ => input.h(sizes::CONTROL),
            })
            .children(
                self.icon
                    .filter(|_| !self.is_bare)
                    .map(|icon| Icon::new(icon).color(icon_ink)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(TextElement {
                        input: cx.entity(),
                        placeholder_color: low_ink,
                        accent: ink,
                    }),
            )
            .children(
                trailing.map(|trailing| div().flex_none().text_color(low_ink).child(trailing)),
            )
    }
}

struct ShapedParagraph {
    start: usize,
    top: Pixels,
    line: WrappedLine,
}

/// Where each character was drawn in the last frame.
struct TextLayout {
    bounds: Bounds<Pixels>,
    line_height: Pixels,
    paragraphs: Vec<ShapedParagraph>,
}

impl TextLayout {
    fn height(&self) -> Pixels {
        self.paragraphs.last().map_or(self.line_height, |last| {
            last.top + last.line.size(self.line_height).height
        })
    }

    fn position(&self, index: usize) -> Point<Pixels> {
        self.paragraphs
            .iter()
            .rev()
            .find(|paragraph| paragraph.start <= index)
            .and_then(|paragraph| {
                let index = (index - paragraph.start).min(paragraph.line.len());
                let position = paragraph.line.position_for_index(index, self.line_height)?;
                Some(position + point(px(0.), paragraph.top))
            })
            .unwrap_or_default()
    }

    fn index(&self, position: Point<Pixels>) -> usize {
        let y = position.y.max(px(0.));
        self.paragraphs
            .iter()
            .rev()
            .find(|paragraph| paragraph.top <= y)
            .map_or(0, |paragraph| {
                let last_row = paragraph.line.size(self.line_height).height - px(1.);
                let local = point(position.x, (y - paragraph.top).min(last_row));
                let index = paragraph
                    .line
                    .closest_index_for_position(local, self.line_height)
                    .unwrap_or_else(|nearest| nearest);
                paragraph.start + index
            })
    }

    /// One rectangle per visual row of the selection, relative to the text origin.
    fn selection_rows(&self, selection: &Range<usize>) -> Vec<Bounds<Pixels>> {
        let start = self.position(selection.start);
        let end = self.position(selection.end);
        let rows = ((end.y - start.y) / self.line_height).round() as usize;
        (0..=rows)
            .map(|row| {
                let left = if row == 0 { start.x } else { px(0.) };
                let right = if row == rows {
                    end.x
                } else {
                    self.bounds.size.width
                };
                Bounds::new(
                    point(left, start.y + self.line_height * row as f32),
                    size((right - left).max(px(0.)), self.line_height),
                )
            })
            .collect()
    }
}

struct TextElement {
    input: Entity<TextInput>,
    placeholder_color: Hsla,
    accent: Hsla,
}

struct TextPrepaint {
    layout: TextLayout,
    scroll: Point<Pixels>,
    selection: Vec<PaintQuad>,
    caret: Option<PaintQuad>,
}

fn shape(
    text: SharedString,
    color: Hsla,
    marked: Option<Range<usize>>,
    wrap_width: Option<Pixels>,
    style: &TextStyle,
    window: &Window,
) -> Vec<ShapedParagraph> {
    let run = |len: usize, is_marked: bool| TextRun {
        len,
        font: style.font(),
        color,
        background_color: None,
        underline: is_marked.then_some(UnderlineStyle {
            color: Some(color),
            thickness: px(1.),
            wavy: false,
        }),
        strikethrough: None,
    };
    let runs = match marked {
        Some(marked) => vec![
            run(marked.start, false),
            run(marked.len(), true),
            run(text.len() - marked.end, false),
        ],
        None => vec![run(text.len(), false)],
    };
    let font_size = style.font_size.to_pixels(window.rem_size());
    // Shaping fails only when the font cannot be loaded; the field is then drawn empty.
    let lines = window
        .text_system()
        .shape_text(text, font_size, &runs, wrap_width, None)
        .unwrap_or_default();
    let line_height = style.line_height_in_pixels(window.rem_size());
    let mut start = 0;
    let mut top = Pixels::ZERO;
    lines
        .into_iter()
        .map(|line| {
            let paragraph = ShapedParagraph { start, top, line };
            start += paragraph.line.len() + 1;
            top += paragraph.line.size(line_height).height;
            paragraph
        })
        .collect()
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = TextPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let line_height = window.line_height();
        let input = self.input.read(cx);
        let Kind::Area { rows, max_rows } = input.kind else {
            style.size.height = line_height.into();
            return (window.request_layout(style, [], cx), ());
        };
        let text = input.buffer.text().clone();
        let color = self.accent;
        let text_style = window.text_style();
        let layout_id =
            window.request_measured_layout(style, move |known, available, window, _| {
                let width = known.width.or(match available.width {
                    gpui::AvailableSpace::Definite(width) => Some(width),
                    _ => None,
                });
                let height = shape(text.clone(), color, None, width, &text_style, window)
                    .last()
                    .map_or(line_height, |last| {
                        last.top + last.line.size(line_height).height
                    });
                let height = max_rows.map_or(height, |rows| height.min(line_height * rows as f32));
                size(
                    width.unwrap_or_default(),
                    height.max(line_height * rows as f32),
                )
            });
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let text = input.shown_text();
        let to_shown = |range: Range<usize>| input.to_shown(range.start)..input.to_shown(range.end);
        let wrap_width = input.is_multiline().then_some(bounds.size.width);
        let (text, color, marked) = if text.is_empty() {
            (input.placeholder.clone(), self.placeholder_color, None)
        } else {
            (text, self.accent, input.buffer.marked().map(to_shown))
        };
        let style = window.text_style();
        let paragraphs = shape(text, color, marked, wrap_width, &style, window);
        let layout = TextLayout {
            bounds,
            line_height: window.line_height(),
            paragraphs,
        };

        let caret = layout.position(input.to_shown(input.buffer.cursor()));
        let scroll = if input.is_multiline() {
            let mut scroll = input.scroll.y;
            if input.follows_caret {
                scroll = scroll
                    .min(caret.y)
                    .max(caret.y + layout.line_height - bounds.size.height);
            }
            let max = (layout.height() - bounds.size.height).max(Pixels::ZERO);
            point(px(0.), scroll.max(Pixels::ZERO).min(max))
        } else {
            let visible = bounds.size.width - CARET_WIDTH;
            let scroll = input.scroll.x.min(caret.x).max(caret.x - visible);
            point(scroll.max(Pixels::ZERO), px(0.))
        };
        let origin = bounds.origin - scroll;
        let selection = to_shown(input.buffer.selection());
        let is_focused = input.focus_handle.is_focused(window);
        let selection = if selection.is_empty() || !is_focused {
            Vec::new()
        } else {
            layout
                .selection_rows(&selection)
                .into_iter()
                .map(|row| fill(row + origin, self.accent.opacity(SELECTION_ALPHA)))
                .collect()
        };
        let caret = (is_focused && selection.is_empty()).then(|| {
            let caret = Bounds::new(origin + caret, size(CARET_WIDTH, layout.line_height));
            fill(caret, self.accent)
        });
        TextPrepaint {
            layout,
            scroll,
            selection,
            caret,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.input.read(cx);
        if !input.is_disabled {
            let focus_handle = input.focus_handle.clone();
            window.handle_input(
                &focus_handle,
                ElementInputHandler::new(bounds, self.input.clone()),
                cx,
            );
        }
        for row in prepaint.selection.drain(..) {
            window.paint_quad(row);
        }
        let origin = bounds.origin - prepaint.scroll;
        let line_height = prepaint.layout.line_height;
        for paragraph in &prepaint.layout.paragraphs {
            let origin = origin + point(px(0.), paragraph.top);
            // Painting fails only when a glyph cannot be rasterized: it is then left blank.
            let _ = paragraph
                .line
                .paint(origin, line_height, TextAlign::Left, None, window, cx);
        }
        if let Some(caret) = prepaint.caret.take() {
            window.paint_quad(caret);
        }

        let scroll = prepaint.scroll;
        let layout = TextLayout {
            bounds,
            line_height,
            paragraphs: std::mem::take(&mut prepaint.layout.paragraphs),
        };
        self.input.update(cx, |input, _| {
            input.scroll = scroll;
            input.follows_caret = false;
            // The placeholder is not editable text: a click on it goes to the start.
            input.layout = (!input.buffer.text().is_empty()).then_some(layout);
        });
    }
}

/// The label above a control, and the help or error under it.
#[derive(IntoElement)]
pub struct Field {
    label: SharedString,
    control: gpui::AnyElement,
    help: Option<SharedString>,
    error: Option<SharedString>,
}

impl Field {
    pub fn new(label: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self {
            label: label.into(),
            control: control.into_any_element(),
            help: None,
            error: None,
        }
    }

    #[must_use]
    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Replaces the help. Also mark the control as invalid, to thicken its outline.
    #[must_use]
    pub fn error(mut self, error: impl Into<Option<SharedString>>) -> Self {
        self.error = error.into();
        self
    }
}

impl RenderOnce for Field {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let message = match (self.error, self.help) {
            (Some(error), _) => Some(
                error_message(error)
                    .text_color(theme.state.danger.ink)
                    .into_any_element(),
            ),
            (None, Some(help)) => Some(
                div()
                    .text_note()
                    .text_color(theme.ink.low)
                    .child(help)
                    .into_any_element(),
            ),
            (None, None) => None,
        };
        div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .w_full()
            .child(
                div()
                    .text_label()
                    .text_color(theme.ink.mid)
                    .child(self.label),
            )
            .child(self.control)
            .children(message)
    }
}

pub(crate) fn error_message(message: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .gap(px(6.))
        .text_note()
        .child(Icon::new(IconName::Danger))
        .child(message.into())
}
