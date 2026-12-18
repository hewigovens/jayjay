use gix_url::Scheme;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

const TANGLED_HOST: &str = "tangled.org";
const GITHUB_HOST: &str = "github.com";
const CODEBERG_HOST: &str = "codeberg.org";
const GITLAB_HOST: &str = "gitlab.com";
const CURSOR_GIT_HOST: &str = "origin.cursor.com";
const CURSOR_WEB_HOST: &str = "cursor.com";
const DEFAULT_PULL_REQUEST_BASE: &str = "main";
const PULL_REQUEST_REF_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~')
    .remove(b'/');

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HostedRepo {
    pub(crate) host: RepoHost,
    pub(crate) owner: String,
    pub(crate) repo: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoHost {
    GitHub,
    Codeberg,
    GitLab,
    Cursor,
    Tangled,
}

impl HostedRepo {
    /// Parse a Git remote URL and keep only supported repository hosts.
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        let remote = gix_url::parse(raw.trim().as_bytes()).ok()?;
        if !matches!(
            &remote.scheme,
            Scheme::Http | Scheme::Https | Scheme::Ssh | Scheme::Git
        ) {
            return None;
        }

        let host = remote.host()?;
        let host = RepoHost::from_name(host)?;
        let path = std::str::from_utf8(remote.path.as_ref()).ok()?;
        let (owner, repo) = match host {
            RepoHost::GitLab => parse_namespace_repo(path)?,
            RepoHost::Cursor => parse_cursor_owner_repo(path)?,
            _ => parse_owner_repo(path)?,
        };

        Some(Self { host, owner, repo })
    }

    pub(crate) fn pull_request_open_url(&self, bookmark: &str, base: &str) -> String {
        match self.host {
            RepoHost::GitHub => {
                format!(
                    "https://{}/{}/pull/new/{}",
                    self.host.name(),
                    self.slug(),
                    encode_pull_request_ref(bookmark)
                )
            }
            RepoHost::Codeberg => {
                let base = if base.is_empty() {
                    DEFAULT_PULL_REQUEST_BASE
                } else {
                    base
                };
                format!(
                    "https://{}/{}/compare/{}...{}",
                    self.host.name(),
                    self.slug(),
                    encode_pull_request_ref(base),
                    encode_pull_request_ref(bookmark)
                )
            }
            RepoHost::GitLab => {
                // GitLab defaults target_branch to the project's default branch,
                // so we only pin it when a base is explicitly provided.
                let mut url = format!(
                    "https://{}/{}/-/merge_requests/new?merge_request[source_branch]={}",
                    self.host.name(),
                    self.slug(),
                    encode_pull_request_ref(bookmark)
                );
                if !base.is_empty() {
                    url.push_str("&merge_request[target_branch]=");
                    url.push_str(&encode_pull_request_ref(base));
                }
                url
            }
            RepoHost::Tangled => {
                let mut url = format!(
                    "{}/pulls/new?source=branch&sourceBranch={}",
                    self.web_url(),
                    encode_pull_request_ref(bookmark)
                );
                if !base.is_empty() {
                    url.push_str("&targetBranch=");
                    url.push_str(&encode_pull_request_ref(base));
                }
                url
            }
            // Origin has no pre-filled compose URL; the Code tab is the documented create flow.
            RepoHost::Cursor => self.web_url(),
        }
    }

    pub(crate) fn web_url(&self) -> String {
        match self.host {
            RepoHost::Cursor => format!("https://{CURSOR_WEB_HOST}/codebase/{}", self.slug()),
            _ => format!("https://{}/{}/{}", self.host.name(), self.owner, self.repo),
        }
    }

    pub(crate) fn clone_url(&self, ssh: bool) -> String {
        let (host, slug) = (self.host.name(), self.slug());
        let suffix = if self.host == RepoHost::Tangled {
            ""
        } else {
            ".git"
        };
        if ssh {
            format!("git@{host}:{slug}{suffix}")
        } else {
            format!("https://{host}/{slug}{suffix}")
        }
    }

    pub(crate) fn is_same_repository(&self, other: &Self) -> bool {
        self.host == other.host
            && self.owner.eq_ignore_ascii_case(&other.owner)
            && self.repo.eq_ignore_ascii_case(&other.repo)
    }

    pub(crate) fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.repo)
    }
}

impl RepoHost {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case(GITHUB_HOST) {
            Some(Self::GitHub)
        } else if name.eq_ignore_ascii_case(CODEBERG_HOST) {
            Some(Self::Codeberg)
        } else if name.eq_ignore_ascii_case(GITLAB_HOST) {
            Some(Self::GitLab)
        } else if name.eq_ignore_ascii_case(TANGLED_HOST) {
            Some(Self::Tangled)
        } else if is_cursor_git_host(name) {
            Some(Self::Cursor)
        } else {
            None
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::GitHub => GITHUB_HOST,
            Self::Codeberg => CODEBERG_HOST,
            Self::GitLab => GITLAB_HOST,
            Self::Cursor => CURSOR_GIT_HOST,
            Self::Tangled => TANGLED_HOST,
        }
    }

    pub(crate) fn hosts(self, url: &str) -> bool {
        HostedRepo::parse(url).is_some_and(|repo| repo.host == self)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::Codeberg => "Codeberg",
            Self::GitLab => "GitLab",
            Self::Cursor => "Cursor",
            Self::Tangled => "Tangled",
        }
    }
}

/// Origin git hosts are `origin.cursor.com` and env-scoped `origin-<label>.cursor.com`.
fn is_cursor_git_host(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if name == CURSOR_GIT_HOST {
        return true;
    }
    name.strip_prefix("origin-")
        .and_then(|rest| rest.strip_suffix(".cursor.com"))
        .is_some_and(|label| !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Origin clone URLs are GitHub-shaped (`owner/repo.git`); a legacy `/git/` prefix still clones.
fn parse_cursor_owner_repo(path: &str) -> Option<(String, String)> {
    let path = path.trim_matches('/');
    parse_owner_repo(path.strip_prefix("git/").unwrap_or(path))
}

pub(crate) fn parse_owner_repo(path: &str) -> Option<(String, String)> {
    let mut parts = path.trim_matches('/').split('/').filter(|s| !s.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if owner.is_empty() || repo.is_empty() || parts.next().is_some() {
        return None;
    }
    Some((owner.to_owned(), repo.to_owned()))
}

/// Like `parse_owner_repo` but allows GitLab's nested groups: the namespace is
/// everything before the final path segment (the project). The GitLab API
/// addresses projects by URL-encoded `namespace/project`.
pub(crate) fn parse_namespace_repo(path: &str) -> Option<(String, String)> {
    let mut parts: Vec<&str> = path
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let repo = parts.pop()?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if parts.is_empty() || repo.is_empty() {
        return None;
    }
    Some((parts.join("/"), repo.to_owned()))
}

fn encode_pull_request_ref(s: &str) -> String {
    utf8_percent_encode(s, PULL_REQUEST_REF_ENCODE_SET).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tangled_ssh_and_https_share_a_web_url_and_escape_branch_queries() {
        for raw in [
            "git@tangled.org:alice.dev/project",
            "https://tangled.org/alice.dev/project.git",
        ] {
            let repo = HostedRepo::parse(raw).unwrap();
            assert_eq!(
                repo.clone_url(false),
                "https://tangled.org/alice.dev/project"
            );
            assert_eq!(repo.clone_url(true), "git@tangled.org:alice.dev/project");
            assert_eq!(
                repo.pull_request_open_url("topic/a&b", "feature/base"),
                "https://tangled.org/alice.dev/project/pulls/new?source=branch&sourceBranch=topic/a%26b&targetBranch=feature/base"
            );
        }
    }

    #[test]
    fn parses_supported_remote_url_forms() {
        for (input, host, slug) in [
            (
                "git@github.com:hewigovens/jayjay.git",
                RepoHost::GitHub,
                "hewigovens/jayjay",
            ),
            (
                "https://codeberg.org/hewigovens/jayjay.git\n",
                RepoHost::Codeberg,
                "hewigovens/jayjay",
            ),
            (
                "ssh://git@codeberg.org/hewig/jj-test.git",
                RepoHost::Codeberg,
                "hewig/jj-test",
            ),
            (
                "https://gitlab.com/hewigovens/jayjay.git",
                RepoHost::GitLab,
                "hewigovens/jayjay",
            ),
            (
                "git@gitlab.com:hewigovens/jayjay.git",
                RepoHost::GitLab,
                "hewigovens/jayjay",
            ),
        ] {
            let remote = HostedRepo::parse(input).expect(input);
            assert_eq!(remote.host, host, "{input}");
            assert_eq!(remote.slug(), slug, "{input}");
        }
    }

    #[test]
    fn pull_request_urls_use_host_specific_bases() {
        for (input, base, expected) in [
            (
                "git@github.com:o/r.git",
                "main",
                "https://github.com/o/r/pull/new/feat/foo",
            ),
            (
                "https://codeberg.org/o/r.git",
                "master",
                "https://codeberg.org/o/r/compare/master...feat/foo",
            ),
            (
                "https://codeberg.org/o/r.git",
                "",
                "https://codeberg.org/o/r/compare/main...feat/foo",
            ),
            (
                "https://gitlab.com/o/r.git",
                "",
                "https://gitlab.com/o/r/-/merge_requests/new?merge_request[source_branch]=feat/foo",
            ),
            (
                "https://gitlab.com/o/r.git",
                "main",
                "https://gitlab.com/o/r/-/merge_requests/new?merge_request[source_branch]=feat/foo&merge_request[target_branch]=main",
            ),
        ] {
            let remote = HostedRepo::parse(input).expect(input);
            assert_eq!(
                remote.pull_request_open_url("feat/foo", base),
                expected,
                "{input}, base={base}"
            );
        }
    }

    #[test]
    fn parses_gitlab_subgroup_remote() {
        // Nested groups are GitLab-specific; the namespace keeps every segment
        // before the project so the API can address group%2Fsub%2Fproject.
        let remote = HostedRepo::parse("https://gitlab.com/group/sub/jayjay.git").unwrap();
        assert_eq!(remote.host, RepoHost::GitLab);
        assert_eq!(remote.owner, "group/sub");
        assert_eq!(remote.repo, "jayjay");
        assert_eq!(remote.slug(), "group/sub/jayjay");
        assert_eq!(
            remote.pull_request_open_url("feat/x", ""),
            "https://gitlab.com/group/sub/jayjay/-/merge_requests/new?merge_request[source_branch]=feat/x"
        );
    }

    #[test]
    fn encode_pull_request_ref_escapes_specials_and_preserves_slash() {
        let remote = HostedRepo::parse("https://codeberg.org/hewigovens/jayjay.git").unwrap();
        assert_eq!(
            remote.pull_request_open_url("weird#name?yes", "release/1.0"),
            "https://codeberg.org/hewigovens/jayjay/compare/release/1.0...weird%23name%3Fyes"
        );
    }

    #[test]
    fn parses_cursor_origin_https_and_scp_remotes() {
        let https = HostedRepo::parse("https://origin.cursor.com/acme/checkout.git\n").unwrap();
        assert_eq!(https.host, RepoHost::Cursor);
        assert_eq!(https.host.display_name(), "Cursor");
        assert_eq!(https.slug(), "acme/checkout");
        assert_eq!(https.web_url(), "https://cursor.com/codebase/acme/checkout");
        assert_eq!(
            https.pull_request_open_url("feat/foo", "main"),
            "https://cursor.com/codebase/acme/checkout"
        );

        let scp = HostedRepo::parse("git@origin.cursor.com:acme/checkout.git").unwrap();
        assert_eq!(scp.host, RepoHost::Cursor);
        assert_eq!(scp.slug(), "acme/checkout");

        let legacy = HostedRepo::parse("https://origin.cursor.com/git/acme/checkout.git").unwrap();
        assert_eq!(legacy.slug(), "acme/checkout");

        let staged = HostedRepo::parse("https://origin-stg.cursor.com/acme/checkout.git").unwrap();
        assert_eq!(staged.host, RepoHost::Cursor);
        assert_eq!(
            staged.web_url(),
            "https://cursor.com/codebase/acme/checkout"
        );
    }

    #[test]
    fn same_repository_ignores_owner_case_and_url_form() {
        let https = HostedRepo::parse("https://github.com/Hewigovens/JayJay.git").unwrap();
        let scp = HostedRepo::parse("git@github.com:hewigovens/jayjay.git").unwrap();
        assert!(https.is_same_repository(&scp));
        for other in [
            "git@github.com:someone/jayjay.git",
            "git@github.com:hewigovens/other.git",
            "https://codeberg.org/hewigovens/jayjay",
        ] {
            assert!(!https.is_same_repository(&HostedRepo::parse(other).unwrap()));
        }
    }

    #[test]
    fn rejects_unsupported_and_malformed_remotes() {
        for raw in [
            "https://github.com.evil.org/hewigovens/jayjay",
            "https://evilgithub.com/foo/bar",
            "https://codeberg.org.evil.org/hewigovens/jayjay",
            "https://evilcodeberg.org/foo/bar",
            "https://gitlab.com.evil.org/hewigovens/jayjay",
            "https://evilgitlab.com/foo/bar",
            "https://origin.cursor.com.evil.org/acme/checkout",
            "https://evilorigin.cursor.com/acme/checkout",
            "https://origin-.cursor.com/acme/checkout",
            "https://origin-stg.x.cursor.com/acme/checkout",
            "https://cursor.com/codebase/acme/checkout",
            "https://github.com/lonely",
            "https://github.com/hewigovens/jayjay/extra",
            "/Users/hewig/workspace/h/jayjay",
            "",
        ] {
            assert_eq!(HostedRepo::parse(raw), None);
        }
    }
}
