use std::collections::BTreeMap;
use std::path::Path;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::normalize_repository_path;
use crate::json_store::JsonStore;

/// Keyed by primary workspace root, in Unix milliseconds.
#[derive(Clone, Default, Deserialize, Serialize)]
struct FetchTimes {
    repositories: BTreeMap<String, i64>,
}

const LABEL: &str = "fetch-times";

/// jj records nothing for a fetch that changed nothing, so JayJay keeps the time itself.
pub struct FetchTimeStore(JsonStore<FetchTimes>);

impl FetchTimeStore {
    pub fn load() -> Self {
        Self(JsonStore::load(
            LABEL,
            "JAYJAY_FETCH_TIMES_PATH",
            "fetch_times.json",
            |_| {},
        ))
    }

    pub fn in_memory() -> Self {
        Self(JsonStore::new(LABEL, None, |_| {}))
    }

    pub fn last(&mut self, repository: &Path) -> Option<i64> {
        self.0
            .read()
            .repositories
            .get(&repository_key(repository))
            .copied()
    }

    pub fn record(&mut self, repository: &Path) {
        let now = Timestamp::now().as_millisecond();
        self.0.update(|state| {
            state.repositories.insert(repository_key(repository), now);
            true
        });
    }
}

fn repository_key(repository: &Path) -> String {
    normalize_repository_path(repository)
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_times_persist_per_repository() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("fetch_times.json");
        let fetched = directory.path().join("fetched");
        let never = directory.path().join("never");
        std::fs::create_dir_all(&fetched).unwrap();
        std::fs::create_dir_all(&never).unwrap();
        let load = || FetchTimeStore(JsonStore::new(LABEL, Some(path.clone()), |_| {}));

        load().record(&fetched);

        let mut reloaded = load();
        assert!(reloaded.last(&fetched.join(".")).is_some());
        assert_eq!(reloaded.last(&never), None);
    }
}
