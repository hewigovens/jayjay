use gpui::{App, Entity, Global, WeakEntity};

use super::RepoTabs;

/// Every tabbed repository window, kept because a window's root cannot be read from inside that window's own update.
#[derive(Default)]
pub(crate) struct OpenRepoTabs(Vec<WeakEntity<RepoTabs>>);

impl Global for OpenRepoTabs {}

impl OpenRepoTabs {
    pub(super) fn register(host: WeakEntity<RepoTabs>, cx: &mut App) {
        let hosts = &mut cx.default_global::<Self>().0;
        hosts.retain(|host| host.upgrade().is_some());
        hosts.push(host);
    }

    pub(crate) fn all(cx: &App) -> Vec<Entity<RepoTabs>> {
        cx.try_global::<Self>()
            .map(|hosts| hosts.0.iter().filter_map(WeakEntity::upgrade).collect())
            .unwrap_or_default()
    }
}
