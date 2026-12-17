use std::fs;
use std::path::{Path, PathBuf};

use jayjay_core::{ChangeInfo, Repo};
use jj_test::{changed_paths, git_stdout, init_jj_repo, run_git, run_jj_in};
use tempfile::TempDir;

fn git_commit(repo_path: &Path, file: &str, message: &str) -> String {
    fs::write(repo_path.join(file), format!("{message}\n")).expect("write file");
    run_git(repo_path, &["add", "--", file]);
    run_git(
        repo_path,
        &[
            "-c",
            "user.name=Git User",
            "-c",
            "user.email=git@example.com",
            "commit",
            "-m",
            message,
        ],
    );
    git_stdout(repo_path, &["rev-parse", "HEAD"])
}

/// A colocated repository open on an empty `@`.
fn open_repo() -> (TempDir, PathBuf, Repo) {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["new"]);
    let repo = Repo::open(&repo_path).expect("open repo");
    (temp_dir, repo_path, repo)
}

fn working_copy(changes: &[ChangeInfo]) -> &ChangeInfo {
    changes
        .iter()
        .find(|change| change.is_working_copy)
        .expect("working copy")
}

#[test]
fn refresh_moves_the_working_copy_onto_an_external_git_commit() {
    let (_temp_dir, repo_path, repo) = open_repo();
    let before = repo.log("all()").expect("log").len();
    let committed = git_commit(&repo_path, "external.txt", "external commit");
    fs::write(repo_path.join("pending.txt"), "pending\n").expect("write pending edit");

    repo.refresh_working_copy().expect("refresh");

    let changes = repo.log("all()").expect("log");
    assert_eq!(working_copy(&changes).parents, [committed]);
    assert_eq!(
        changed_paths(&repo, "@"),
        ["pending.txt"],
        "the committed file must not stay in the working copy"
    );
    assert_eq!(
        changes.len(),
        before + 1,
        "the empty change Git committed past must not linger beside the commit"
    );
}

#[test]
fn refresh_imports_branches_git_moved() {
    let (_temp_dir, repo_path, repo) = open_repo();
    let target = git_stdout(&repo_path, &["rev-parse", "HEAD"]);
    run_git(&repo_path, &["branch", "external", "HEAD"]);

    repo.refresh_working_copy().expect("import new branch");
    let bookmark = |repo: &Repo| repo.log("external").map(|log| log[0].commit_id.id.clone());
    assert_eq!(bookmark(&repo).expect("imported bookmark"), target);

    run_git(&repo_path, &["branch", "-D", "external"]);
    repo.refresh_working_copy().expect("import deleted branch");
    assert!(
        bookmark(&repo).is_err(),
        "a deleted branch drops its bookmark"
    );
}

#[test]
fn refresh_checks_out_the_files_of_a_working_copy_git_rebased() {
    let (_temp_dir, repo_path, repo) = open_repo();
    let base = git_stdout(&repo_path, &["rev-parse", "HEAD"]);
    git_commit(&repo_path, "dropped.txt", "dropped by git");
    run_git(&repo_path, &["branch", "topic"]);
    repo.refresh_working_copy().expect("import topic");

    run_git(&repo_path, &["branch", "-f", "topic", &base]);
    repo.refresh_working_copy().expect("import moved topic");

    let changes = repo.log("all()").expect("log");
    assert_eq!(working_copy(&changes).parents, [base]);
    assert!(
        !repo_path.join("dropped.txt").exists(),
        "a file of the abandoned parent must leave the disk with it"
    );
    assert!(changed_paths(&repo, "@").is_empty());
}

#[test]
fn a_mutation_after_an_external_git_commit_builds_on_it() {
    let (_temp_dir, repo_path, repo) = open_repo();
    git_commit(&repo_path, "external.txt", "external commit");

    repo.describe("@-", "reworded in jj")
        .expect("describe the external commit");

    assert_eq!(
        git_stdout(&repo_path, &["show", "--format=%s", "--name-only"]),
        "reworded in jj\n\nexternal.txt"
    );
}

#[test]
fn a_moved_git_head_counts_as_a_working_copy_event() {
    let (_temp_dir, repo_path, repo) = open_repo();
    let event = [repo_path.join(".git/HEAD").display().to_string()];
    let is_relevant = |repo: &Repo| {
        repo.has_unignored_working_copy_paths(&event)
            .expect("classify event")
    };
    assert!(!is_relevant(&repo), "jj's own HEAD writes are not news");

    git_commit(&repo_path, "external.txt", "external commit");
    assert!(is_relevant(&repo));

    repo.refresh_working_copy().expect("refresh");
    assert!(!is_relevant(&repo), "an imported HEAD is settled");
}
