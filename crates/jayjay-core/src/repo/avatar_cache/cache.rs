use std::path::{Path, PathBuf};

use jayjay_network::{Auth, Fetch, HttpClient, Request};

use super::account::{Account, PIXELS};
use crate::avatar::{self, AvatarSource};
use crate::filesystem::write_atomically;
use crate::repo::support::block_on;
use crate::{AppDirs, Repo};

const IMAGE_LIMIT: u32 = 2 * 1024 * 1024;

pub struct AvatarCache<'a> {
    email: &'a str,
    key: String,
    primary: PathBuf,
    fallback: PathBuf,
}

impl<'a> AvatarCache<'a> {
    pub fn new(email: &'a str) -> Option<Self> {
        Self::in_dir(email, &AppDirs::new()?.cache.join("avatars"))
    }

    fn in_dir(email: &'a str, dir: &Path) -> Option<Self> {
        if email.trim().is_empty() {
            return None;
        }
        let key = avatar::cache_key(email);
        Some(Self {
            email,
            primary: dir.join(format!("github-{key}.png")),
            fallback: dir.join(format!("{key}.png")),
            key,
        })
    }

    pub fn cached_path(&self) -> Option<PathBuf> {
        if self.primary.is_file() {
            Some(self.primary.clone())
        } else {
            self.fallback.is_file().then(|| self.fallback.clone())
        }
    }

    pub fn load_blocking(&self, repo: Option<&Repo>, commit: Option<&str>) -> Option<PathBuf> {
        block_on(self.load(repo, commit))
    }

    /// Waits asynchronously for earlier candidates. Run on a worker because the HTTP client blocks.
    pub async fn load(&self, repo: Option<&Repo>, commit: Option<&str>) -> Option<PathBuf> {
        let fetch = HttpClient::default();
        let Some(repo) = repo else {
            return self.resolve(&fetch, || None);
        };
        let avatars = repo
            .avatars
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        avatars
            .with_author(self.key.clone(), |author| {
                self.resolve(&fetch, || {
                    let sha = commit?;
                    let api = avatars.github.as_ref()?;
                    author.lookup(api, sha, self.email)
                })
            })
            .await
    }

    fn resolve(
        &self,
        fetch: &impl Fetch,
        github: impl FnOnce() -> Option<String>,
    ) -> Option<PathBuf> {
        if self.primary.is_file() {
            return Some(self.primary.clone());
        }
        let source = AvatarSource::for_email(self.email, PIXELS)?;
        let save = |url: &str, path: &PathBuf| {
            let response = fetch
                .fetch(&Request::get(url, IMAGE_LIMIT + 1, &Auth::default()))
                .ok()?;
            if response.headers.iter().any(|header| {
                header.name.eq_ignore_ascii_case("content-type")
                    && !header.value.starts_with("image/")
            }) {
                return None;
            }
            let bytes = response.into_bytes(IMAGE_LIMIT + 1).ok()?;
            if bytes.is_empty() || bytes.len() > IMAGE_LIMIT as usize {
                return None;
            }
            write_atomically(path, &bytes).ok()?;
            Some(path.clone())
        };
        if matches!(&source, AvatarSource::Url(url) if url.starts_with("https://gravatar.com/"))
            && let Some(url) = github()
            && let Some(path) = save(&url, &self.primary)
        {
            return Some(path);
        }
        if self.fallback.is_file() {
            return Some(self.fallback.clone());
        }
        let url = Account::resolve(fetch, source)?;
        save(&url, &self.fallback)
    }
}

#[cfg(test)]
mod tests;
