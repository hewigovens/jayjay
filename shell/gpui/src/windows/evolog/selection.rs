use std::sync::Arc;

use gpui::{Context, Modifiers};
use jayjay_core::{EvologEntry, EvologRow, evolog_rows};

use super::EvologView;
use crate::ui::selection::click_from_modifiers;

impl EvologView {
    pub(super) fn displayed_rows(&self) -> Vec<EvologRow> {
        let Some(entries) = self.entries.as_deref() else {
            return Vec::new();
        };
        let expanded: Vec<_> = (0u32..)
            .zip(entries)
            .filter(|(_, entry)| self.expanded_versions.contains(&entry.commit_id.id))
            .map(|(index, _)| index)
            .collect();
        evolog_rows(entries, self.hide_snapshots, &expanded)
    }

    pub(super) fn set_hide_snapshots(&mut self, hide: bool, cx: &mut Context<Self>) {
        if self.hide_snapshots == hide {
            return;
        }
        let previous_endpoints = self.selected_endpoints();
        self.hide_snapshots = hide;
        if hide {
            self.expanded_versions.clear();
            let rows = self.displayed_rows();
            let entries = self.entries.as_deref().map_or(&[][..], Vec::as_slice);
            self.selection.retarget(|id| {
                let index = entries.iter().position(|entry| entry.commit_id.id == id)?;
                rows.iter()
                    .find(|row| row.contains(index as u32))
                    .map(|row| entries[row.start as usize].commit_id.id.clone())
            });
        }
        if previous_endpoints != self.selected_endpoints() {
            self.load_interdiff(cx);
        }
        cx.notify();
    }

    pub fn select_version(&mut self, index: usize, modifiers: Modifiers, cx: &mut Context<Self>) {
        let rows = self.displayed_rows();
        let Some((entries, row)) = self
            .entries
            .as_deref()
            .zip(rows.iter().find(|row| row.start as usize == index))
        else {
            return;
        };
        let version = |row: &EvologRow| entries[row.start as usize].commit_id.id.clone();
        let order: Vec<_> = rows.iter().map(version).collect();
        let selected = version(row);
        if row.is_collapsed_run() {
            self.expanded_versions.insert(selected.clone());
        }
        self.selection
            .apply_pair(click_from_modifiers(&modifiers, cx), selected, &order);
        self.comparison_reversed = false;
        self.load_interdiff(cx);
        cx.notify();
    }

    pub fn selected_version_indices(&self) -> Vec<usize> {
        self.entries
            .as_deref()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, entry)| self.selection.contains(&entry.commit_id.id))
            .map(|(index, _)| index)
            .collect()
    }

    /// A new version keeps the open comparison, so its diff stays on screen until the updated one arrives.
    pub(super) fn show_entries(&mut self, entries: Vec<EvologEntry>, cx: &mut Context<Self>) {
        let previous_endpoints = self.selected_endpoints();
        // The newest snapshot joins the collapsed run below it once a newer version exists.
        self.expanded_versions
            .extend(self.selection.selected.iter().cloned());
        self.selection
            .retain(|id| entries.iter().any(|entry| entry.commit_id.id == id));
        self.entries = Some(Arc::new(entries));
        if previous_endpoints != self.selected_endpoints() {
            self.refresh_interdiff(cx);
        }
    }

    pub fn selected_endpoints(&self) -> Option<(String, String)> {
        let (from, to) = self.chronological_endpoints()?;
        if self.comparison_reversed {
            Some((to, from))
        } else {
            Some((from, to))
        }
    }

    pub(super) fn can_reverse_comparison(&self) -> bool {
        self.chronological_endpoints()
            .is_some_and(|(from, to)| from != to)
    }

    pub(super) fn reverse_comparison(&mut self, cx: &mut Context<Self>) {
        if !self.can_reverse_comparison() {
            return;
        }
        self.comparison_reversed = !self.comparison_reversed;
        self.load_interdiff(cx);
        cx.notify();
    }

    fn chronological_endpoints(&self) -> Option<(String, String)> {
        let entries = self.entries.as_deref()?;
        let selected = self.selected_version_indices();
        let newest = *selected.first()?;
        let oldest = *selected.last()?;
        let from = entries.get(oldest)?.commit_id.id.clone();
        let to = if selected.len() > 1 {
            entries.get(newest)?.commit_id.id.clone()
        } else {
            entries.first()?.commit_id.id.clone()
        };
        Some((from, to))
    }
}
