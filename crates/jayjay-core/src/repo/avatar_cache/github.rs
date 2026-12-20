use jayjay_network::Fetch;
use serde::Deserialize;

use super::account::Account;
use crate::repo::forge_auth::TokenProvider;
use crate::repo::pull_requests::ApiError;
use crate::repo::pull_requests::github::Api;

pub(super) enum Identity {
    Linked(String),
    Unlinked,
    Unknown,
}

impl<F: Fetch, T: TokenProvider> Api<F, T> {
    pub(super) fn author_avatar(&self, sha: &str, email: &str) -> Result<Identity, ApiError> {
        #[derive(Deserialize)]
        struct Entry {
            sha: String,
            commit: Commit,
            // Only an explicit null confirms an unlinked email for the session.
            #[serde(deserialize_with = "Option::deserialize")]
            author: Option<Account>,
        }
        #[derive(Deserialize)]
        struct Commit {
            author: Author,
        }
        #[derive(Deserialize)]
        struct Author {
            email: String,
        }

        // The list endpoint omits file patches, even for very large commits.
        let path = self.repo_path(&format!("commits?sha={sha}&per_page=1"));
        let entries: Vec<Entry> = self.client().get(&path)?;
        let Some(entry) = entries.first() else {
            return Ok(Identity::Unknown);
        };
        if entry.sha != sha || !entry.commit.author.email.eq_ignore_ascii_case(email.trim()) {
            return Ok(Identity::Unknown);
        }
        let Some(account) = &entry.author else {
            return Ok(Identity::Unlinked);
        };
        if !account
            .avatar_url
            .starts_with("https://avatars.githubusercontent.com/")
        {
            return Ok(Identity::Unknown);
        }
        Ok(Identity::Linked(account.sized("size")))
    }
}
