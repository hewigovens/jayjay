use std::sync::Arc;

use gpui::{App, Context};
use jayjay_core::diff::{FilePosition, FindMatch};

use super::RepoWindow;
use crate::diff::{FindHighlights, FindMatchIndex, FindResults};
use crate::ui::input::{LineBreaks, LineInput};

#[derive(Default)]
pub(crate) struct FindState {
    pub(crate) query: Option<LineInput>,
    results: Option<Arc<FindResults>>,
    pub(crate) current: FindMatchIndex,
    /// Where the current match starts, or the last one did when the edited query has none.
    place: Option<FilePosition>,
}

impl FindState {
    pub(super) fn clear_matches(&mut self) {
        self.results = None;
        self.current = FindMatchIndex::FIRST;
        self.place = None;
    }

    fn current_match(&self) -> Option<&FindMatch> {
        self.results.as_ref()?.get(self.current)
    }

    fn go_to(&mut self, index: FindMatchIndex) {
        self.current = index;
        if let Some(found) = self.current_match() {
            self.place = Some(found.start());
        }
    }

    pub(super) fn highlights(&self) -> Option<FindHighlights> {
        Some(FindHighlights {
            results: self.results.clone()?,
            current: self.current,
        })
    }

    fn matches(&self) -> &[FindMatch] {
        self.results
            .as_ref()
            .map_or(&[], |results| results.matches())
    }

    /// Editing the query stays at the current match, or moves on to the next; another diff starts over unless it has the same matches.
    fn show_results(&mut self, results: Arc<FindResults>) {
        let current = match &self.results {
            Some(previous) if previous.query() != results.query() => self
                .place
                .map_or(FindMatchIndex::FIRST, |place| results.first_from(place)),
            Some(previous)
                if !results.matches().is_empty() && previous.matches() == results.matches() =>
            {
                self.current
            }
            _ => {
                self.place = None;
                FindMatchIndex::FIRST
            }
        };
        self.results = Some(results);
        self.go_to(current);
    }
}

impl RepoWindow {
    pub(crate) fn find_input(view: &mut Self) -> Option<&mut LineInput> {
        view.find.query.as_mut()
    }

    pub fn open_find(&mut self, cx: &mut Context<Self>) {
        self.find.query = Some(LineInput::with_line_breaks(LineBreaks::Kept));
        self.find.clear_matches();
        LineInput::show_for_owner(self, cx, Self::find_input);
        cx.notify();
    }

    pub(crate) fn close_find(&mut self, cx: &mut Context<Self>) {
        LineInput::hide_for_owner(self, cx, Self::find_input);
        self.find.query = None;
        self.find.clear_matches();
    }

    pub(super) fn recompute_find_matches(&mut self, cx: &App) {
        let query = self.find.query.as_ref().map(LineInput::text);
        let Some((query, diff)) = query.zip(self.vm.read(cx).shown.diff()) else {
            self.find.clear_matches();
            return;
        };
        if self
            .find
            .results
            .as_ref()
            .is_some_and(|results| results.is_for(diff) && results.query() == query)
        {
            return;
        }
        let display_lines = self.diff.wrap_cache.borrow_mut().display_lines(diff);
        let results = FindResults::new(diff.clone(), &display_lines, query);
        self.find.show_results(Arc::new(results));
    }

    fn jump_to_current_match(&mut self, cx: &mut Context<Self>) {
        if let Some(start) = self.find.current_match().map(FindMatch::start) {
            if self.folds_selected_file(cx) {
                self.diff.stack.solo = true;
                cx.notify();
            }
            self.scroll_diff_to(start, cx);
        }
    }

    pub fn find_advance(&mut self, prev: bool, cx: &mut Context<Self>) {
        let results = self.find.results.as_ref();
        let Some(results) = results.filter(|results| !results.matches().is_empty()) else {
            cx.notify();
            return;
        };
        let next = if prev {
            results.before(self.find.current)
        } else {
            results.after(self.find.current)
        };
        self.find.go_to(next);
        self.jump_to_current_match(cx);
        cx.notify();
    }

    pub(super) fn handle_find_key(
        &mut self,
        ev: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.find.query.is_none() {
            return false;
        }
        let key = ev.keystroke.key.as_str();
        let m = &ev.keystroke.modifiers;

        match key {
            "escape" => self.close_find(cx),
            "enter" | "f3" => self.find_advance(m.shift, cx),
            _ => self.handle_find_line_edit_key(ev, cx),
        }
        true
    }

    fn handle_find_line_edit_key(&mut self, ev: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        let Some(query) = self.find.query.as_mut() else {
            return;
        };
        let result = query.handle_key(ev, cx);
        if !result.handled {
            return;
        }
        if result.changed {
            self.find_query_edited(cx);
        }
        LineInput::show_for_owner(self, cx, Self::find_input);
        cx.notify();
    }

    pub(crate) fn find_query_edited(&mut self, cx: &mut Context<Self>) {
        self.recompute_find_matches(cx);
        self.jump_to_current_match(cx);
    }

    pub fn find_match_count(&self) -> usize {
        self.find.matches().len()
    }

    pub fn find_current_match(&self) -> usize {
        self.find.current.index()
    }

    pub fn find_query_text(&self) -> Option<&str> {
        self.find.query.as_ref().map(LineInput::text)
    }
}

#[cfg(test)]
mod tests {
    use jayjay_core::diff::{FileDiff, compute_file_diff};

    use super::*;

    fn results(diff: &Arc<FileDiff>, query: &str) -> Arc<FindResults> {
        Arc::new(FindResults::new(diff.clone(), &diff.lines, query))
    }

    #[test]
    fn an_occurrence_that_starts_earlier_after_an_edit_is_still_the_current_one() {
        for (text, query, edited) in [
            ("charge\ncharge\n", "arge", "harge"),
            ("aaab\naaab\n", "aab", "aa"),
            ("{\n  a\n}\n{\n  a\n}\n", "a\n}", "{\n  a\n}"),
            ("{\n  a\n}\n{\n  a\n}\n", "\n  a", "{\n  a"),
        ] {
            let diff = Arc::new(compute_file_diff("a.txt", "", text, false));
            let mut find = FindState::default();
            find.show_results(results(&diff, query));
            find.show_results(results(&diff, edited));
            assert_eq!(find.matches().len(), 2);
            assert_eq!(find.current, FindMatchIndex::FIRST, "{query} to {edited}");
        }
    }

    #[test]
    fn a_place_kept_through_a_typo_does_not_carry_over_to_another_diff() {
        let diff = |path| Arc::new(compute_file_diff(path, "", "needle\nneedle\n", false));
        let (first, second) = (diff("a.txt"), diff("b.txt"));
        let mut find = FindState::default();
        find.show_results(results(&first, "needle"));
        find.go_to(find.results.as_ref().unwrap().after(find.current));
        assert_eq!(find.current.number(), 2);

        find.show_results(results(&first, "needles"));
        find.show_results(results(&second, "needles"));
        find.show_results(results(&second, "needle"));
        assert_eq!(find.current, FindMatchIndex::FIRST);
    }
}
