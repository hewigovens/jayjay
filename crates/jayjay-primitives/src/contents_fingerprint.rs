use std::hash::{DefaultHasher, Hash, Hasher};

/// In-process identity of a file's bytes, so a store shared between processes reparses only when its contents changed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ContentsFingerprint(u64);

impl ContentsFingerprint {
    pub fn of(contents: &[u8]) -> Self {
        let mut hasher = DefaultHasher::new();
        contents.hash(&mut hasher);
        Self(hasher.finish())
    }
}
