#[cfg(test)]
mod tests;

use jayjay_network::{Fetch, HttpClient};
use serde_json::Value;

use super::forge::{ForgeTarget, created_with_number, failed, non_empty_or, updated};
use crate::repo::Repo;
use crate::repo::forge_auth::TangledCli;
use crate::repo::hosted_repo::HostedRepo;
use crate::repo::pull_requests::tangled::{Api, field, ticket_number};
use crate::types::{JayError, JayResult, SubmitStackLayer, SubmittedLayer};

struct Existing {
    key: String,
    round: Value,
}

pub(super) struct TangledStack<F = HttpClient> {
    api: Api<F>,
    cli: TangledCli,
    remote: HostedRepo,
    existing: Option<Existing>,
}

impl TangledStack {
    pub(super) fn prepare(
        repo: &Repo,
        remote: &HostedRepo,
        tip: &SubmitStackLayer,
    ) -> JayResult<(Self, String)> {
        let cli = TangledCli::current(Some(repo.path()))?;
        Self::prepare_with(repo, remote, tip, cli, HttpClient::without_redirects())
    }
}

impl<F: Fetch> TangledStack<F> {
    fn prepare_with(
        repo: &Repo,
        remote: &HostedRepo,
        tip: &SubmitStackLayer,
        cli: TangledCli,
        fetch: F,
    ) -> JayResult<(Self, String)> {
        let api = Api::resolve(fetch, remote)?;
        let (stack, base) = Self::load(api, cli, remote, &tip.bookmark)?;
        stack.review_base(repo, &base, &tip.change_id)?;
        Ok((stack, base))
    }

    fn run(&self, repo: &Repo, args: &[&str]) -> JayResult<Value> {
        let mut command = self.cli.pull(&self.remote.slug(), args);
        command.current_dir(repo.path());
        let output = repo
            .running_jj_processes
            .output(&mut command, "Tangled CLI")?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr);
            return Err(JayError::internal(format!(
                "Tangled CLI failed. Check the pull before retrying. {}",
                detail.trim()
            )));
        }
        serde_json::from_slice(&output.stdout).map_err(|_| {
            JayError::internal("Invalid Tangled CLI response. Check the pull before retrying.")
        })
    }

    pub(super) fn submit(
        &self,
        repo: &Repo,
        target: &ForgeTarget,
        expected: &str,
    ) -> SubmittedLayer {
        self.range(repo, target, expected)
            .and_then(|base| self.publish(target, &base, expected, |args| self.run(repo, args)))
            .unwrap_or_else(|err| failed(target, err.to_string()))
    }

    fn range(&self, repo: &Repo, target: &ForgeTarget, expected: &str) -> JayResult<String> {
        if self.api.branch_tip(&target.bookmark)? != expected {
            return Err(JayError::internal(
                "The pushed bookmark no longer matches the selected change.",
            ));
        }
        self.review_base(repo, &target.base, expected)
    }

    // Before the push the selected change identifies the head. Afterwards verify the exact pushed commit.
    fn review_base(&self, repo: &Repo, branch: &str, head: &str) -> JayResult<String> {
        let tip = self.api.branch_tip(branch)?;
        let bases = repo.revset_commit_ids(
            &repo.get_repo(),
            &format!("heads(::{tip} & ::{head}) ~ (root() | {head})"),
        );
        let mut bases = bases.into_iter();
        match (bases.next(), bases.next()) {
            (Some(base), None) => Ok(base),
            _ => Err(JayError::internal(
                "No unique nonempty review range. Fetch the target branch and retry.",
            )),
        }
    }

    fn load(
        api: Api<F>,
        cli: TangledCli,
        remote: &HostedRepo,
        bookmark: &str,
    ) -> JayResult<(Self, String)> {
        let default = api.default_branch()?;
        if bookmark == default {
            return Err(JayError::internal(
                "Choose a bookmark other than the default branch.",
            ));
        }
        if bookmark.len() > 244 {
            return Err(JayError::internal(
                "Tangled source branches must be at most 244 bytes.",
            ));
        }
        let mut existing = None;
        api.open_pulls(|key, ticket| {
            let (round, _) = api.latest(key)?;
            // Patch uploads have no source branch and cannot belong to this stack.
            if round["source"].is_null() || field(&round, "/source/repo")? != api.did {
                return Ok(());
            }
            let branch = field(&round, "/source/branch")?;
            if branch != bookmark {
                return Ok(());
            }
            if field(ticket, "/value/targetBranch")? != default || existing.is_some() {
                return Err(JayError::internal(format!(
                    "Check Tangled #{key}. Multiple pulls use {branch} or its target differs from {default}."
                )));
            }
            existing = Some(Existing { key: key.into(), round });
            Ok(())
        })?;
        Ok((
            Self {
                api,
                cli,
                remote: remote.clone(),
                existing,
            },
            default,
        ))
    }

    fn publish(
        &self,
        target: &ForgeTarget,
        base: &str,
        head: &str,
        run: impl FnOnce(&[&str]) -> JayResult<Value>,
    ) -> JayResult<SubmittedLayer> {
        let prefix = format!("{}/pulls/", self.remote.web_url());
        if let Some(pr) = &self.existing {
            let ticket = self.api.ticket(&pr.key)?;
            let (round, version) = self.api.latest(&pr.key)?;
            if ticket["state"] != "open"
                || ticket["targetBranch"] != target.base
                || round != pr.round
            {
                return Err(JayError::internal(format!(
                    "Tangled #{} changed during submission. Refresh before retrying.",
                    pr.key
                )));
            }
            let title = field(&ticket, "/title/text")?.to_owned();
            let url = format!("{prefix}{}", pr.key);
            let label =
                if field(&round, "/base/oid")? == base && field(&round, "/head/oid")? == head {
                    "Already submitted"
                } else {
                    let version = version
                        .ok_or_else(|| JayError::internal("Tangled returned no review version."))?;
                    let reply = run(&[
                        "resubmit",
                        &pr.key,
                        "--head",
                        head,
                        "--base",
                        base,
                        "--source-branch",
                        &target.bookmark,
                        "--after",
                        &version.to_string(),
                    ])?;
                    if reply["url"] != url {
                        return Err(JayError::internal(format!(
                            "Could not confirm resubmission. Check {url} before retrying."
                        )));
                    }
                    "Resubmitted"
                };
            return Ok(updated(
                target,
                title,
                ticket_number(&pr.key),
                url,
                label.into(),
            ));
        }
        let title = non_empty_or(&target.title, &target.bookmark);
        let body = non_empty_or(&target.body, &title);
        let response = run(&[
            "create",
            "--from",
            &target.bookmark,
            "--to",
            &target.base,
            &format!("--title={title}"),
            &format!("--body={body}"),
        ])?;
        let key = response["url"]
            .as_str()
            .and_then(|url| url.strip_prefix(&prefix))
            .and_then(HostedRepo::tangled_key)
            .ok_or_else(|| {
                JayError::internal(
                    "Check Tangled before retrying. The CLI returned no matching pull request URL.",
                )
            })?;
        Ok(created_with_number(
            target,
            title,
            ticket_number(key),
            format!("{prefix}{key}"),
        ))
    }
}
