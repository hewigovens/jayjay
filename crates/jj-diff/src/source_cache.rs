use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::hex_sha256;

pub(crate) trait RetainedSize {
    fn retained_bytes(&self) -> usize;
}

pub(crate) struct SourceCache<T> {
    entries: Mutex<VecDeque<Entry<T>>>,
    max_entries: usize,
    max_bytes: usize,
}

struct Entry<T> {
    source_hash: String,
    language: String,
    value: Arc<T>,
    bytes: usize,
}

impl<T: RetainedSize> SourceCache<T> {
    pub(crate) const fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: Mutex::new(VecDeque::new()),
            max_entries,
            max_bytes,
        }
    }

    pub(crate) fn get_or_try_insert_with(
        &self,
        source: &str,
        language: &str,
        compute: impl FnOnce() -> Option<T>,
    ) -> Option<Arc<T>> {
        let source_hash = hex_sha256(source.as_bytes());
        {
            let mut entries = self
                .entries
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if let Some(index) = entries
                .iter()
                .position(|entry| entry.source_hash == source_hash && entry.language == language)
            {
                let entry = entries.remove(index).expect("matched entry");
                let value = entry.value.clone();
                entries.push_front(entry);
                return Some(value);
            }
        }

        // Parsing runs outside the lock so unrelated files and windows do not serialize on tree-sitter.
        let value = Arc::new(compute()?);
        let bytes = value.retained_bytes();
        if self.max_entries == 0 || bytes > self.max_bytes {
            return Some(value);
        }
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        // Another thread may have finished this source while we were parsing it.
        if let Some(entry) = entries
            .iter()
            .find(|entry| entry.source_hash == source_hash && entry.language == language)
        {
            return Some(entry.value.clone());
        }
        let mut retained: usize = entries.iter().map(|entry| entry.bytes).sum();
        while entries.len() >= self.max_entries || retained + bytes > self.max_bytes {
            let Some(entry) = entries.pop_back() else {
                break;
            };
            retained -= entry.bytes;
        }
        entries.push_front(Entry {
            source_hash,
            language: language.to_owned(),
            value: value.clone(),
            bytes,
        });
        Some(value)
    }
}
