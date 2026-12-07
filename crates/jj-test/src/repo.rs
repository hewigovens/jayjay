use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use jayjay_core::diff::compute_file_diff_full;
use jayjay_core::{BookmarkInfo, ChangeInfo, DiffEditFileSelection, DiffEditRange, Repo};
use tempfile::TempDir;

use crate::template::copy_of;
use crate::{configure_test_user, git_stdout, init_colocated, run_git, run_jj_in};

static TEMPLATE: OnceLock<TempDir> = OnceLock::new();
static CONFLICT_TEMPLATE: OnceLock<TempDir> = OnceLock::new();

pub fn current_op_id(repo_path: &Path) -> String {
    let output = run_jj_in(repo_path, &["op", "log", "--no-graph", "--limit", "1"]);
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().next())
        .expect("current op id")
        .to_owned()
}

pub fn init_jj_repo() -> TempDir {
    copy_of(&TEMPLATE, build_initial_repo)
}

fn build_initial_repo(repo_path: &Path) {
    init_colocated(repo_path);
    configure_test_user(repo_path);
    fs::write(repo_path.join("hello.txt"), "hello from jayjay\n").expect("write initial file");
    run_jj_in(repo_path, &["describe", "-m", "initial change"]);
}

/// `@` merges the bookmarked `left` change with `right`, which conflict in `greeting.rs`; the repo config pins the builtin merge editor over the developer's own.
pub fn conflicted_repo() -> TempDir {
    copy_of(&CONFLICT_TEMPLATE, |path| {
        build_initial_repo(path);
        let greeting = |salutation: &str| {
            let body = format!(
                "fn greeting(name: &str) -> String {{\n    format!(\"{salutation}, {{name}}\")\n}}\n"
            );
            fs::write(path.join("greeting.rs"), body).expect("write greeting");
        };
        greeting("Hello");
        run_jj_in(path, &["describe", "-m", "base"]);
        run_jj_in(path, &["new", "@"]);
        greeting("Welcome from left");
        run_jj_in(path, &["describe", "-m", "left"]);
        run_jj_in(path, &["bookmark", "create", "left", "-r", "@"]);
        run_jj_in(path, &["new", "@-"]);
        greeting("Welcome from right");
        run_jj_in(path, &["describe", "-m", "right"]);
        run_jj_in(path, &["new", "left", "@"]);
        run_jj_in(
            path,
            &["config", "set", "--repo", "ui.merge-editor", ":builtin"],
        );
    })
}

/// `main` pushed to a bare remote named `remote`, with an undescribed `@` on top; returns the temp dir, repo, and bare remote paths.
pub fn repo_with_remote(remote: &str) -> (TempDir, PathBuf, PathBuf) {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let bare = temp_dir.path().join("remote.git");
    run_git(temp_dir.path(), &["init", "--bare", bare.to_str().unwrap()]);
    run_jj_in(
        &repo_path,
        &["git", "remote", "add", remote, bare.to_str().unwrap()],
    );
    run_jj_in(&repo_path, &["describe", "-m", "trunk"]);
    run_jj_in(&repo_path, &["bookmark", "create", "main", "-r", "@"]);
    run_jj_in(&repo_path, &["new"]);
    run_jj_in(&repo_path, &["git", "push", "-b", "main"]);
    (temp_dir, repo_path, bare)
}

/// Adds a commit to `main` in the bare remote; returns its id.
pub fn advance_remote_main(bare: &Path) -> String {
    let tree = git_stdout(bare, &["rev-parse", "refs/heads/main^{tree}"]);
    let commit = git_stdout(
        bare,
        &[
            "-c",
            "user.name=Alice",
            "-c",
            "user.email=alice@example.com",
            "commit-tree",
            &tree,
            "-p",
            "refs/heads/main",
            "-m",
            "pushed by someone else",
        ],
    );
    run_git(bare, &["update-ref", "refs/heads/main", &commit]);
    commit
}

/// A tracked file whose edit produces two separated change groups, for review-mark tests; returns its repo-relative path.
pub fn add_two_group_edit(repo_path: &Path) -> &'static str {
    let path = "review.txt";
    fs::write(
        repo_path.join(path),
        "one\ntwo\nthree\nfour\nfive\nsix\nseven\n",
    )
    .expect("write baseline");
    run_jj_in(repo_path, &["new", "-m", "review fixture"]);
    fs::write(
        repo_path.join(path),
        "changed one\ntwo\nthree\nfour\nfive\nsix\nchanged seven\n",
    )
    .expect("write two separated change groups");
    path
}

pub fn change_by_description<'a>(changes: &'a [ChangeInfo], description: &str) -> &'a ChangeInfo {
    changes
        .iter()
        .find(|change| change.description.trim() == description)
        .unwrap_or_else(|| panic!("missing change with description {description:?}"))
}

pub fn first_change(repo: &Repo, revset: &str) -> ChangeInfo {
    repo.log(revset)
        .expect("load changes")
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no change matches {revset:?}"))
}

pub fn find_bookmark(repo: &Repo, name: &str) -> BookmarkInfo {
    repo.list_bookmarks()
        .expect("list bookmarks")
        .into_iter()
        .find(|bookmark| bookmark.name == name)
        .unwrap_or_else(|| panic!("missing bookmark {name:?}"))
}

/// Reloads the log, for lookups after a mutation.
pub fn changed_paths(repo: &Repo, rev: &str) -> Vec<String> {
    let detail = repo.show_summary(rev).expect("show summary");
    detail.diff.into_iter().map(|hunk| hunk.path).collect()
}

pub fn find_change(repo: &Repo, description: &str) -> ChangeInfo {
    change_by_description(&repo.log("all()").expect("load changes"), description).clone()
}

fn hunk_for_path(repo: &Repo, rev: &str, path: &str) -> jayjay_core::DiffHunk {
    repo.show(rev)
        .expect("show change")
        .diff
        .into_iter()
        .find(|hunk| hunk.path == path)
        .unwrap_or_else(|| panic!("missing diff for {path} in {rev}"))
}

pub fn whole_file_selection(repo: &Repo, rev: &str, path: &str) -> DiffEditFileSelection {
    let hunk = hunk_for_path(repo, rev, path);
    let old_text = hunk.old.content.as_deref().unwrap_or_default();
    let new_text = hunk.new.content.as_deref().unwrap_or_default();
    let line_count = compute_file_diff_full(path, old_text, new_text, false)
        .lines
        .len() as u32;
    DiffEditFileSelection {
        path: hunk.path,
        old_path: hunk.old_path,
        old_content: hunk.old.content,
        new_content: hunk.new.content,
        hunk_type: hunk.hunk_type,
        line_ranges: vec![DiffEditRange {
            start_line: 1,
            end_line: line_count.max(1),
        }],
    }
}

pub fn selection_for_lines(
    repo: &Repo,
    rev: &str,
    path: &str,
    line_ranges: &[(u32, u32)],
) -> DiffEditFileSelection {
    let hunk = hunk_for_path(repo, rev, path);
    DiffEditFileSelection {
        path: hunk.path,
        old_path: hunk.old_path,
        old_content: hunk.old.content,
        new_content: hunk.new.content,
        hunk_type: hunk.hunk_type,
        line_ranges: line_ranges
            .iter()
            .map(|(start_line, end_line)| DiffEditRange {
                start_line: *start_line,
                end_line: *end_line,
            })
            .collect(),
    }
}

pub fn setup_source_change_with_child() -> (TempDir, PathBuf, Repo) {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(
        repo_path.join("notes.md"),
        "# moved content\n\nline for diffedit\n",
    )
    .expect("write notes file");
    repo.refresh_working_copy().expect("snapshot source change");
    repo.describe("@", "source change")
        .expect("describe source change");
    repo.new_change("@", "working copy child")
        .expect("create working copy child");

    (temp_dir, repo_path, repo)
}

/// A linear stack on a change described `base`: one change per description, each adding `<description>.txt`, the last one as the working copy.
pub fn setup_stack(descriptions: &[&str]) -> (TempDir, PathBuf, Repo) {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["describe", "-m", "base"]);
    for description in descriptions {
        run_jj_in(&repo_path, &["new", "-m", description]);
        fs::write(
            repo_path.join(format!("{description}.txt")),
            format!("{description}\n"),
        )
        .expect("write stack file");
    }
    run_jj_in(&repo_path, &["st"]);
    let repo = Repo::open(&repo_path).expect("open repo");

    (temp_dir, repo_path, repo)
}
