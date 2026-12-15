use crate::repo::Repo;
use crate::repo::hosted_repo::{HostedRepo, RepoHost};
use crate::types::{JayError, JayResult, PrInfo};

use super::{codeberg, cursor, github, gitlab};

const PREFERRED_PULL_REQUEST_BASES: &[&str] = &["main", "master", "trunk"];
const NO_SUPPORTED_REMOTE: &str =
    "Couldn't determine a pull request URL — no GitHub, GitLab, Codeberg, or Cursor remote found.";

pub(crate) enum PrLookup {
    Found(PrInfo),
    NotFound,
    Unknown,
}

impl Repo {
    pub fn pull_request_info(&self, bookmark: &str) -> Option<PrInfo> {
        match self.pull_request_lookup(bookmark) {
            PrLookup::Found(pr) => Some(pr),
            _ => None,
        }
    }

    pub fn pull_request_open_url(&self, bookmark: &str) -> JayResult<String> {
        if bookmark.is_empty() {
            return Err(JayError::internal("No bookmark selected"));
        }
        let Some(remote) = self
            .git_remote_url()
            .ok()
            .and_then(|url| HostedRepo::parse(&url))
        else {
            return Err(JayError::internal(NO_SUPPORTED_REMOTE));
        };
        let lookup = self.pull_request_info_for_remote(&remote, bookmark);
        match remote.host {
            RepoHost::Cursor => cursor::open_or_create_url(self, &remote, bookmark, lookup)
                .map_err(JayError::internal),
            _ => Ok(open_url_for_lookup(lookup, || {
                let base = if remote.host == RepoHost::Codeberg {
                    self.default_pull_request_base()
                } else {
                    String::new()
                };
                remote.pull_request_open_url(bookmark, &base)
            })),
        }
    }

    fn pull_request_lookup(&self, bookmark: &str) -> PrLookup {
        if bookmark.is_empty() {
            return PrLookup::NotFound;
        }
        let Ok(remote) = self.git_remote_url() else {
            return PrLookup::Unknown;
        };
        let Some(remote) = HostedRepo::parse(&remote) else {
            return PrLookup::NotFound;
        };
        self.pull_request_info_for_remote(&remote, bookmark)
    }

    pub fn pr_host_name(&self) -> Option<String> {
        let remote = self.git_remote_url().ok()?;
        let remote = HostedRepo::parse(&remote)?;
        Some(remote.host.display_name().to_owned())
    }

    pub(crate) fn default_pull_request_base(&self) -> String {
        let Ok(bookmarks) = self.list_bookmarks() else {
            return "main".to_owned();
        };
        PREFERRED_PULL_REQUEST_BASES
            .iter()
            .find(|base| {
                bookmarks
                    .iter()
                    .any(|bookmark| bookmark.name == **base && !bookmark.is_deleted)
            })
            .unwrap_or(&"main")
            .to_string()
    }

    fn pull_request_info_for_remote(&self, remote: &HostedRepo, bookmark: &str) -> PrLookup {
        match remote.host {
            RepoHost::GitHub => github::pr_info(remote, bookmark),
            RepoHost::Codeberg => codeberg::pr_info(remote, bookmark),
            RepoHost::GitLab => gitlab::pr_info(remote, bookmark),
            RepoHost::Cursor => cursor::pr_info(remote, bookmark),
        }
    }
}

/// A failed lookup still composes: the host's new-PR page surfaces an existing PR instead of duplicating it.
fn open_url_for_lookup(lookup: PrLookup, compose_url: impl FnOnce() -> String) -> String {
    match lookup {
        PrLookup::Found(pr) => pr.url,
        PrLookup::NotFound | PrLookup::Unknown => compose_url(),
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use jj_lib::config::StackedConfig;
    use jj_lib::ref_name::WorkspaceName;
    use jj_lib::settings::UserSettings;
    use jj_lib::workspace::Workspace;

    use super::*;
    use crate::repo::support::block_on;
    use crate::types::{ChecksStatus, PrState};

    fn pr() -> PrInfo {
        PrInfo {
            number: 1,
            state: PrState::Open,
            title: "t".into(),
            url: "https://host/pull/1".into(),
            checks: ChecksStatus::None,
        }
    }

    #[test]
    fn found_uses_pr_url_not_compose() {
        let url = open_url_for_lookup(PrLookup::Found(pr()), || "COMPOSE".into());
        assert_eq!(url, "https://host/pull/1");
    }

    #[test]
    fn confirmed_absence_falls_back_to_compose() {
        let url = open_url_for_lookup(PrLookup::NotFound, || "COMPOSE".into());
        assert_eq!(url, "COMPOSE");
    }

    #[test]
    fn unknown_falls_back_to_compose() {
        let url = open_url_for_lookup(PrLookup::Unknown, || "COMPOSE".into());
        assert_eq!(url, "COMPOSE");
    }

    #[test]
    fn crafted_origin_remotes_are_rejected_for_forge_and_web_urls() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let settings = UserSettings::from_config_and_home_dir(StackedConfig::with_defaults(), None)
            .expect("settings");
        block_on(Workspace::init_colocated_git(
            &settings,
            tmp.path(),
            WorkspaceName::DEFAULT,
            gix::hash::Kind::Sha1,
        ))
        .expect("init colocated git");

        let git = |args: &[&str]| {
            let status = Command::new("git")
                .current_dir(tmp.path())
                .args(args)
                .status()
                .expect("run git");
            assert!(status.success(), "git {args:?} failed");
        };

        git(&[
            "remote",
            "add",
            "origin",
            "https://github.com/../example.git",
        ]);
        let repo = Repo::open(tmp.path()).expect("open repo");
        assert_eq!(
            repo.git_remote_url().expect("remote url"),
            "https://github.com/../example.git"
        );
        assert_eq!(repo.pr_host_name(), None);
        assert_eq!(repo.remote_web_url(), None);

        git(&[
            "remote",
            "set-url",
            "origin",
            "https://github.com/owner/repo?q=1#frag",
        ]);
        let repo = Repo::open(tmp.path()).expect("open repo");
        assert_eq!(
            repo.git_remote_url().expect("remote url"),
            "https://github.com/owner/repo?q=1#frag"
        );
        assert_eq!(repo.pr_host_name(), None);
        assert_eq!(repo.remote_web_url(), None);

        git(&[
            "remote",
            "set-url",
            "origin",
            "https://github.com/vercel/next.js.git",
        ]);
        let repo = Repo::open(tmp.path()).expect("open repo");
        assert_eq!(repo.pr_host_name().as_deref(), Some("GitHub"));
        assert_eq!(
            repo.remote_web_url().as_deref(),
            Some("https://github.com/vercel/next.js")
        );
    }
}
