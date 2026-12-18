use std::collections::HashSet;

use jayjay_network::{Auth, DEFAULT_TEXT_CAP, Fetch, Request, encode_path_segment};
use serde_json::Value;

use super::api_error::decode_response;
use crate::repo::git::is_full_commit_id;
use crate::repo::hosted_repo::{HostedRepo, RepoHost};
use crate::repo::ref_name::ensure_valid_ref_name;
use crate::types::{JayError, JayResult};

pub(crate) const TICKET: &str = "org.tangled.track.ticket";

impl HostedRepo {
    pub(crate) fn tangled_key(key: &str) -> Option<&str> {
        (key != "new"
            && !key.is_empty()
            && key.len() <= 64
            && key.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then_some(key)
    }
}

// The UI carries a numeric field alongside the canonical URL for nonnumeric keys.
pub(crate) fn ticket_number(key: &str) -> u32 {
    key.parse().unwrap_or_default()
}

pub(crate) fn field<'a>(value: &'a Value, path: &str) -> JayResult<&'a str> {
    value
        .pointer(path)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| JayError::internal(format!("Tangled returned no {path}.")))
}

pub(crate) fn valid_did(did: &str) -> bool {
    let Some((method, id)) = did
        .strip_prefix("did:")
        .and_then(|rest| rest.split_once(':'))
    else {
        return false;
    };
    !method.is_empty()
        && !id.is_empty()
        && did.len() <= 256
        && did
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":._-".contains(&b))
}

pub(crate) struct Api<F> {
    fetch: F,
    pub(crate) did: String,
    view: Value,
}

fn request(fetch: &impl Fetch, host: &str, path: &str) -> JayResult<Value> {
    let req = Request::get(
        format!("https://{host}/xrpc/org.tangled.{path}"),
        DEFAULT_TEXT_CAP,
        &Auth::default(),
    );
    let method = path.split('?').next().unwrap_or(path);
    fetch
        .fetch(&req)
        .map_err(super::ApiError::from)
        .and_then(|response| decode_response(response, RepoHost::Tangled))
        .map_err(|e| JayError::internal(format!("Tangled {method}: {e}")))
}

fn query(fetch: &impl Fetch, path: &str) -> JayResult<Value> {
    request(fetch, "api.tangled.org", path)
}

impl<F: Fetch> Api<F> {
    pub(crate) fn resolve(fetch: F, remote: &HostedRepo) -> JayResult<Self> {
        let view = query(
            &fetch,
            &format!(
                "temp.repo.getRepoView?owner={}&name={}",
                encode_path_segment(&remote.owner),
                encode_path_segment(&remote.repo)
            ),
        )?;
        let did = field(&view, "/repo/uri")?
            .strip_prefix("at://")
            .and_then(|uri| uri.strip_suffix("/org.tangled.repo.manifest/self"))
            .filter(|did| valid_did(did))
            .ok_or_else(|| JayError::internal("Invalid Tangled repository identity."))?
            .to_owned();
        Ok(Self { fetch, did, view })
    }

    pub(crate) fn default_branch(&self) -> JayResult<String> {
        let name = field(&self.view, "/repo/git/defaultBranch")?;
        ensure_valid_ref_name("base branch", name)?;
        Ok(name.to_owned())
    }

    pub(crate) fn branch_tip(&self, branch: &str) -> JayResult<String> {
        let knot = field(&self.view, "/repo/knot")?;
        if !(knot.ends_with(".tangled.sh") || knot.ends_with(".tangled.org"))
            || !knot.split('.').all(|label| {
                !label.is_empty()
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        {
            return Err(JayError::internal(
                "Stack submission requires a Tangled-hosted knot.",
            ));
        }
        let result = request(
            &self.fetch,
            knot,
            &format!(
                "git.getBranch?repo={}&name={}",
                encode_path_segment(&self.did),
                encode_path_segment(branch)
            ),
        )?;
        let hash = field(&result, "/hash")?;
        if result["name"] != branch || !is_full_commit_id(hash) {
            return Err(JayError::internal(
                "Tangled returned an invalid branch tip.",
            ));
        }
        Ok(hash.to_owned())
    }

    fn ticket_uri(&self, key: &str) -> String {
        format!("at://{}/{TICKET}/{key}", self.did)
    }

    fn ticket_key<'a>(&self, item: &'a Value) -> JayResult<&'a str> {
        field(item, "/uri")?
            .strip_prefix(&self.ticket_uri(""))
            .and_then(HostedRepo::tangled_key)
            .ok_or_else(|| JayError::internal("Tangled returned a ticket outside this repository."))
    }

    pub(crate) fn ticket(&self, key: &str) -> JayResult<Value> {
        let uri = self.ticket_uri(key);
        let ticket = query(
            &self.fetch,
            &format!("track.getTicketView?uri={}", encode_path_segment(&uri)),
        )?;
        if ticket["uri"] != uri || !ticket["targetBranch"].is_string() {
            return Err(JayError::internal(
                "Tangled did not return the requested pull request.",
            ));
        }
        Ok(ticket)
    }

    pub(crate) fn latest(&self, key: &str) -> JayResult<(Value, Option<u64>)> {
        let uri = encode_path_segment(&self.ticket_uri(key));
        let mut rounds = query(
            &self.fetch,
            &format!("temp.review.listPatches?ticket={uri}&order=desc&limit=1"),
        )?;
        if rounds
            .pointer("/items/0/value/ticket")
            .and_then(Value::as_str)
            != Some(key)
        {
            return Err(JayError::internal(format!(
                "Tangled returned no matching review round for #{key}."
            )));
        }
        let version = rounds["total"].as_u64().and_then(|n| n.checked_sub(1));
        Ok((rounds["items"][0]["value"].take(), version))
    }

    pub(crate) fn open_pulls(
        &self,
        mut visit: impl FnMut(&str, &Value) -> JayResult<()>,
    ) -> JayResult<()> {
        let mut cursor = String::new();
        let mut seen = HashSet::new();
        loop {
            let page = query(
                &self.fetch,
                &format!(
                    "repo.listPulls?subject={}&status=open&limit=100{cursor}",
                    encode_path_segment(&self.did)
                ),
            )?;
            for ticket in page["items"]
                .as_array()
                .ok_or_else(|| JayError::internal("Invalid Tangled pull list."))?
            {
                let key = self.ticket_key(ticket)?;
                visit(key, ticket)?;
            }
            let Some(next) = page["cursor"].as_str().filter(|c| !c.is_empty()) else {
                return Ok(());
            };
            if !seen.insert(next.to_owned()) {
                return Err(JayError::internal("Repeated Tangled pull list cursor."));
            }
            cursor = format!("&cursor={}", encode_path_segment(next));
        }
    }
}
