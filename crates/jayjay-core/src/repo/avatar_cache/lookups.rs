use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::lock::Mutex as AsyncMutex;
use jayjay_network::{Fetch, RateLimit};

use super::github::Identity;
use crate::repo::forge_auth::TokenProvider;
use crate::repo::hosted_repo::{HostedRepo, RepoHost};
use crate::repo::pull_requests::github::Api;

const RETRY_DELAY: Duration = Duration::from_secs(300);
static RATE_LIMIT: RateLimit = RateLimit::new();

#[derive(Default)]
pub(crate) struct AvatarLookups {
    pub(crate) remote: Option<String>,
    pub(super) github: Option<Api>,
    authors: Mutex<HashMap<String, Arc<AsyncMutex<Author>>>>,
}

impl AvatarLookups {
    pub(crate) fn new(remote: Option<String>) -> Self {
        let github = remote
            .as_deref()
            .and_then(HostedRepo::parse)
            .filter(|repo| repo.host == RepoHost::GitHub)
            .map(|repo| Api::for_remote(&repo));
        Self {
            remote,
            github,
            ..Self::default()
        }
    }

    // Serialize through the disk write. A waiting row can reuse the photo or try its own SHA.
    pub(super) async fn with_author<T>(
        &self,
        key: String,
        load: impl FnOnce(&mut Author) -> T,
    ) -> T {
        let author = self
            .authors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(key)
            .or_default()
            .clone();
        let mut author = author.lock().await;
        load(&mut author)
    }
}

#[derive(Default)]
pub(super) struct Author {
    unlinked: bool,
    matched_at: Option<Instant>,
    recent: HashMap<String, Instant>,
}

impl Author {
    pub(super) fn lookup<F: Fetch, T: TokenProvider>(
        &mut self,
        api: &Api<F, T>,
        sha: &str,
        email: &str,
    ) -> Option<String> {
        self.lookup_with_limit(api, sha, email, &RATE_LIMIT)
    }

    fn lookup_with_limit<F: Fetch, T: TokenProvider>(
        &mut self,
        api: &Api<F, T>,
        sha: &str,
        email: &str,
        limit: &RateLimit,
    ) -> Option<String> {
        if self.unlinked
            || self.matched_at.is_some_and(|at| at.elapsed() < RETRY_DELAY)
            || sha.len() != 40
            || !sha.bytes().all(|b| b.is_ascii_hexdigit())
            || limit.is_active()
        {
            return None;
        }
        self.recent.retain(|_, at| at.elapsed() < RETRY_DELAY);
        if self.recent.contains_key(sha) {
            return None;
        }
        match api.author_avatar(sha, email) {
            Ok(Identity::Linked(url)) => {
                // If the photo download fails, another SHA would only return the same URL.
                self.matched_at = Some(Instant::now());
                return Some(url);
            }
            Ok(Identity::Unlinked) => self.unlinked = true,
            Err(error) if let Some(delay) = error.rate_limit_delay() => {
                limit.pause_for(delay);
            }
            Ok(Identity::Unknown) | Err(_) => {
                self.recent.insert(sha.to_owned(), Instant::now());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use jayjay_network::{Header, MockFetch, Response};

    use jj_test::{init_jj_repo, run_git};

    use super::*;
    use crate::Repo;
    use crate::repo::support::block_on;

    #[test]
    fn rate_limits_pause_other_authors_but_repository_permissions_do_not() {
        for (status, retry, expected) in [(429, false, 1), (403, true, 1), (403, false, 2)] {
            let limit = RateLimit::new();
            let fetch = MockFetch::new(|_| {
                let mut response = Response::new(status, "{}");
                if retry {
                    response.headers.push(Header::new("Retry-After", "120"));
                }
                Ok(response)
            });
            let api = Api::new(
                &fetch,
                None,
                &HostedRepo::parse("https://github.com/o/r").unwrap(),
            );
            for (hex, email) in [("a", "person@example.org"), ("b", "other@example.org")] {
                Author::default().lookup_with_limit(&api, &hex.repeat(40), email, &limit);
            }
            assert_eq!(fetch.requests().len(), expected);
        }
    }

    #[test]
    fn refreshing_an_open_repo_tracks_added_changed_and_removed_github_remotes() {
        let dir = init_jj_repo();
        let path = dir.path().join("repo");
        let repo = Repo::open(&path).unwrap();
        let refresh = || {
            repo.refresh_working_copy().unwrap();
            repo.repository_context().unwrap();
            repo.avatars.lock().unwrap().clone()
        };
        assert!(refresh().github.is_none());
        run_git(
            &path,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/a/project.git",
            ],
        );
        let first = refresh();
        assert_eq!(
            first.github.as_ref().unwrap().repo_path("commits"),
            "repos/a/project/commits"
        );
        block_on(first.with_author("alice".into(), |author| author.unlinked = true));
        assert!(block_on(
            refresh().with_author("alice".into(), |author| author.unlinked)
        ));
        run_git(
            &path,
            &[
                "remote",
                "set-url",
                "origin",
                "https://github.com/b/project.git",
            ],
        );
        let changed = refresh();
        assert!(!block_on(
            changed.with_author("alice".into(), |author| author.unlinked)
        ));
        assert_eq!(
            changed.github.as_ref().unwrap().repo_path("commits"),
            "repos/b/project/commits"
        );
        run_git(&path, &["remote", "remove", "origin"]);
        assert!(refresh().github.is_none());
    }
}
