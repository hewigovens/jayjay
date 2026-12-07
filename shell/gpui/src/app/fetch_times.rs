use std::cell::RefCell;

use gpui::{App, Global};
use jayjay_core::repositories::FetchTimeStore;

struct FetchTimesHandle(RefCell<FetchTimeStore>);

impl Global for FetchTimesHandle {}

pub(crate) fn update<R>(cx: &mut App, f: impl FnOnce(&mut FetchTimeStore) -> R) -> R {
    if !cx.has_global::<FetchTimesHandle>() {
        cx.set_global(FetchTimesHandle(RefCell::new(FetchTimeStore::load())));
    }
    f(&mut cx.global::<FetchTimesHandle>().0.borrow_mut())
}

pub fn install_in_memory(cx: &mut App) {
    cx.set_global(FetchTimesHandle(RefCell::new(FetchTimeStore::in_memory())));
}
