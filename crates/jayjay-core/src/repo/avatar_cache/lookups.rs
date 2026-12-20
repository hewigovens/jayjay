use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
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
    github: OnceLock<Option<Api>>,
    authors: Mutex<HashMap<String, Arc<AsyncMutex<Author>>>>,
}

impl AvatarLookups {
    pub(super) fn github(&self, remote: impl FnOnce() -> Option<String>) -> Option<&Api> {
        self.github
            .get_or_init(|| {
                let remote = HostedRepo::parse(&remote()?)?;
                (remote.host == RepoHost::GitHub).then(|| Api::for_remote(&remote))
            })
            .as_ref()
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

    use super::*;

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
    fn non_github_remote_is_resolved_once_per_session() {
        let session = AvatarLookups::default();
        assert!(
            session
                .github(|| Some("https://gitlab.com/o/r".into()))
                .is_none()
        );
        assert!(
            session
                .github(|| panic!("repeated remote discovery"))
                .is_none()
        );
    }
}
