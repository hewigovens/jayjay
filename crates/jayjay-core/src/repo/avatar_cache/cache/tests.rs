use std::pin::pin;

use futures::FutureExt;
use jayjay_network::{Fetch, MockFetch, NetError, Request, Response};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::AvatarCache;
use crate::repo::avatar_cache::lookups::AvatarLookups;
use crate::repo::forge_auth::{ForgeToken, TokenSource};
use crate::repo::hosted_repo::HostedRepo;
use crate::repo::pull_requests::github::Api;
use crate::repo::support::block_on;

const LOCAL: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA: &str = "0123456789012345678901234567890123456789";
const EMAIL: &str = "person@example.org";
const PHOTO: &str = "https://avatars.githubusercontent.com/u/42?v=4";

fn temp_cache(email: &str) -> (TempDir, AvatarCache<'_>) {
    let dir = tempfile::tempdir().unwrap();
    let cache = AvatarCache::in_dir(email, dir.path()).unwrap();
    (dir, cache)
}

fn github<F: Fetch>(fetch: F, token: Option<ForgeToken>) -> Api<F, Option<ForgeToken>> {
    Api::new(
        fetch,
        token,
        &HostedRepo::parse("https://github.com/o/r").unwrap(),
    )
}

fn commit(email: &str, author: Value) -> Response {
    let entry = json!({"sha": SHA, "commit": {"author": {"email": email}}, "author": author});
    Response::new(200, json!([entry]).to_string())
}

fn linked(email: &str) -> Response {
    commit(email, json!({"avatar_url": PHOTO}))
}

fn authorization(request: &Request) -> Option<&str> {
    request
        .headers
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case("authorization"))
        .map(|h| h.value.as_str())
}

fn avatar_fetch(
    published: Response,
    photo: Response,
) -> MockFetch<impl Fn(&Request) -> Result<Response, NetError>> {
    let commits = "https://api.github.com/repos/o/r/commits";
    MockFetch::new(move |request| {
        let url = request.url.as_str();
        if url == format!("{commits}?sha={LOCAL}&per_page=1") {
            return Response::ok(422, "{}");
        }
        if url == format!("{commits}?sha={SHA}&per_page=1") {
            return Ok(published.clone());
        }
        assert_eq!(authorization(request), None);
        if url.starts_with("https://gravatar.com/avatar/") {
            return Response::ok(200, "gravatar");
        }
        assert_eq!(url, format!("{PHOTO}&size=96"));
        Ok(photo.clone())
    })
}

#[test]
fn published_row_waits_for_unpublished_row_then_upgrades_its_fallback() {
    let (_dir, cache) = temp_cache(EMAIL);
    let fetch = avatar_fetch(linked("Person@example.org"), Response::new(200, "photo"));
    let token = ForgeToken {
        secret: "secret".into(),
        source: TokenSource::Stored,
    };
    let api = github(&fetch, Some(token));
    let session = AvatarLookups::default();
    let mut published = pin!(session.with_author(EMAIL.into(), |author| {
        cache.resolve(&fetch, || author.lookup(&api, SHA, EMAIL))
    }));
    let fallback = block_on(session.with_author(EMAIL.into(), |author| {
        assert!(published.as_mut().now_or_never().is_none());
        cache.resolve(&fetch, || author.lookup(&api, LOCAL, EMAIL))
    }))
    .unwrap();
    assert_eq!(std::fs::read(fallback).unwrap(), b"gravatar");
    let path = block_on(published).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"photo");
    assert_eq!(cache.cached_path(), Some(path.clone()));
    assert_eq!(
        cache.resolve(&fetch, || panic!("unexpected lookup")),
        Some(path)
    );
    let requests = fetch.requests();
    assert_eq!(requests.len(), 4);
    let published = requests.iter().find(|r| r.url.contains(SHA)).unwrap();
    assert_eq!(authorization(published), Some("Bearer secret"));
}

#[test]
fn noreply_accounts_bypass_commit_lookup() {
    let (_dir, cache) = temp_cache("42+person@users.noreply.github.com");
    let fetch = MockFetch::new(|request| {
        assert!(
            request
                .url
                .starts_with("https://avatars.githubusercontent.com/u/42?")
        );
        Response::ok(200, "photo")
    });
    let path = cache
        .resolve(&fetch, || panic!("unexpected lookup"))
        .unwrap();
    assert_eq!(cache.cached_path(), Some(path));
}

#[test]
fn missing_or_mismatched_github_identity_and_failed_download_use_gravatar() {
    for (response, download, retry_other_sha) in [
        (Response::new(404, "{}"), false, true),
        (commit(EMAIL, Value::Null), false, false),
        (linked("other@example.org"), false, true),
        (linked(EMAIL), true, false),
    ] {
        let (_dir, cache) = temp_cache(EMAIL);
        let fetch = avatar_fetch(response, Response::new(503, ""));
        let api = github(&fetch, None);
        let session = AvatarLookups::default();
        let load = |sha: &str| {
            block_on(session.with_author(EMAIL.into(), |author| {
                cache.resolve(&fetch, || author.lookup(&api, sha, EMAIL))
            }))
            .unwrap()
        };
        let path = load(SHA);
        assert_eq!(std::fs::read(&path).unwrap(), b"gravatar");
        assert_eq!(load(SHA), path);
        assert_eq!(load(LOCAL), path);
        let requests = fetch.requests();
        let hits = |part: &str| requests.iter().filter(|r| r.url.contains(part)).count();
        assert_eq!(hits(SHA), 1);
        assert_eq!(hits("gravatar.com"), 1);
        assert_eq!(hits(PHOTO), usize::from(download));
        assert_eq!(hits(LOCAL), usize::from(retry_other_sha));
    }
}
