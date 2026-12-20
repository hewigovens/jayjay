use jayjay_network::{Auth, Fetch, Request};
use serde::Deserialize;

use crate::avatar::AvatarSource;

pub(super) const PIXELS: u32 = 96;
const ACCOUNT_LIMIT: u32 = 64 * 1024;

#[derive(Deserialize)]
pub(super) struct Account {
    pub(super) avatar_url: String,
}

impl Account {
    pub(super) fn resolve(fetch: &impl Fetch, source: AvatarSource) -> Option<String> {
        let account = |url: &str| {
            fetch
                .fetch(&Request::get(url, ACCOUNT_LIMIT, &Auth::default()))
                .ok()?
                .into_bytes(ACCOUNT_LIMIT)
                .ok()
        };
        Some(match source {
            AvatarSource::Url(url) => url,
            AvatarSource::GitHubBot(id) => {
                let data = account(&format!("https://api.github.com/user/{id}"))?;
                serde_json::from_slice::<Account>(&data).ok()?.sized("size")
            }
            AvatarSource::GitLabUser(name) => {
                let data = account(&format!("https://gitlab.com/api/v4/users?username={name}"))?;
                serde_json::from_slice::<Vec<Account>>(&data)
                    .ok()?
                    .first()?
                    .sized("width")
            }
        })
    }

    pub(super) fn sized(&self, param: &str) -> String {
        let sep = if self.avatar_url.contains('?') {
            '&'
        } else {
            '?'
        };
        format!("{}{sep}{param}={PIXELS}", self.avatar_url)
    }
}
