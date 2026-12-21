use gpui::{AppContext, Context, Task};
use jayjay_core::{AvatarCache, ChangeInfo};

use super::super::RepoViewModel;

impl RepoViewModel {
    pub(crate) fn load_detail_avatars(&mut self, change: &ChangeInfo, cx: &mut Context<Self>) {
        self.loading.detail_avatars.clear();
        self.loading
            .detail_avatars
            .push(self.author_avatar_task(change, cx));
        for person in &change.co_authors {
            self.loading
                .detail_avatars
                .push(self.avatar_task(person.email.clone(), None, cx));
        }
    }

    pub(crate) fn author_avatar_task(
        &self,
        change: &ChangeInfo,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        self.avatar_task(
            change.author.email.clone(),
            Some(change.commit_id.id.clone()),
            cx,
        )
    }

    pub(crate) fn avatar_task(
        &self,
        email: String,
        commit: Option<String>,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        if email.trim().is_empty() {
            return Task::ready(());
        }
        let repo = self.repo.clone();
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                if let Some(cache) = AvatarCache::new(&email) {
                    cache.load(repo.as_deref(), commit.as_deref()).await;
                }
            })
            .await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
    }
}
