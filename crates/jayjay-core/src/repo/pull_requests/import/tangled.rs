use jayjay_network::{Fetch, HttpClient};

use super::plan::{ForkRepo, PrHeadRepo, ResolvedPullRequest};
use super::url::{ParsedPullRequestUrl, PullRequestId};
use crate::repo::pull_requests::tangled::{Api, field, valid_did};
use crate::repo::ref_name::ensure_valid_ref_name;
use crate::types::{JayError, JayResult, PrState};

pub(super) fn resolve(parsed: &ParsedPullRequestUrl, ssh: bool) -> JayResult<ResolvedPullRequest> {
    resolve_with(parsed, ssh, HttpClient::without_redirects())
}

fn resolve_with(
    parsed: &ParsedPullRequestUrl,
    ssh: bool,
    fetch: impl Fetch,
) -> JayResult<ResolvedPullRequest> {
    let api = Api::resolve(fetch, &parsed.base)?;
    let PullRequestId::RecordKey(key) = &parsed.id else {
        return Err(JayError::internal("Missing Tangled pull request key."));
    };
    let ticket = api.ticket(key)?;
    let state = match field(&ticket, "/state")? {
        "open" => PrState::Open,
        "closed" => PrState::Closed,
        "completed" => PrState::Merged,
        _ => return Err(JayError::internal("Unknown Tangled pull request state.")),
    };
    let (patch, _) = api.latest(key)?;
    let branch = field(&patch, "/source/branch")?;
    ensure_valid_ref_name("bookmark", branch)?;
    let source = field(&patch, "/source/repo")?;
    let head = if source == api.did {
        PrHeadRepo::SameRepository
    } else if valid_did(source) {
        // A fork can be renamed. Tangled accepts the repository DID directly as the clone path.
        let host = parsed.base.host.name();
        PrHeadRepo::Fork(ForkRepo {
            name_hint: format!("pr-{key}"),
            clone_url: if ssh {
                format!("git@{host}:{source}")
            } else {
                format!("https://{host}/{source}")
            },
        })
    } else {
        return Err(JayError::internal("Invalid Tangled source repository."));
    };
    Ok(ResolvedPullRequest {
        id: parsed.id.clone(),
        url: format!("{}/pulls/{key}", parsed.base.web_url()),
        title: field(&ticket, "/title/text")?.to_owned(),
        state,
        head,
        head_branch: branch.to_owned(),
        head_commit_id: field(&patch, "/head/oid")?.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use jayjay_network::{MockFetch, Response};
    use serde_json::json;

    use super::*;
    use crate::pull_request_identifier;
    use crate::repo::pull_requests::import::url::parse_pull_request_url;

    #[test]
    fn tangled_import_checks_ticket_and_round_and_uses_fork_did() {
        let parsed = parse_pull_request_url(
            "https://tangled.org/alice.dev/project/pulls/3lzq4w5qk2c2a?tab=files",
        )
        .unwrap();
        let key = "3lzq4w5qk2c2a";
        let head = "af".repeat(20);
        let resolve = |id: &str, source: &str, branch: &str| {
            resolve_with(
                &parsed,
                true,
                MockFetch::new(|req| {
                    let value = if req.url.contains("temp.repo.") {
                        json!({"repo":{"uri":"at://did:plc:base/org.tangled.repo.manifest/self"}})
                    } else if req.url.contains("track.getTicketView") {
                        json!({"uri":format!("at://did:plc:base/org.tangled.track.ticket/{key}"),"targetBranch":"master","state":"open","title":{"text":"Feature"}})
                    } else {
                        json!({"items":[{"value":{"ticket":id,"head":{"oid":head},"source":{"repo":source,"branch":branch}}}]})
                    };
                    Response::ok(200, value.to_string())
                }),
            )
        };
        let pr = resolve(key, "did:plc:fork", "feat/x").unwrap();
        assert_eq!(
            pull_request_identifier(pr.id.preview_number(), &pr.url),
            key
        );
        assert_eq!(pr.head_commit_id, head);
        assert_eq!(
            pr.head,
            PrHeadRepo::Fork(ForkRepo {
                name_hint: format!("pr-{key}"),
                clone_url: "git@tangled.org:did:plc:fork".into()
            })
        );
        assert_eq!(
            resolve(key, "did:plc:base", "feat/x").unwrap().head,
            PrHeadRepo::SameRepository
        );
        assert!(resolve("wrong", "did:plc:base", "feat/x").is_err());
        assert!(resolve(key, "did:plc:fork/../other", "feat/x").is_err());
        assert!(resolve(key, "did:plc:base", "--all").is_err());
    }
}
