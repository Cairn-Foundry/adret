//! The text field, the text area and the search field.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, KeyBinding, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, Role, SharedString,
    Style, TextAlign, TextRun, TextStyle, UTF16Selection, UnderlineStyle, Window, WrappedLine,
    actions, div, fill, point, prelude::*, px, relative, size,
};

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
        KeyBinding::new("enter", NewLine, multiline),
        KeyBinding::new("up", Up, multiline),
        KeyBinding::new("down", Down, multiline),
        KeyBinding::new("shift-up", SelectUp, multiline),
        KeyBinding::new("shift-down", SelectDown, multiline),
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
    Area { rows: usize },
    Search,
}

/// An editable text. Create it with `cx.new(|cx| TextInput::new("Title", cx))`.
pub struct TextInput {
    buffer: TextBuffer,
    kind: Kind,
    label: SharedString,
    placeholder: SharedString,
    icon: Option<IconName>,
    shortcut: Option<KeyCaps>,
    is_bare: bool,
    is_disabled: bool,
    is_loading: bool,
    is_invalid: bool,
    is_selecting: bool,
    scroll_x: Pixels,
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
        Self::with_kind(Kind::Area { rows: rows.max(1) }, label.into(), cx)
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
            is_bare: false,
            is_disabled: false,
            is_loading: false,
            is_invalid: false,
            is_selecting: false,
            scroll_x: Pixels::ZERO,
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

    /// No outline, no padding and glass colours, for a field inside a floating surface.
    #[must_use]
    pub(crate) fn bare(mut self) -> Self {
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

    fn moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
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
        if self.is_multiline() {
            text
        } else {
            text.replace('\n', " ")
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
        if let Some(text) = self.buffer.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        self.layout.as_ref().map_or(0, |layout| {
            layout.index(position - layout.bounds.origin + point(self.scroll_x, px(0.)))
        })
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
            2 => {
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
    }

    fn trailing(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.is_loading {
            return Some(Loader::new().into_any_element());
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
        let origin = bounds.origin - point(self.scroll_x, px(0.));
        let start = layout.position(range.start);
        let end = layout.position(range.end);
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
        let ink = match (self.is_disabled, self.is_bare) {
            (true, _) => theme.ink.disabled,
            (false, true) => theme.glass.ink_high,
            (false, false) => theme.ink.high,
        };
        let icon_ink = if self.is_disabled {
            theme.ink.disabled
        } else {
            theme.ink.mid
        };
        let context = if self.is_multiline() {
            MULTILINE_CONTEXT
        } else {
            CONTEXT
        };

        div()
            .id("input")
            .role(if self.is_multiline() {
                Role::MultilineTextInput
            } else {
                Role::TextInput
            })
            .aria_label(self.label.clone())
            .aria_value(self.buffer.text().clone())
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
                let target = this.buffer.previous_word(this.buffer.cursor());
                this.move_to(target, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &WordRight, window, cx| {
                let target = this.buffer.next_word(this.buffer.cursor());
                this.move_to(target, false, window, cx);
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
                let target = this.buffer.previous_word(this.buffer.cursor());
                this.move_to(target, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, window, cx| {
                let target = this.buffer.next_word(this.buffer.cursor());
                this.move_to(target, true, window, cx);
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
                let target = this.buffer.previous_word(this.buffer.cursor());
                this.erase_to(target, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Delete, window, cx| {
                let target = this.buffer.next_grapheme(this.buffer.cursor());
                this.erase_to(target, window, cx);
            }))
            .on_action(cx.listener(|this, _: &DeleteWord, window, cx| {
                let target = this.buffer.next_word(this.buffer.cursor());
                this.erase_to(target, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.on_copy(cx)))
            .on_action(cx.listener(|this, _: &Cut, window, cx| {
                if this.buffer.selected_text().is_some() {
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
            .on_action(cx.listener(|_, _: &Submit, _, cx| {
                cx.emit(InputEvent::Submitted);
                // A surface around the field may also listen to Enter.
                cx.propagate();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .flex()
            .items_center()
            .gap(space::S2)
            .w_full()
            .text_color(ink)
            .when(!self.is_bare, |input| {
                let line = match (self.is_disabled, self.is_invalid, is_focused) {
                    (true, _, _) => inner_line(theme.line.strong, px(1.)),
                    (false, _, true) => inner_line(theme.focus.ring, px(2.)),
                    (false, true, false) => inner_line(theme.state.danger.mark, px(2.)),
                    (false, false, false) => inner_line(theme.line.control, px(1.)),
                };
                let hover_line = inner_line(theme.ink.mid, px(1.));
                input
                    .text_body()
                    .px(space::S2)
                    .rounded(radius::CONTROL)
                    .bg(if self.is_disabled {
                        theme.surface.disabled
                    } else {
                        theme.surface.well
                    })
                    .shadow(vec![line])
                    .when(
                        !self.is_disabled && !self.is_invalid && !is_focused,
                        |input| input.hover(move |style| style.shadow(vec![hover_line])),
                    )
            })
            .map(|input| match self.kind {
                Kind::Area { .. } => input.items_start().py(px(6.)),
                Kind::Line | Kind::Search => input.h(sizes::CONTROL),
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
                        placeholder_color: if self.is_disabled {
                            theme.ink.disabled
                        } else if self.is_bare {
                            theme.glass.ink_low
                        } else {
                            theme.ink.low
                        },
                        accent: ink,
                    }),
            )
            .children(
                trailing
                    .map(|trailing| div().flex_none().text_color(theme.ink.low).child(trailing)),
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
    scroll_x: Pixels,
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
        let Kind::Area { rows } = input.kind else {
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
        let text = input.buffer.text().clone();
        let wrap_width = input.is_multiline().then_some(bounds.size.width);
        let (text, color, marked) = if text.is_empty() {
            (input.placeholder.clone(), self.placeholder_color, None)
        } else {
            (text, self.accent, input.buffer.marked())
        };
        let style = window.text_style();
        let paragraphs = shape(text, color, marked, wrap_width, &style, window);
        let layout = TextLayout {
            bounds,
            line_height: window.line_height(),
            paragraphs,
        };

        let caret = layout.position(input.buffer.cursor());
        let scroll_x = if input.is_multiline() {
            Pixels::ZERO
        } else {
            let visible = bounds.size.width - CARET_WIDTH;
            input
                .scroll_x
                .min(caret.x)
                .max(caret.x - visible)
                .max(Pixels::ZERO)
        };
        let origin = bounds.origin - point(scroll_x, px(0.));
        let selection = input.buffer.selection();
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
            scroll_x,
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
        let origin = bounds.origin - point(prepaint.scroll_x, px(0.));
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

        let scroll_x = prepaint.scroll_x;
        let layout = TextLayout {
            bounds,
            line_height,
            paragraphs: std::mem::take(&mut prepaint.layout.paragraphs),
        };
        self.input.update(cx, |input, _| {
            input.scroll_x = scroll_x;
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
