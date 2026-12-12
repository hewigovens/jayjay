use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex, Weak};

pub(crate) struct LockRegistry<K, L>(Mutex<HashMap<K, Weak<L>>>);

impl<K: Eq + Hash, L: Default> LockRegistry<K, L> {
    pub(crate) fn new() -> Self {
        Self(Mutex::default())
    }

    pub(crate) fn get(&self, key: K) -> Arc<L> {
        let mut locks = self.0.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(lock) = locks.get(&key).and_then(Weak::upgrade) {
            return lock;
        }
        locks.retain(|_, lock| lock.strong_count() > 0);
        let lock = Arc::new(L::default());
        locks.insert(key, Arc::downgrade(&lock));
        lock
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_callers_share_a_lock_without_pinning_retired_keys() {
        let registry = LockRegistry::<_, Mutex<()>>::new();
        let first = registry.get("first");
        let second = registry.get("second");
        assert!(Arc::ptr_eq(&first, &registry.get("first")));
        let retired = Arc::downgrade(&second);
        drop(second);
        assert!(retired.upgrade().is_none());
        let _third = registry.get("third");
        assert!(!registry.0.lock().unwrap().contains_key("second"));
        assert!(Arc::ptr_eq(&first, &registry.get("first")));
    }
}
