use std::ops::Range;

use super::super::{
    EditHistory, HistoryStep, TextSelection, TextSnapshot, next_boundary, next_word_boundary,
    previous_boundary, previous_word_boundary,
};
use super::line_breaks::LineBreaks;

#[derive(Debug, Default, Clone)]
pub struct LineEdit {
    pub(super) text: String,
    selection: TextSelection,
    history: EditHistory,
    line_breaks: LineBreaks,
}

impl LineEdit {
    pub(crate) fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            text,
            selection: TextSelection::at(end),
            ..Self::default()
        }
    }

    pub(crate) fn with_line_breaks(line_breaks: LineBreaks) -> Self {
        Self {
            line_breaks,
            ..Self::default()
        }
    }

    /// `text` from outside, with its line breaks as this field holds them.
    pub(crate) fn incoming_text(&self, text: &str) -> String {
        self.line_breaks.apply(text)
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub(crate) fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.move_to(self.text.len());
        self.history.clear();
    }

    pub(crate) fn cursor_offset(&self) -> usize {
        self.selection.cursor_offset()
    }

    pub(crate) fn selection_range(&self) -> Range<usize> {
        self.selection.range_owned()
    }

    pub(crate) fn selection_reversed(&self) -> bool {
        self.selection.is_reversed()
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        (!self.selection.is_empty()).then(|| self.text[self.selection.range().clone()].to_owned())
    }

    pub(super) fn select_all(&mut self) {
        self.selection.select_all(self.text.len());
    }

    pub(super) fn move_left(&mut self) {
        if self.selection.is_empty() {
            self.move_to(previous_boundary(&self.text, self.cursor_offset()));
        } else {
            self.move_to(self.selection.range().start);
        }
    }

    pub(super) fn move_right(&mut self) {
        if self.selection.is_empty() {
            self.move_to(next_boundary(&self.text, self.cursor_offset()));
        } else {
            self.move_to(self.selection.range().end);
        }
    }

    pub(super) fn move_word_left(&mut self) {
        if self.selection.is_empty() {
            self.move_to(previous_word_boundary(&self.text, self.cursor_offset()));
        } else {
            self.move_to(self.selection.range().start);
        }
    }

    pub(super) fn move_word_right(&mut self) {
        if self.selection.is_empty() {
            self.move_to(next_word_boundary(&self.text, self.cursor_offset()));
        } else {
            self.move_to(self.selection.range().end);
        }
    }

    pub(super) fn backspace(&mut self) -> bool {
        if self.selection.is_empty() {
            let prev = previous_boundary(&self.text, self.cursor_offset());
            if self.cursor_offset() == prev {
                return false;
            }
            self.select_to(prev);
        }
        self.replace_selection("");
        true
    }

    pub(super) fn delete(&mut self) -> bool {
        if self.selection.is_empty() {
            let next = next_boundary(&self.text, self.cursor_offset());
            if self.cursor_offset() == next {
                return false;
            }
            self.select_to(next);
        }
        self.replace_selection("");
        true
    }

    pub(super) fn delete_previous_word(&mut self) -> bool {
        if self.selection.is_empty() {
            let cursor = self.cursor_offset();
            let prev = previous_word_boundary(&self.text, cursor);
            if cursor == prev {
                return false;
            }
            self.select_to(prev);
        }
        self.replace_selection("");
        true
    }

    pub(super) fn delete_to_start(&mut self) -> bool {
        if self.selection.is_empty() {
            let cursor = self.cursor_offset();
            if cursor == 0 {
                return false;
            }
            self.select_to(0);
        }
        self.replace_selection("");
        true
    }

    pub(super) fn delete_to_end(&mut self) -> bool {
        if self.selection.is_empty() {
            let cursor = self.cursor_offset();
            if cursor == self.text.len() {
                return false;
            }
            self.select_to(self.text.len());
        }
        self.replace_selection("");
        true
    }

    pub(super) fn move_to(&mut self, offset: usize) {
        self.selection.move_to(offset, self.text.len());
    }

    pub(super) fn select_to(&mut self, offset: usize) {
        self.selection.select_to(offset, self.text.len());
    }

    pub(super) fn replace_selection(&mut self, replacement: &str) {
        let range = self.selection.range().clone();
        self.replace_range(range, replacement);
    }

    pub(crate) fn select_range(&mut self, range: Range<usize>) {
        self.selection = TextSelection::from_range(range, false, self.text.len());
    }

    pub(crate) fn replace_range(&mut self, range: Range<usize>, replacement: &str) {
        self.history.record(self.snapshot(), &range, replacement);
        self.replace_composing(range, replacement);
    }

    /// An IME composition's later updates and its commit belong to the undo step its first marked text recorded.
    pub(crate) fn replace_composing(&mut self, range: Range<usize>, replacement: &str) {
        self.text.replace_range(range.clone(), replacement);
        self.move_to(range.start + replacement.len());
    }

    pub(super) fn step_history(&mut self, step: HistoryStep) -> bool {
        let Some(snapshot) = self.history.step(step, self.snapshot()) else {
            return false;
        };
        self.text = snapshot.text;
        self.selection = snapshot.selection;
        true
    }

    fn snapshot(&self) -> TextSnapshot {
        TextSnapshot {
            text: self.text.clone(),
            selection: self.selection.clone(),
        }
    }
}
