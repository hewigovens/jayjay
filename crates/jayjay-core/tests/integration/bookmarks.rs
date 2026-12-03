use std::fs;
use std::path::PathBuf;
use std::process::Command;

use jayjay_core::compare::RevsetEndpoint;
use jayjay_core::{ChangeInfo, RemoteSyncStatus, Repo};
use jj_test::{
    LinearFixture, configure_test_user, find_bookmark, git_stdout, init_colocated, init_jj_repo,
    run_command, run_git, run_jj, run_jj_in,
};

#[test]
fn sync_only_tracks_explicitly_requested_bookmarks() {
    let work_dir = tempfile::tempdir().expect("create work dir");
    let bare_path = work_dir.path().join("origin.git");
    let alice_path = work_dir.path().join("alice");
    let bob_path = work_dir.path().join("bob");

    let bare_str = bare_path.to_str().expect("bare path utf-8");
    let bob_str = bob_path.to_str().expect("bob path utf-8");

    run_command(
        "git",
        &["init".into(), "--bare".into(), bare_str.into()],
        Command::new("git").args(["init", "--bare", bare_str]),
    );

    init_colocated(&alice_path);
    configure_test_user(&alice_path);
    fs::write(alice_path.join("a.txt"), "alice initial\n").expect("write a.txt");
    run_jj_in(&alice_path, &["describe", "-m", "initial"]);
    run_jj_in(&alice_path, &["bookmark", "create", "main", "-r", "@"]);
    run_jj_in(&alice_path, &["new", "-m", "alice feature work"]);
    fs::write(alice_path.join("b.txt"), "alice feature\n").expect("write b.txt");
    run_jj_in(
        &alice_path,
        &["bookmark", "create", "alice-feature", "-r", "@"],
    );
    run_git(&alice_path, &["remote", "add", "origin", bare_str]);
    run_jj_in(
        &alice_path,
        &[
            "git",
            "push",
            "--bookmark",
            "main",
            "--bookmark",
            "alice-feature",
            "--remote",
            "origin",
        ],
    );

    run_jj(&["git", "clone", "--colocate", bare_str, bob_str]);
    configure_test_user(&bob_path);

    let repo = Repo::open(&bob_path).expect("open bob's repo");
    let bookmarks = repo.list_bookmarks().expect("list bookmarks");

    let orphan = bookmarks
        .iter()
        .find(|b| b.name == "alice-feature")
        .expect("alice-feature should appear in list_bookmarks");
    assert!(!orphan.has_local_target);
    assert!(!orphan.is_tracking_remote);
    assert_eq!(orphan.available_remotes, ["origin"]);
    assert!(!orphan.change_id.is_empty());

    repo.track_bookmark("main", "origin").expect("track main");
    run_jj_in(
        &alice_path,
        &["new", "-r", "alice-feature", "-m", "updated feature"],
    );
    run_jj_in(
        &alice_path,
        &["bookmark", "set", "alice-feature", "-r", "@"],
    );
    run_jj_in(&alice_path, &["git", "push", "--bookmark", "alice-feature"]);

    repo.git_fetch(&repo.sync_token()).expect("pull");
    let after = repo.list_bookmarks().expect("bookmarks after pull");
    let remote = after
        .iter()
        .find(|b| b.name == "alice-feature")
        .expect("remote bookmark");
    assert!(!remote.has_local_target);
    assert!(!remote.is_tracking_remote);
    assert_ne!(remote.change_id, orphan.change_id);
    assert!(
        repo.log("mutable() & ::remote_bookmarks(exact:\"alice-feature\", exact:\"origin\")")
            .unwrap()
            .is_empty()
    );

    run_jj_in(&bob_path, &["new", "-r", "main", "-m", "bob main update"]);
    fs::write(bob_path.join("bob.txt"), "bob update\n").expect("write bob update");
    run_jj_in(&bob_path, &["bookmark", "set", "main", "-r", "@"]);
    repo.git_push("", &repo.sync_token())
        .expect("ordinary push");
    assert_eq!(
        git_stdout(&bare_path, &["rev-parse", "refs/heads/main"]),
        repo.log("main").unwrap()[0].commit_id.id
    );
    assert!(
        repo.list_bookmarks()
            .unwrap()
            .iter()
            .any(|b| b.name == "alice-feature" && !b.has_local_target)
    );

    run_jj_in(&bob_path, &["new", "-r", "main", "-m", "bob feature work"]);
    run_jj_in(&bob_path, &["bookmark", "create", "bob-feature", "-r", "@"]);
    let message = repo.git_push("", &repo.sync_token()).expect("default push");
    assert!(
        message.contains("bob-feature") && message.contains("track"),
        "{message}"
    );
    repo.git_push("bob-feature", &repo.sync_token())
        .expect("explicit bookmark push");
    let message = repo
        .git_push("bob-feature", &repo.sync_token())
        .expect("up-to-date push");
    assert_eq!(message, "bob-feature is already up to date on origin.");
    let mut tracked: Vec<_> = repo
        .list_bookmarks()
        .unwrap()
        .into_iter()
        .filter(|b| b.is_tracking_remote)
        .map(|b| b.name)
        .collect();
    tracked.sort();
    assert_eq!(tracked, ["bob-feature", "main"]);

    repo.git_pull_bookmark("alice-feature", &repo.sync_token())
        .expect("explicit bookmark pull");
    assert!(
        repo.list_bookmarks()
            .unwrap()
            .iter()
            .any(|b| b.name == "alice-feature" && b.has_local_target && b.is_tracking_remote)
    );
}

fn pushed_main() -> (LinearFixture, tempfile::TempDir, Repo) {
    let fixture = LinearFixture::build();
    let origin = fixture.add_bare_origin();
    run_jj_in(&fixture.path, &["git", "push", "-b", "main"]);
    let repo = Repo::open(&fixture.path).expect("open repo");
    (fixture, origin, repo)
}

#[test]
fn a_push_with_no_bookmark_ahead_says_so_in_one_sentence() {
    let (fixture, _origin, repo) = pushed_main();
    run_jj_in(&fixture.path, &["describe", "-m", "pushed elsewhere"]);
    run_jj_in(&fixture.path, &["bookmark", "set", "main", "-r", "@"]);
    run_jj_in(&fixture.path, &["git", "push", "-b", "main"]);
    let message = repo.git_push("", &repo.sync_token()).expect("push");
    assert_eq!(message, "Nothing to push: no bookmark is ahead of origin.");
}

#[test]
fn a_push_goes_through_when_jj_is_set_to_confirm_first() {
    let (fixture, origin, repo) = pushed_main();
    run_jj_in(
        &fixture.path,
        &[
            "config",
            "set",
            "--repo",
            "git.confirm-before-push",
            "always",
        ],
    );
    run_jj_in(&fixture.path, &["describe", "-m", "ahead of origin"]);
    run_jj_in(&fixture.path, &["bookmark", "set", "main", "-r", "@"]);
    repo.git_push("main", &repo.sync_token()).expect("push");
    let head = repo.log("main").expect("log main")[0].commit_id.id.clone();
    assert_eq!(git_stdout(origin.path(), &["rev-parse", "main"]), head);
}

#[test]
fn a_push_jj_held_back_keeps_its_warning() {
    let (fixture, _origin, repo) = pushed_main();
    run_jj_in(
        &fixture.path,
        &["bookmark", "create", "revsets.git-push", "-r", "@"],
    );
    let message = repo.git_push("", &repo.sync_token()).expect("push");
    assert!(
        message.starts_with("Nothing was pushed to origin.\nWarning:")
            && message.contains("revsets.git-push@origin")
            && message.contains("\nHint:")
            && !message.contains("Nothing changed"),
        "{message}"
    );
}

#[test]
fn deleted_bookmark_preserves_tracking_per_remote() {
    let fixture = LinearFixture::build();
    for (remote, target) in [("origin", "HEAD"), ("upstream", "HEAD~1")] {
        run_git(
            &fixture.path,
            &[
                "remote",
                "add",
                remote,
                &format!("https://example.invalid/{remote}.git"),
            ],
        );
        run_git(
            &fixture.path,
            &[
                "update-ref",
                &format!("refs/remotes/{remote}/feature"),
                target,
            ],
        );
    }
    run_jj_in(&fixture.path, &["status"]);
    let repo = Repo::open(&fixture.path).expect("open repo");
    repo.track_bookmark("feature", "origin")
        .expect("track origin bookmark");
    let operations = repo.op_log().expect("op log").len();
    repo.track_bookmark("feature", "origin")
        .expect("track again");
    assert_eq!(
        repo.op_log().expect("op log").len(),
        operations,
        "tracking an already-tracked bookmark must not record an operation"
    );
    repo.delete_bookmark("feature")
        .expect("delete local bookmark");
    let deleted = find_bookmark(&repo, "feature");
    assert!(deleted.is_deleted && !deleted.has_local_target);
    assert_eq!(deleted.available_remotes, ["origin", "upstream"]);
    assert_eq!(deleted.tracked_remotes, ["origin"]);

    repo.forget_bookmark("feature").expect("forget bookmark");
    let forgotten = find_bookmark(&repo, "feature");
    assert!(!forgotten.is_deleted && !forgotten.has_local_target);
    assert_eq!(forgotten.available_remotes, ["origin", "upstream"]);
    assert!(
        forgotten.tracked_remotes.is_empty(),
        "forget must untrack, not delete on the remote"
    );
    assert!(repo.forget_bookmark("unknown").is_err());
    assert!(
        repo.track_bookmark("feature", "nowhere").is_err(),
        "an absent remote bookmark cannot be tracked"
    );
}

#[test]
fn tracked_bookmarks_report_their_sync_direction_and_counts() {
    let fixture = LinearFixture::build();
    run_git(
        &fixture.path,
        &[
            "remote",
            "add",
            "origin",
            "https://example.invalid/origin.git",
        ],
    );
    let remote_targets = [
        ("synced", "HEAD~1"),
        ("ahead", "HEAD~1"),
        ("behind", "HEAD"),
        ("diverged", "HEAD~1"),
    ];
    for (name, target) in remote_targets {
        run_git(
            &fixture.path,
            &["update-ref", &format!("refs/remotes/origin/{name}"), target],
        );
    }
    run_jj_in(&fixture.path, &["status"]);
    let repo = Repo::open(&fixture.path).expect("open repo");
    for (name, _) in remote_targets {
        repo.track_bookmark(name, "origin").expect("track bookmark");
    }
    run_jj_in(
        &fixture.path,
        &[
            "bookmark",
            "set",
            "ahead",
            "-r",
            "subject(exact:\"add feature\")",
        ],
    );
    run_jj_in(
        &fixture.path,
        &[
            "bookmark",
            "set",
            "behind",
            "-B",
            "-r",
            "subject(exact:\"add hello\")",
        ],
    );
    run_jj_in(
        &fixture.path,
        &["new", "subject(exact:initial)", "-m", "sibling"],
    );
    run_jj_in(
        &fixture.path,
        &["bookmark", "set", "diverged", "-B", "-r", "@"],
    );

    let bookmarks = Repo::open(&fixture.path)
        .expect("reopen repo")
        .list_bookmarks()
        .expect("list bookmarks");
    let sync = |name: &str| {
        let bookmark = bookmarks
            .iter()
            .find(|bookmark| bookmark.name == name)
            .expect("listed bookmark");
        let origin = bookmark
            .remote_targets
            .iter()
            .find(|target| target.remote == "origin")
            .expect("origin target");
        (origin.status, origin.ahead, origin.behind)
    };
    assert_eq!(sync("synced"), (RemoteSyncStatus::Synced, 0, 0));
    assert_eq!(sync("ahead"), (RemoteSyncStatus::Ahead, 1, 0));
    assert_eq!(sync("behind"), (RemoteSyncStatus::Behind, 0, 1));
    assert_eq!(sync("diverged"), (RemoteSyncStatus::Diverged, 1, 1));
}

struct ConflictedFeatureFixture {
    _work_dir: tempfile::TempDir,
    alice: PathBuf,
}

fn conflicted_feature_fixture() -> ConflictedFeatureFixture {
    // Local move + fetch of a remote move of the same bookmark produces `name??` on both commits.
    let work_dir = tempfile::tempdir().expect("create work dir");
    let origin = work_dir.path().join("origin.git");
    let alice = work_dir.path().join("alice");
    let bob = work_dir.path().join("bob");
    let origin_str = origin.to_str().expect("utf-8");
    let bob_str = bob.to_str().expect("utf-8");

    run_command(
        "git",
        &["init".into(), "--bare".into(), origin_str.into()],
        Command::new("git").args(["init", "--bare", origin_str]),
    );

    init_colocated(&alice);
    configure_test_user(&alice);
    fs::write(alice.join("base.txt"), "base\n").expect("write base");
    run_jj_in(&alice, &["describe", "-m", "base"]);
    run_jj_in(&alice, &["bookmark", "create", "feature", "-r", "@"]);
    run_git(&alice, &["remote", "add", "origin", origin_str]);
    run_jj_in(
        &alice,
        &["git", "push", "--bookmark", "feature", "--remote", "origin"],
    );

    run_jj_in(&alice, &["new", "-m", "alice-move"]);
    fs::write(alice.join("alice.txt"), "alice\n").expect("write alice");
    run_jj_in(&alice, &["bookmark", "set", "feature", "-r", "@"]);

    run_jj(&["git", "clone", "--colocate", origin_str, bob_str]);
    configure_test_user(&bob);
    run_jj_in(&bob, &["bookmark", "track", "feature@origin"]);
    run_jj_in(&bob, &["new", "-m", "bob-move", "-r", "feature"]);
    fs::write(bob.join("bob.txt"), "bob\n").expect("write bob");
    run_jj_in(&bob, &["bookmark", "set", "feature", "-r", "@"]);
    run_jj_in(
        &bob,
        &["git", "push", "--bookmark", "feature", "--remote", "origin"],
    );
    run_jj_in(&alice, &["git", "fetch"]);

    ConflictedFeatureFixture {
        _work_dir: work_dir,
        alice,
    }
}

fn feature_targets(repo: &Repo) -> Vec<ChangeInfo> {
    repo.log("all()")
        .expect("load log")
        .into_iter()
        .filter(|change| change.bookmarks.iter().any(|name| name == "feature"))
        .collect()
}

#[test]
fn remove_bookmark_from_rev_keeps_the_other_conflicted_target() {
    let fixture = conflicted_feature_fixture();
    let repo = Repo::open(&fixture.alice).expect("open alice");
    assert!(
        find_bookmark(&repo, "feature").is_conflicted,
        "fetched remote move should conflict with alice's local move"
    );
    let feature_changes = feature_targets(&repo);
    assert_eq!(
        feature_changes.len(),
        2,
        "conflicted bookmark must appear on both target commits"
    );
    let alice_move = feature_changes
        .into_iter()
        .find(|change| change.description.trim() == "alice-move")
        .expect("alice-move target");

    repo.remove_bookmark_from_rev("feature", &alice_move.commit_id.id)
        .expect("remove feature from alice-move");

    let remaining = feature_targets(&repo);
    assert_eq!(
        remaining
            .iter()
            .map(|change| change.description.trim())
            .collect::<Vec<_>>(),
        vec!["bob-move"],
        "removing the chip from alice-move should leave feature only on bob-move"
    );
    assert!(
        !find_bookmark(&repo, "feature").is_conflicted,
        "a single remaining target should resolve the conflict"
    );
}

#[test]
fn remove_bookmark_from_rev_on_a_resolved_bookmark() {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["bookmark", "create", "side", "-r", "@--"]);
    let repo = Repo::open(&fixture.path).expect("open repo");

    let err = repo
        .remove_bookmark_from_rev("side", "@")
        .expect_err("working copy does not carry side");
    assert!(
        err.to_string().contains("does not point at this change"),
        "unexpected error: {err}"
    );

    let target = repo
        .log("all()")
        .expect("load log")
        .into_iter()
        .find(|change| change.bookmarks.iter().any(|name| name == "side"))
        .expect("side bookmark");
    repo.remove_bookmark_from_rev("side", &target.commit_id.id)
        .expect("remove only target");

    let leftover = repo
        .log("all()")
        .expect("reload log")
        .into_iter()
        .any(|change| change.bookmarks.iter().any(|name| name == "side"));
    assert!(
        !leftover,
        "removing the only target should delete the bookmark"
    );
}

#[test]
fn rename_bookmark_rejects_a_live_destination() {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["bookmark", "create", "source", "-r", "@"]);
    let repo = Repo::open(&fixture.path).expect("open repo");

    let err = repo
        .rename_bookmark("source", "main")
        .expect_err("main already exists");
    assert!(
        err.to_string().contains("already exists"),
        "unexpected error: {err}"
    );

    let names: Vec<_> = repo
        .list_bookmarks()
        .expect("list bookmarks")
        .into_iter()
        .filter(|bookmark| !bookmark.is_deleted)
        .map(|bookmark| bookmark.name)
        .collect();
    assert!(names.iter().any(|name| name == "source"));
    assert!(names.iter().any(|name| name == "main"));
}

#[test]
fn a_bookmark_known_only_to_the_backing_git_repo_is_local_only() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["bookmark", "create", "local-only", "-r", "@"]);
    run_jj_in(&repo_path, &["st"]);

    let bookmark = Repo::open(&repo_path)
        .expect("open repo")
        .list_bookmarks()
        .expect("list bookmarks")
        .into_iter()
        .find(|bookmark| bookmark.name == "local-only")
        .expect("local-only bookmark");

    assert!(!bookmark.is_tracking_remote);
    assert!(bookmark.tracked_remotes.is_empty());
    assert!(
        bookmark.available_remotes.is_empty(),
        "{:?}",
        bookmark.available_remotes
    );
}

#[test]
fn bookmark_names_git_cannot_store_are_rejected() {
    let fixture = LinearFixture::build();
    let repo = Repo::open(&fixture.path).expect("open repo");

    repo.create_bookmark("feat/x-y_z", "@").expect("valid name");
    let rejected = ["a b", "foo..bar", "foo.lock", "ti~lde"]
        .map(|bad| repo.create_bookmark(bad, "@").expect_err(bad))
        .into_iter()
        .chain([repo
            .rename_bookmark("feat/x-y_z", "a b")
            .expect_err("rename")]);
    for err in rejected {
        assert!(
            err.to_string().contains("not a valid bookmark name"),
            "{err}"
        );
    }

    let names: Vec<_> = repo
        .list_bookmarks()
        .expect("list bookmarks")
        .into_iter()
        .map(|bookmark| bookmark.name)
        .collect();
    assert!(names.contains(&"feat/x-y_z".to_owned()), "{names:?}");
    assert!(
        !names
            .iter()
            .any(|name| name.contains(' ') || name.contains(".."))
    );
}

#[test]
fn remote_only_bookmark_endpoint_resolves() {
    let (_work_dir, bob_path) = crate::stacked_pr::remote_bookmark_fixture();
    let repo = Repo::open(&bob_path).expect("open bob repo");
    let reserved = find_bookmark(&repo, "reserved");
    assert!(!reserved.has_local_target);

    let endpoint = RevsetEndpoint::for_bookmark(&reserved);
    let changes = repo
        .log(&endpoint.rev)
        .expect("resolve remote-only endpoint");
    assert_eq!(changes.len(), 1, "{}", endpoint.rev);
}
