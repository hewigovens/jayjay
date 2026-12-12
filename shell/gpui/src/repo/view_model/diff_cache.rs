use std::collections::{HashMap, HashSet, VecDeque};

use gpui::Task;

use super::LoadedDiff;

const BUDGET: usize = 64 * 1024 * 1024;

#[derive(Default)]
pub struct DiffCache {
    pub loaded: HashMap<String, LoadedDiff>,
    pub(super) preloads_in_flight: HashMap<String, Task<()>>,
    pub(super) load_failures: HashSet<String>,
    pub(super) next_preload: Option<usize>,
    selected: Option<String>,
    visible: HashSet<usize>,
    order: VecDeque<(String, usize)>,
    bytes: usize,
}

impl LoadedDiff {
    // Match SwiftUI's estimate for the rendered text and highlight spans in addition to the sources.
    fn estimated_bytes(&self) -> usize {
        self.old_content.as_deref().map_or(0, str::len)
            + self.new_content.as_deref().map_or(0, str::len)
            + self.diff.lines.len().max(1) * 2048
    }
}

impl DiffCache {
    pub(super) fn can_warm(&self) -> bool {
        self.bytes < BUDGET / 2
    }

    pub(super) fn fits_preload(&self, diff: &LoadedDiff) -> bool {
        self.bytes + diff.estimated_bytes() <= BUDGET / 2
    }

    pub(super) fn select(&mut self, key: &str) -> Option<LoadedDiff> {
        self.load_failures.remove(key);
        self.selected = Some(key.to_owned());
        self.preloads_in_flight.remove(key);
        let cached = self.loaded.get(key)?.clone();
        if let Some(ix) = self.order.iter().position(|(entry, _)| entry == key) {
            let entry = self.order.remove(ix).unwrap();
            self.order.push_back(entry);
        }
        self.trim();
        Some(cached)
    }

    pub(super) fn insert(&mut self, key: String, file: usize, diff: LoadedDiff) {
        if self.loaded.contains_key(&key) {
            return;
        }
        self.bytes += diff.estimated_bytes();
        self.order.push_back((key.clone(), file));
        self.loaded.insert(key, diff);
        self.trim();
    }

    pub(crate) fn set_visible(&mut self, files: impl IntoIterator<Item = usize>) {
        self.visible.clear();
        self.visible.extend(files);
        self.trim();
    }

    fn trim(&mut self) {
        // Never evict a visible stack block into a reload loop. Keep the newest result until its consumer has read it.
        while self.bytes > BUDGET && self.order.len() > 1 {
            let Some(index) =
                self.order
                    .iter()
                    .take(self.order.len() - 1)
                    .position(|(key, file)| {
                        self.selected.as_ref() != Some(key) && !self.visible.contains(file)
                    })
            else {
                break;
            };
            let (key, _) = self.order.remove(index).unwrap();
            if let Some(diff) = self.loaded.remove(&key) {
                self.bytes -= diff.estimated_bytes();
            }
        }
    }
}
