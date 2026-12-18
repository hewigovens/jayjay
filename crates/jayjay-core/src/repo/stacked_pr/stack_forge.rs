use jayjay_network::HttpClient;

use super::codeberg::CodebergStack;
use super::forge::ForgeTarget;
use super::stack_link_outcome::StackLinkOutcome;
use super::tangled::TangledStack;
use super::{cursor, github, gitlab};
use crate::repo::Repo;
use crate::repo::hosted_repo::{HostedRepo, RepoHost};
use crate::repo::pull_requests::codeberg::codeberg_token;
use crate::repo::pull_requests::cursor::Api as CursorApi;
use crate::repo::pull_requests::github::Api as GitHubApi;
use crate::repo::pull_requests::{self, ForgeClient};
use crate::types::{JayError, JayResult, SubmitStackLayer, SubmittedLayer};

pub(super) struct StackForge {
    remote: HostedRepo,
    tangled: Option<TangledStack>,
}

impl StackForge {
    pub(super) fn for_remote(remote: Option<HostedRepo>) -> JayResult<Self> {
        remote
            .map(|remote| Self {
                remote,
                tangled: None,
            })
            .ok_or_else(|| {
                JayError::internal(
                    "Stacked PRs support GitHub, GitLab, Codeberg, Tangled, and Cursor remotes.",
                )
            })
    }

    pub(super) fn preflight(
        &mut self,
        repo: &Repo,
        layers: &[SubmitStackLayer],
    ) -> JayResult<String> {
        match self.remote.host {
            RepoHost::GitHub => {
                let api = self.github();
                api.client().preflight()?;
                Ok(api
                    .default_branch()
                    .unwrap_or_else(|| repo.default_pull_request_base()))
            }
            RepoHost::GitLab => {
                let api = self.gitlab();
                api.preflight()?;
                Ok(pull_requests::gitlab::default_branch(&api, &self.remote)
                    .unwrap_or_else(|| repo.default_pull_request_base()))
            }
            RepoHost::Tangled => {
                let [tip] = layers else {
                    return Err(JayError::internal(
                        "Tangled uses one bookmark per stack. Refresh the preview.",
                    ));
                };
                let (stack, base) = TangledStack::prepare(repo, &self.remote, tip)?;
                self.tangled = Some(stack);
                Ok(base)
            }
            RepoHost::Cursor => cursor::preflight(&self.cursor()),
            RepoHost::Codeberg => self.codeberg().preflight(),
        }
    }

    pub(super) fn submit_layer(
        &self,
        repo: &Repo,
        target: &ForgeTarget,
        head: &str,
    ) -> SubmittedLayer {
        match self.remote.host {
            RepoHost::GitHub => github::create_or_update_pr(&self.github(), target),
            RepoHost::GitLab => gitlab::create_or_update_mr(&self.gitlab(), &self.remote, target),
            RepoHost::Tangled => self
                .tangled
                .as_ref()
                .expect("preflight before submitting layers")
                .submit(repo, target, head),
            RepoHost::Cursor => cursor::create_or_update_pr(&self.cursor(), target),
            RepoHost::Codeberg => self.codeberg().submit_layer(target),
        }
    }

    pub(super) fn link(
        &self,
        targets: &[ForgeTarget],
        layers: &[SubmittedLayer],
    ) -> Option<StackLinkOutcome> {
        match self.remote.host {
            RepoHost::GitHub => github::reconcile_stack(&self.github(), layers),
            RepoHost::Codeberg => Some(match self.codeberg().link(targets, layers) {
                Ok(()) => StackLinkOutcome::Linked(String::new()),
                Err(notes) => StackLinkOutcome::Fallback(notes),
            }),
            RepoHost::GitLab | RepoHost::Cursor | RepoHost::Tangled => None,
        }
    }

    pub(super) fn open_urls(&self, layers: &[SubmittedLayer], linked: bool) -> Vec<String> {
        let mut urls = layers
            .iter()
            .map(|layer| layer.pr_url.as_str())
            .filter(|url| !url.is_empty());
        // GitLab and a linked stack reach every layer from the top one, so one page is enough.
        let top_only = self.remote.host == RepoHost::GitLab
            || (linked && layers.last().is_some_and(|layer| !layer.pr_url.is_empty()));
        if top_only {
            urls.next_back().map(str::to_owned).into_iter().collect()
        } else {
            urls.map(str::to_owned).collect()
        }
    }

    fn github(&self) -> GitHubApi {
        GitHubApi::for_remote(&self.remote)
    }

    fn gitlab(&self) -> ForgeClient {
        ForgeClient::gitlab(HttpClient::default(), RepoHost::GitLab)
    }

    fn cursor(&self) -> CursorApi {
        CursorApi::for_remote(&self.remote)
    }

    fn codeberg(&self) -> CodebergStack<'_, HttpClient> {
        CodebergStack::new(HttpClient::default(), &self.remote, codeberg_token())
    }
}
