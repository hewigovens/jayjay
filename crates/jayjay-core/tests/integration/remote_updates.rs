use jayjay_core::Repo;
use jj_test::{advance_remote_main, repo_with_remote, run_git, run_jj_in};

#[test]
fn a_check_reports_moved_and_deleted_tracked_bookmarks_until_they_are_fetched() {
    let (_dir, path, bare) = repo_with_remote("origin");
    run_jj_in(&path, &["bookmark", "create", "feature", "-r", "@-"]);
    run_jj_in(&path, &["git", "push", "-b", "feature"]);
    run_git(
        &bare,
        &["update-ref", "refs/heads/untracked", "refs/heads/main"],
    );
    run_jj_in(&path, &["git", "fetch"]);
    let moved = advance_remote_main(&bare);
    run_git(&bare, &["update-ref", "refs/heads/untracked", &moved]);
    run_git(&bare, &["update-ref", "-d", "refs/heads/feature"]);
    let repo = Repo::open(&path).unwrap();

    let updates = repo.check_remote_updates(&repo.sync_token()).unwrap();

    assert_eq!(updates, ["feature@origin", "main@origin"]);
    assert_eq!(repo.repository_context().unwrap().remote_updates, updates);

    repo.git_fetch(&repo.sync_token()).unwrap();
    assert!(repo.repository_context().unwrap().remote_updates.is_empty());

    advance_remote_main(&bare);
    let rechecked = repo.check_remote_updates(&repo.sync_token()).unwrap();
    assert!(rechecked.is_empty(), "checked again within the interval");
}

#[test]
fn an_unreachable_remote_reports_no_updates() {
    let (dir, path, _bare) = repo_with_remote("origin");
    let missing = dir.path().join("missing.git");
    run_jj_in(
        &path,
        &[
            "git",
            "remote",
            "set-url",
            "origin",
            missing.to_str().unwrap(),
        ],
    );
    let repo = Repo::open(&path).unwrap();

    let updates = repo.check_remote_updates(&repo.sync_token()).unwrap();

    assert!(updates.is_empty());
}

#[test]
fn bookmarks_fetched_or_pushed_after_a_check_are_not_reported() {
    let (_dir, path, bare) = repo_with_remote("origin");
    let repo = Repo::open(&path).unwrap();
    let checked = repo.check_remote_updates(&repo.sync_token()).unwrap();
    assert!(checked.is_empty());

    advance_remote_main(&bare);
    repo.git_fetch(&repo.sync_token()).unwrap();
    assert!(repo.repository_context().unwrap().remote_updates.is_empty());

    repo.describe("@", "work").unwrap();
    repo.create_bookmark("feature", "@").unwrap();
    repo.git_push("feature", &repo.sync_token()).unwrap();
    assert!(repo.repository_context().unwrap().remote_updates.is_empty());
}
