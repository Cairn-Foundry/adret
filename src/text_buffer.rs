//! Editable text with a selection, an IME composition and an undo history.

use std::ops::Range;

use gpui::SharedString;
use unicode_segmentation::UnicodeSegmentation;

const HISTORY_LIMIT: usize = 200;

#[derive(Debug, Clone, PartialEq)]
struct Snapshot {
    text: SharedString,
    selection: Range<usize>,
}

/// All offsets are UTF-8 byte offsets on grapheme boundaries, unless named otherwise.
#[derive(Debug, Default)]
pub(crate) struct TextBuffer {
    text: SharedString,
    selection: Range<usize>,
    is_reversed: bool,
    marked: Option<Range<usize>>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl TextBuffer {
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn is_reversed(&self) -> bool {
        self.is_reversed
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    pub fn unmark(&mut self) {
        self.marked = None;
    }

    pub fn selected_text(&self) -> Option<&str> {
        (!self.selection.is_empty()).then(|| &self.text[self.selection.clone()])
    }

    /// The end of the selection that moves.
    pub fn cursor(&self) -> usize {
        if self.is_reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    /// Replace everything, and forget the history.
    pub fn reset(&mut self, text: SharedString) {
        let end = text.len();
        *self = Self {
            text,
            selection: end..end,
            ..Self::default()
        };
    }

    pub fn move_to(&mut self, offset: usize) {
        self.selection = offset..offset;
        self.is_reversed = false;
    }

    pub fn select_to(&mut self, offset: usize) {
        let anchor = if self.is_reversed {
            self.selection.end
        } else {
            self.selection.start
        };
        self.is_reversed = offset < anchor;
        self.selection = offset.min(anchor)..offset.max(anchor);
    }

    pub fn select(&mut self, range: Range<usize>) {
        self.selection = range;
        self.is_reversed = false;
    }

    /// Insert `text` over `range`, or over the composition, or over the selection.
    pub fn replace(&mut self, range: Option<Range<usize>>, text: &str) {
        if self.marked.is_none() {
            self.remember();
        }
        let range = self.splice(range, text);
        self.marked = None;
        self.move_to(range.end);
    }

    /// Insert text that the input method is still composing.
    ///
    /// `selection` is relative to the inserted text, in UTF-16 units.
    pub fn compose(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
    ) {
        if self.marked.is_none() {
            self.remember();
        }
        let inserted = self.splice(range, text);
        self.selection = selection.map_or(inserted.end..inserted.end, |selection| {
            let start = inserted.start + utf8_offset(text, selection.start);
            let end = inserted.start + utf8_offset(text, selection.end);
            start..end.max(start)
        });
        self.is_reversed = false;
        self.marked = (!text.is_empty()).then_some(inserted);
    }

    fn splice(&mut self, range: Option<Range<usize>>, text: &str) -> Range<usize> {
        let range = range
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone());
        let before = &self.text[..range.start];
        let after = &self.text[range.end..];
        self.text = format!("{before}{text}{after}").into();
        range.start..range.start + text.len()
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            selection: self.selection.clone(),
        }
    }

    fn remember(&mut self) {
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(self.snapshot());
        self.redo.clear();
    }

    /// Returns whether there was something to undo.
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.snapshot());
        self.restore(snapshot);
        true
    }

    /// Returns whether there was something to redo.
    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.snapshot());
        self.restore(snapshot);
        true
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.text = snapshot.text;
        self.selection = snapshot.selection;
        self.is_reversed = false;
        self.marked = None;
    }

    pub fn previous_grapheme(&self, offset: usize) -> usize {
        self.text[..offset]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    pub fn next_grapheme(&self, offset: usize) -> usize {
        self.text[offset..]
            .graphemes(true)
            .next()
            .map_or(self.text.len(), |grapheme| offset + grapheme.len())
    }

    pub fn previous_word(&self, offset: usize) -> usize {
        self.text[..offset]
            .unicode_word_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    pub fn next_word(&self, offset: usize) -> usize {
        self.text[offset..]
            .unicode_word_indices()
            .next()
            .map_or(self.text.len(), |(index, word)| offset + index + word.len())
    }

    /// The word, or the run of other characters, around `offset`.
    pub fn word_at(&self, offset: usize) -> Range<usize> {
        self.text
            .split_word_bound_indices()
            .map(|(index, word)| index..index + word.len())
            .find(|range| offset < range.end)
            .unwrap_or(self.text.len()..self.text.len())
    }

    pub fn line_start(&self, offset: usize) -> usize {
        self.text[..offset].rfind('\n').map_or(0, |index| index + 1)
    }

    pub fn line_end(&self, offset: usize) -> usize {
        self.text[offset..]
            .find('\n')
            .map_or(self.text.len(), |index| offset + index)
    }

    pub fn to_utf16(&self, range: Range<usize>) -> Range<usize> {
        let offset = |end: usize| self.text[..end].encode_utf16().count();
        offset(range.start)..offset(range.end)
    }

    pub fn to_utf8(&self, range: Range<usize>) -> Range<usize> {
        let start = utf8_offset(&self.text, range.start);
        start..utf8_offset(&self.text, range.end).max(start)
    }
}

fn utf8_offset(text: &str, utf16_offset: usize) -> usize {
    let mut units = 0;
    for (index, character) in text.char_indices() {
        if units >= utf16_offset {
            return index;
        }
        units += character.len_utf16();
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(text: &'static str) -> TextBuffer {
        let mut buffer = TextBuffer::default();
        buffer.reset(text.into());
        buffer
    }

    #[test]
    fn moves_over_whole_graphemes() {
        // An "e" followed by a combining acute accent is one grapheme of three bytes.
        let buffer = buffer("ae\u{301}b");
        assert_eq!(buffer.next_grapheme(1), 4);
        assert_eq!(buffer.previous_grapheme(4), 1);
        assert_eq!(buffer.previous_grapheme(0), 0);
        assert_eq!(buffer.next_grapheme(5), 5);
    }

    #[test]
    fn selection_can_cross_its_anchor() {
        let mut buffer = buffer("abcdef");
        buffer.move_to(3);
        buffer.select_to(5);
        buffer.select_to(1);
        assert_eq!(buffer.selection(), 1..3);
        assert_eq!(buffer.cursor(), 1);
    }

    #[test]
    fn converts_offsets_around_surrogate_pairs() {
        let buffer = buffer("a\u{1F600}b");
        assert_eq!(buffer.to_utf16(5..6), 3..4);
        assert_eq!(buffer.to_utf8(3..4), 5..6);
    }

    #[test]
    fn composition_is_undone_as_one_edit() {
        let mut buffer = buffer("x");
        buffer.compose(None, "n", None);
        buffer.compose(None, "ni", Some(1..2));
        assert_eq!(buffer.selection(), 2..3);
        buffer.replace(None, "\u{4F60}");
        assert_eq!(buffer.text().as_ref(), "x\u{4F60}");
        assert!(buffer.undo());
        assert_eq!(buffer.text().as_ref(), "x");
        assert!(buffer.redo());
        assert_eq!(buffer.text().as_ref(), "x\u{4F60}");
    }

    #[test]
    fn word_moves_skip_punctuation() {
        let buffer = buffer("one, two");
        assert_eq!(buffer.previous_word(8), 5);
        assert_eq!(buffer.previous_word(5), 0);
        assert_eq!(buffer.next_word(3), 8);
        assert_eq!(buffer.word_at(6), 5..8);
    }
}
