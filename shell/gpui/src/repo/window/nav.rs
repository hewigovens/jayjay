use gpui::{Context, ScrollStrategy};

use super::{ActivePane, RepoWindow};
use crate::ui::navigation::{self, ListNav, ListNavKeys};

impl RepoWindow {
    pub(super) fn handle_nav_key(
        &mut self,
        ev: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.find.query.is_some() || self.focused_control.is_some() {
            return false;
        }
        if self.diff_edit_active() {
            return self.handle_diff_edit_nav_key(ev, cx);
        }
        if let Some(direction) = navigation::list_nav_from_key(ev, ListNavKeys::CONTENT_LIST) {
            self.move_selection(direction, cx);
            return true;
        }
        if self.handle_diff_page_key(ev, cx) {
            return true;
        }

        let m = &ev.keystroke.modifiers;
        if ev.keystroke.key == "a"
            && m.secondary(cx)
            && !m.alt
            && !m.shift
            && !(m.platform && m.control)
            && matches!(self.active_pane, ActivePane::FileColumn)
            && self.diff.selection.is_none()
        {
            return self.select_all_files(cx);
        }
        if m.platform || m.alt || m.control {
            return false;
        }
        if !m.modified() {
            match ev.keystroke.key.as_str() {
                "h" | "left" | "l" | "right" => {
                    let rightward = matches!(ev.keystroke.key.as_str(), "l" | "right");
                    if matches!(self.active_pane, ActivePane::Sidebar) {
                        if !self.select_across_lanes(rightward, cx)
                            && let Some(row) = self.vm.read(cx).selected
                        {
                            self.blink_lane_end(row, cx);
                        }
                    } else if !rightward && !self.layout.sidebar_hidden {
                        self.active_pane = ActivePane::Sidebar;
                        cx.notify();
                    }
                    return true;
                }
                _ => {}
            }
        }
        if ev.keystroke.key == "space" && matches!(self.active_pane, ActivePane::FileColumn) {
            self.toggle_reviewed_for_selected_files(cx);
            return true;
        }
        false
    }

    fn select_across_lanes(&mut self, rightward: bool, cx: &mut Context<Self>) -> bool {
        let vm = self.vm.read(cx);
        let Some(new) = vm
            .selected
            .filter(|_| vm.selected_change_indices().len() <= 1)
            .and_then(|row| vm.lane_across(row, rightward))
        else {
            return false;
        };
        self.select_change(new, cx);
        self.scrolls
            .changes
            .scroll_to_item(new, ScrollStrategy::Top);
        true
    }

    fn blink_lane_end(&mut self, row: usize, cx: &mut Context<Self>) {
        let blink = self.lane_end_blink.map_or(0, |(_, blink)| blink + 1);
        self.lane_end_blink = Some((row, blink));
        cx.notify();
    }

    fn move_selection(&mut self, direction: ListNav, cx: &mut Context<Self>) {
        match self.active_pane {
            ActivePane::Sidebar => {
                let vm = self.vm.read(cx);
                let selected = vm.selected;
                let new = match selected {
                    Some(row) => vm.lane_step(row, direction),
                    None => navigation::move_index(None, vm.graph.changes.len(), direction),
                };
                match (new, selected) {
                    (Some(new), _) if Some(new) != selected => {
                        self.select_change(new, cx);
                        self.scrolls
                            .changes
                            .scroll_to_item(new, ScrollStrategy::Top);
                    }
                    (None, Some(row)) => self.blink_lane_end(row, cx),
                    _ => {}
                }
            }
            ActivePane::FileColumn => self.move_file_selection(direction, cx),
        }
    }

    fn move_file_selection(&mut self, direction: ListNav, cx: &mut Context<Self>) {
        let tree_mode = crate::app::config::current(cx).diff.tree_file_list;
        if tree_mode {
            self.move_file_selection_tree(direction, cx);
            return;
        }
        let (show_review, change_id) = self.review_file_context(cx);
        let vm = self.vm.read(cx);
        let (files, selected_file_ix) = (vm.files.clone(), vm.selected_file_ix);
        let visible = files
            .map(|files| self.visible_indices(&files, change_id.as_deref(), show_review, cx))
            .unwrap_or_default();
        let current = selected_file_ix.and_then(|ix| visible.iter().position(|v| *v == ix));
        if let Some(new_row) = navigation::move_index(current, visible.len(), direction) {
            let new = visible[new_row];
            self.diff.stack.solo = true;
            if Some(new) != selected_file_ix {
                self.select_file(new, cx);
            }
            self.scrolls
                .files
                .scroll_to_item(new_row, ScrollStrategy::Top);
        }
    }

    fn move_file_selection_tree(&mut self, direction: ListNav, cx: &mut Context<Self>) {
        let (show_review, change_id) = self.review_file_context(cx);
        let vm = self.vm.read(cx);
        let Some(hunks) = vm.files.clone() else {
            return;
        };
        let selected_hunk = vm.selected_file_ix;
        let visible_indices = self.visible_indices(&hunks, change_id.as_deref(), show_review, cx);
        if visible_indices.is_empty() {
            return;
        }
        let visible_indices = std::sync::Arc::new(visible_indices);
        let tree = self.file_tree_cache.borrow_mut().visible(
            &hunks,
            &visible_indices,
            &self.collapsed_dirs,
        );
        let selected_visible_hunk =
            selected_hunk.and_then(|ix| visible_indices.iter().position(|v| *v == ix));
        let Some((row, visible_hunk)) = next_tree_file(&tree, selected_visible_hunk, direction)
        else {
            return;
        };
        let Some(hunk) = visible_indices.get(visible_hunk).copied() else {
            return;
        };
        self.diff.stack.solo = true;
        if Some(hunk) != selected_hunk {
            self.select_file(hunk, cx);
        }
        self.file_tree_cache.borrow_mut().scroll_to_top(row);
    }
}

/// Returns `(visible row index, hunk index)` — the row differs from the hunk index when a directory row precedes the file. A hidden selection lands on the first file.
fn next_tree_file(
    tree: &[jayjay_core::FileTreeEntry],
    selected_hunk: Option<usize>,
    direction: ListNav,
) -> Option<(usize, usize)> {
    let files: Vec<(usize, usize)> = tree
        .iter()
        .enumerate()
        .filter_map(|(row, e)| e.hunk_index.map(|h| (row, h as usize)))
        .collect();
    if files.is_empty() {
        return None;
    }
    let current = selected_hunk.and_then(|h| files.iter().position(|(_, hunk)| *hunk == h));
    let next = match current {
        Some(pos) => navigation::move_index(Some(pos), files.len(), direction)?,
        None => 0,
    };
    Some(files[next])
}

#[cfg(test)]
mod tests {
    use super::*;
    use jayjay_core::FileTreeEntry;

    fn dir(path: &str) -> FileTreeEntry {
        FileTreeEntry {
            name: path.into(),
            path: path.into(),
            depth: 0,
            hunk_index: None,
        }
    }

    fn file(path: &str, hunk: u32) -> FileTreeEntry {
        FileTreeEntry {
            name: path.into(),
            path: path.into(),
            depth: 1,
            hunk_index: Some(hunk),
        }
    }

    fn sample() -> Vec<FileTreeEntry> {
        vec![
            dir("src"),
            file("a.rs", 0),
            file("b.rs", 1),
            file("z.txt", 2),
        ]
    }

    #[test]
    fn next_returns_visible_row_not_hunk_index() {
        assert_eq!(
            next_tree_file(&sample(), Some(0), ListNav::Next),
            Some((2, 1))
        );
    }

    #[test]
    fn previous_steps_back_over_visible_files() {
        assert_eq!(
            next_tree_file(&sample(), Some(2), ListNav::Previous),
            Some((2, 1))
        );
    }

    #[test]
    fn skips_files_hidden_under_collapsed_dir() {
        let tree = vec![dir("src"), file("z.txt", 2)];
        assert_eq!(next_tree_file(&tree, Some(0), ListNav::Next), Some((1, 2)));
        assert_eq!(next_tree_file(&tree, Some(2), ListNav::Next), Some((1, 2)));
    }

    #[test]
    fn no_files_yields_none() {
        assert_eq!(next_tree_file(&[dir("src")], Some(0), ListNav::Next), None);
    }
}
