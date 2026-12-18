use std::cell::Cell;

use jayjay_network::{Method, MockFetch, Request, Response};
use jj_test::{init_jj_repo, run_jj_in};

use super::*;
use crate::repo::pull_requests::tangled::TICKET;
use crate::types::StackLayerOutcome;
use serde_json::json;

const KEY: &str = "3lzq4w5qk2c2a";
const DID: &str = "did:plc:base";

fn target() -> ForgeTarget {
    ForgeTarget {
        bookmark: "feat/top".into(),
        base: "trunk".into(),
        title: "New change".into(),
        body: "A **body**".into(),
    }
}

fn remote() -> HostedRepo {
    HostedRepo::parse("git@tangled.org:alice.dev/project").unwrap()
}

fn cli() -> TangledCli {
    TangledCli::active(&[json!({"current":true,"valid":true,"did":"did:plc:alice"})]).unwrap()
}

fn stack<F: Fetch>(fetch: F) -> JayResult<TangledStack<F>> {
    let remote = remote();
    let (stack, default) =
        TangledStack::load(Api::resolve(fetch, &remote)?, cli(), &remote, "feat/top")?;
    assert_eq!(default, "trunk");
    Ok(stack)
}

fn mock<'a>(source: &'a str, base: &'a str, head: &'a str) -> impl Fetch + 'a {
    MockFetch::new(move |r| Response::ok(200, response(r, source, base, head).to_string()))
}

fn response(req: &Request, source: &str, base: &str, head: &str) -> Value {
    let url = &req.url;
    assert!(
        !req.headers
            .iter()
            .any(|h| h.name.eq_ignore_ascii_case("Authorization"))
    );
    assert_eq!(req.method, Method::Get);
    let uri = format!("at://{DID}/{TICKET}/{KEY}");
    if url.contains("getRepoView") {
        json!({"repo":{"uri":format!("at://{DID}/org.tangled.repo.manifest/self"),"knot":"knot1.tangled.sh","git":{"defaultBranch":"trunk"}}})
    } else if url.contains("listPulls") {
        if !url.contains("cursor=more") {
            return json!({"items":[],"cursor":"more"});
        }
        json!({"items":[{"uri":uri,"state":"open","value":{"targetBranch":"trunk"}}]})
    } else if url.contains("listPatches") {
        json!({"total":3,"items":[{"value":{"ticket":KEY,"head":{"oid":head},"base":{"oid":base},"source":{"repo":source,"branch":"feat/top"}}}]})
    } else if url.contains("getTicketView") {
        json!({"uri":uri,"targetBranch":"trunk","title":{"text":"Remote title"},"state":"open"})
    } else if url.contains("getBranch") {
        if url.ends_with("name=feat%2Ftop") {
            json!({"name":"feat/top","hash":head})
        } else {
            json!({"name":"trunk","hash":base})
        }
    } else {
        panic!("unexpected request {url}")
    }
}

#[test]
fn creates_from_pushed_branch_despite_same_named_fork() {
    let tmp = init_jj_repo();
    let path = tmp.path().join("repo");
    run_jj_in(&path, &["new", "-m", "new layer"]);
    let repo = Repo::open(&path).unwrap();
    let change = repo.show_summary("@").unwrap().info;
    let head = &change.commit_id.id;
    let base = &change.parents[0];
    let stack = stack(mock("did:plc:fork", base, head)).unwrap();
    assert!(stack.range(&repo, &target(), "moved").is_err());
    let start = stack.range(&repo, &target(), head).unwrap();
    assert_eq!(&start, base);
    let result = stack
        .publish(&target(), &start, head, |args| {
            assert_eq!(
                &args[..5],
                ["create", "--from", "feat/top", "--to", "trunk"]
            );
            assert_eq!(&args[5..], ["--title=New change", "--body=A **body**"]);
            Ok(json!({"url":"https://tangled.org/alice.dev/project/pulls/71"}))
        })
        .unwrap();
    assert_eq!(
        result.outcome,
        StackLayerOutcome::Created,
        "{}",
        result.detail
    );
    assert_eq!(
        result.pr_url,
        "https://tangled.org/alice.dev/project/pulls/71"
    );
}

#[test]
fn skips_identical_round_and_resubmits_new_base_or_head_without_recreating_ticket() {
    for (base, head, count) in [("base", "head", 0), ("new", "head", 1), ("base", "new", 1)] {
        let mut target = target();
        target.title.clear();
        let mut calls = 0;
        let result = stack(mock(DID, "base", "head"))
            .unwrap()
            .publish(&target, base, head, |args| {
                calls += 1;
                assert_eq!(
                    &args[..6],
                    ["resubmit", KEY, "--head", head, "--base", base]
                );
                assert_eq!(&args[6..], ["--source-branch", "feat/top", "--after", "2"]);
                Ok(json!({"url":format!("https://tangled.org/alice.dev/project/pulls/{KEY}")}))
            })
            .unwrap();
        assert_eq!(calls, count);
        assert_eq!(result.outcome, StackLayerOutcome::Updated);
        assert_eq!(result.title, "Remote title");
        assert!(result.pr_url.ends_with(KEY));
    }
}

#[test]
fn concurrent_round_or_failed_discovery_never_creates_a_pull() {
    for fail in [true, false] {
        let read = Cell::new(false);
        let http = MockFetch::new(|r| {
            if r.url.contains("listPatches") && fail {
                return Response::ok(503, "unavailable");
            }
            let head = if r.url.contains("listPatches") && read.replace(true) {
                "moved"
            } else {
                "old"
            };
            Response::ok(200, response(r, DID, "base", head).to_string())
        });
        let error = stack(&http)
            .and_then(|s| s.publish(&target(), "base", "new", |_| panic!("unexpected write")))
            .unwrap_err();
        let expected = if fail {
            "HTTP 503"
        } else {
            "changed during submission"
        };
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn rejects_a_cli_result_from_a_different_repository() {
    let result = stack(mock("did:plc:fork", "base", "head"))
        .unwrap()
        .publish(&target(), "base", "new", |_| {
            Ok(json!({"url":"https://tangled.org/other.dev/project/pulls/1"}))
        });
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("no matching pull request URL")
    );
}

#[test]
fn rejects_a_different_target_or_duplicate_open_pull_before_writes() {
    for duplicate in [true, false] {
        let http = MockFetch::new(|r| {
            let mut page = response(r, DID, "base", "head");
            if r.url.contains("listPulls") && r.url.contains("cursor=more") {
                if duplicate {
                    let other = page["items"][0].clone();
                    page["items"].as_array_mut().unwrap().push(other);
                } else {
                    page["items"][0]["value"]["targetBranch"] = json!("old-base");
                }
            }
            Response::ok(200, page.to_string())
        });
        let error = stack(&http).err().unwrap().to_string();
        assert!(
            error.contains("Multiple pulls use feat/top or its target differs from trunk"),
            "{error}"
        );
    }
}

#[test]
fn preflight_rejects_unfetched_merged_and_unrelated_targets_before_push() {
    let tmp = init_jj_repo();
    let path = tmp.path().join("repo");
    run_jj_in(&path, &["new", "root()", "-m", "separate history"]);
    run_jj_in(&path, &["bookmark", "create", "separate"]);
    run_jj_in(&path, &["new", "root()", "-m", "base"]);
    run_jj_in(&path, &["new", "-m", "tip"]);
    let repo = Repo::open(&path).unwrap();
    let unrelated = repo.show_summary("separate").unwrap().info.commit_id.id;
    let change = repo.show_summary("@").unwrap().info;
    let head = change.commit_id.id;
    let tip = SubmitStackLayer {
        change_id: change.change_id.id,
        bookmark: "feat/top".into(),
        title: String::new(),
        body: String::new(),
    };
    let prepare = |base: &str| {
        TangledStack::prepare_with(&repo, &remote(), &tip, cli(), mock(DID, base, &head)).map(drop)
    };
    for base in ["a".repeat(40), head.clone(), unrelated] {
        let error = prepare(&base).unwrap_err();
        assert!(
            error.to_string().contains("Fetch the target branch"),
            "{error}"
        );
    }
    assert!(
        !repo
            .list_bookmarks()
            .unwrap()
            .iter()
            .any(|b| b.name == tip.bookmark)
    );
    prepare(&change.parents[0]).unwrap();
}

#[test]
fn patch_uploads_do_not_claim_a_branch_and_empty_titles_fall_back_to_its_name() {
    let http = MockFetch::new(|r| {
        let mut value = response(r, DID, "base", "head");
        if r.url.contains("listPatches") {
            value["items"][0]["value"]["source"] = Value::Null;
        }
        Response::ok(200, value.to_string())
    });
    let mut target = target();
    target.title.clear();
    target.body.clear();
    let result = stack(&http)
        .unwrap()
        .publish(&target, "base", "head", |args| {
            assert_eq!(args[0], "create");
            assert!(args.contains(&"--title=feat/top"));
            assert!(args.contains(&"--body=feat/top"));
            Ok(json!({"url":"https://tangled.org/alice.dev/project/pulls/71"}))
        })
        .unwrap();
    assert_eq!(result.title, "feat/top");
}

#[test]
fn repeated_cursor_aborts_discovery() {
    let pages = Cell::new(0);
    let http = MockFetch::new(|r| {
        if r.url.contains("listPulls") {
            pages.set(pages.get() + 1);
            assert!(pages.get() <= 2);
            return Response::ok(200, r#"{"items":[],"cursor":"more"}"#);
        }
        Response::ok(200, response(r, DID, "base", "head").to_string())
    });
    let error = stack(&http).err().unwrap();
    assert!(
        error
            .to_string()
            .contains("Repeated Tangled pull list cursor"),
        "{error}"
    );
}

#[test]
fn knot_allowlist_rejects_untrusted_hosts_before_sending_a_branch_request() {
    for knot in [
        "tangled.org.evil.test",
        "evil.test@knot1.tangled.sh",
        "knot1.tangled.sh:80",
        "x/evil.tangled.org",
        ".tangled.org",
    ] {
        let http = MockFetch::new(|r| {
            assert!(r.url.contains("getRepoView"));
            let mut value = response(r, DID, "base", "head");
            value["repo"]["knot"] = json!(knot);
            Response::ok(200, value.to_string())
        });
        let error = Api::resolve(&http, &remote())
            .unwrap()
            .branch_tip("trunk")
            .unwrap_err();
        assert!(error.to_string().contains("Tangled-hosted knot"), "{error}");
    }
}

#[test]
fn branch_tip_checks_name_hash_and_reports_forge_errors() {
    for (name, hash) in [
        ("wrong", "a".repeat(40)),
        ("trunk", "a".repeat(39)),
        ("trunk", "g".repeat(40)),
    ] {
        let http = MockFetch::new(|r| {
            if r.url.contains("getBranch") {
                return Response::ok(200, json!({"name":name, "hash":hash}).to_string());
            }
            Response::ok(200, response(r, DID, "base", "head").to_string())
        });
        let error = Api::resolve(&http, &remote())
            .unwrap()
            .branch_tip("trunk")
            .unwrap_err();
        assert!(error.to_string().contains("invalid branch tip"), "{error}");
    }
    let http = MockFetch::new(|_| Response::ok(400, r#"{"message":"repository renamed"}"#));
    let error = stack(&http).err().unwrap().to_string();
    assert!(error.contains("HTTP 400: repository renamed"), "{error}");
}
