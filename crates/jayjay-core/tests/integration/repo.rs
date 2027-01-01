use std::fs;

use jayjay_core::dag::ChangeCommand;
use jayjay_core::diff::{ConflictLineKind, compute_file_diff_full};
use jayjay_core::{
    OpLogEntry, RecentOperations, Repo, ReviewOutputFormat, review_notes_output, workspace_root,
};
use jj_test::{
    DestinationPlacement, MoveFixture, change_by_description, changed_paths, current_op_id,
    find_change, git_stdout, init_jj_repo, repo_with_remote, run_git, run_jj, run_jj_in,
};

#[test]
fn hidden_remote_version_of_a_rewritten_bookmark_is_its_own_read_only_row() {
    let (_dir, repo_path, _bare) = repo_with_remote("origin");
    run_jj_in(&repo_path, &["describe", "-m", "pushed"]);
    run_jj_in(&repo_path, &["bookmark", "create", "feature", "-r", "@"]);
    run_jj_in(&repo_path, &["git", "push", "-b", "feature"]);
    run_jj_in(&repo_path, &["describe", "-m", "rewritten"]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let changes = repo
        .log("feature | feature@origin")
        .expect("load both versions");
    let local = change_by_description(&changes, "rewritten");
    let remote = change_by_description(&changes, "pushed");

    assert_eq!(local.change_id.id, remote.change_id.id);
    assert_eq!(local.selection_revision(), local.change_id.id);
    assert!(!local.is_immutable);
    assert_eq!(remote.selection_revision(), remote.commit_id.id);
    assert_eq!(ChangeCommand::available(remote), []);

    let evolog = repo.evolog(remote.selection_revision()).expect("evolog");
    assert_eq!(evolog[0].commit_id.id, remote.commit_id.id);
}

#[test]
fn hidden_remote_predecessor_of_divergent_change_is_not_divergent_in_log_or_detail() {
    let (_dir, repo_path, _bare) = repo_with_remote("origin");
    run_jj_in(&repo_path, &["describe", "-m", "pushed"]);
    run_jj_in(&repo_path, &["bookmark", "create", "feature", "-r", "@"]);
    run_jj_in(&repo_path, &["git", "push", "-b", "feature"]);
    let base_op = current_op_id(&repo_path);
    run_jj_in(&repo_path, &["describe", "-m", "left"]);
    run_jj_in(
        &repo_path,
        &["--at-op", &base_op, "describe", "-m", "right"],
    );

    let repo = Repo::open(&repo_path).expect("open repo");
    let changes = repo
        .log("divergent() | feature@origin")
        .expect("load divergent versions and hidden remote predecessor");
    let left = change_by_description(&changes, "left");
    let right = change_by_description(&changes, "right");
    let hidden = change_by_description(&changes, "pushed");

    assert!(left.is_divergent() && right.is_divergent());
    assert!(hidden.is_hidden() && !hidden.is_divergent());
    let detail = repo.show_summary(&hidden.commit_id).unwrap();
    assert!(detail.info.is_hidden() && !detail.info.is_divergent());
}

#[test]
fn show_summary_marks_divergent_revision_loaded_by_commit_id() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo_str = repo_path.to_str().expect("repo path utf-8");
    let base_op = current_op_id(&repo_path);

    fs::write(repo_path.join("hello.txt"), "left\n").expect("write left version");
    run_jj(&["-R", repo_str, "describe", "-m", "left version"]);

    fs::write(repo_path.join("hello.txt"), "right\n").expect("write right version");
    run_jj(&[
        "-R",
        repo_str,
        "--at-op",
        &base_op,
        "describe",
        "-m",
        "right version",
    ]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let changes = repo.log("all()").expect("load log");
    let divergent = changes
        .iter()
        .find(|change| change.is_divergent())
        .unwrap_or_else(|| {
            panic!(
                "missing divergent changes: {:?}",
                changes
                    .iter()
                    .map(|change| (
                        change.change_id.as_str(),
                        change.commit_id.as_str(),
                        change.description.as_str(),
                        change.is_divergent(),
                    ))
                    .collect::<Vec<_>>()
            )
        });
    assert!(
        divergent.is_divergent(),
        "log entries should mark duplicate change ids as divergent"
    );

    let detail = repo
        .show_summary(&divergent.commit_id)
        .expect("show divergent summary by commit id");
    assert!(
        detail.info.is_divergent(),
        "detail loaded by commit id should preserve divergent status"
    );
}

#[test]
fn annotate_attributes_each_line_to_the_change_that_last_touched_it() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["new", "-m", "edit greeting"]);
    fs::write(
        repo_path.join("hello.txt"),
        "hello from jayjay\nsecond line\n",
    )
    .expect("append line");
    let repo = Repo::open(&repo_path).expect("open repo");
    repo.refresh_working_copy().expect("snapshot");
    let changes = repo.log("all()").expect("log");
    let initial = change_by_description(&changes, "initial change");
    let edit = change_by_description(&changes, "edit greeting");

    let lines = repo.annotate_file("@", "hello.txt").expect("annotate");

    let attributed: Vec<_> = lines
        .iter()
        .map(|line| {
            (
                line.line_number,
                line.text.as_str(),
                line.change_id.id.as_str(),
            )
        })
        .collect();
    assert_eq!(
        attributed,
        [
            (1, "hello from jayjay", initial.change_id.id.as_str()),
            (2, "second line", edit.change_id.id.as_str()),
        ]
    );
    assert_eq!(lines[1].author, "test@example.com");
}

#[test]
fn acting_on_an_abandoned_commit_asks_to_reselect() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["new", "-m", "doomed"]);
    let repo = Repo::open(&repo_path).expect("open repo");
    let doomed = repo.log("@").expect("log")[0].commit_id.id.clone();
    run_jj_in(&repo_path, &["abandon", "@"]);

    let error = Repo::open(&repo_path)
        .expect("reopen repo")
        .rebase(&doomed, "root()", jayjay_core::RebaseMode::Source)
        .expect_err("an abandoned commit has no successor to act on");

    assert!(
        error.to_string().contains("no visible successor"),
        "{error}"
    );
}

#[test]
fn show_summary_reports_immutable_change() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");

    fs::write(repo_path.join("protected.txt"), "protected\n").expect("write protected file");
    run_jj_in(&repo_path, &["describe", "-m", "protected"]);
    run_jj_in(&repo_path, &["new", "-m", "child"]);
    run_git(&repo_path, &["tag", "release"]);
    run_jj_in(&repo_path, &["st"]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let protected = repo
        .log("all()")
        .expect("load graph")
        .into_iter()
        .find(|change| change.description.trim() == "protected")
        .expect("protected change present");
    assert!(protected.is_immutable, "fixture change must be immutable");

    let detail = repo
        .show_summary(&protected.commit_id)
        .expect("show protected summary");
    assert!(
        detail.info.is_immutable,
        "detail metadata must preserve the graph's immutability policy"
    );
    assert!(!detail.info.is_divergent());
}

#[test]
fn mutation_rejects_revset_matching_multiple_commits() {
    // resolve_commit takes the first stream entry, so an ambiguous revset must
    // be rejected like the jj CLI rather than silently rewriting one match.
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    repo.new_change("@", "child").expect("create child change");

    let err = repo
        .describe("@ | @-", "should not land")
        .expect_err("a multi-commit revset must fail, not pick one match");
    assert!(
        err.to_string()
            .contains("resolved to more than one revision"),
        "unexpected error: {err}"
    );
}

#[test]
fn show_file_materializes_conflicted_file_content() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo_str = repo_path.to_str().expect("repo path utf-8");

    fs::write(repo_path.join("hello.txt"), "line1\nline2\nline3\n").expect("write base");
    run_jj(&["-R", repo_str, "describe", "-m", "base"]);
    run_jj(&["-R", repo_str, "bookmark", "create", "main", "-r", "@"]);

    run_jj(&["-R", repo_str, "new", "-m", "main side"]);
    fs::write(repo_path.join("hello.txt"), "line1\nline2 MAIN\nline3\n").expect("write main");
    run_jj(&["-R", repo_str, "bookmark", "set", "main", "-r", "@"]);

    run_jj(&["-R", repo_str, "new", "-r", "main-", "-m", "feature side"]);
    fs::write(repo_path.join("hello.txt"), "line1\nline2 FEATURE\nline3\n").expect("write feature");
    run_jj(&["-R", repo_str, "rebase", "-r", "@", "-d", "main"]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let hunk = repo
        .show_file("@", "hello.txt")
        .expect("show conflicted file");
    let new_content = hunk.new.content.as_deref().expect("new content");

    assert!(
        !new_content.contains("<conflicted file>"),
        "conflict placeholder should not reach the diff view"
    );
    assert!(new_content.contains("<<<<<<< conflict 1 of 1"));
    assert!(new_content.contains("%%%%%%%"));
    assert!(new_content.contains(">>>>>>> conflict 1 of 1 ends"));
    assert_eq!(
        repo.file_content("@", "hello.txt").expect("file content"),
        new_content,
        "file content must carry the same materialized markers as the diff"
    );
    assert_eq!(repo.file_content("@", "missing.txt").expect("absent"), "");

    let diff = compute_file_diff_full(
        "hello.txt",
        hunk.old.content.as_deref().unwrap_or_default(),
        new_content,
        false,
    );
    assert!(
        diff.lines
            .iter()
            .any(|line| line.conflict_kind == ConflictLineKind::Start)
    );
    assert!(
        diff.lines
            .iter()
            .any(|line| line.conflict_kind == ConflictLineKind::End)
    );
}
#[test]
fn repo_operations_work_against_jj_fixture() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let current = repo.show("@").expect("show working copy");
    assert_eq!(current.info.description.trim_end(), "initial change");
    assert!(current.info.is_working_copy);
    assert!(
        (1..=current.info.change_id.len() as u32).contains(&current.info.change_id.short_len),
        "change_id_short_len out of range: {}",
        current.info.change_id.short_len
    );
    assert_eq!(current.diff.len(), 1, "expected initial file diff");
    assert_eq!(current.diff[0].path, "hello.txt");
    assert_eq!(current.diff[0].hunk_type, jayjay_core::HunkType::Added);
    assert_eq!(
        current.diff[0].new.content.as_deref(),
        Some("hello from jayjay\n")
    );

    let changes = repo.log("@ | ancestors(@, 5)").expect("read log");
    assert!(!changes.is_empty(), "expected at least one visible change");
    assert!(
        changes
            .iter()
            .any(|change| change.description.trim_end() == "initial change")
    );

    repo.describe("@", "renamed from core test")
        .expect("describe change");
    let renamed = repo.show("@").expect("show renamed change");
    assert_eq!(renamed.info.description, "renamed from core test");

    repo.new_change("@", "child change from core test")
        .expect("create child change");
    let child = repo.show("@").expect("show new working copy");
    assert_eq!(child.info.description.trim(), "child change from core test");
    assert!(child.info.is_working_copy);

    let updated_log = repo.log("@ | ancestors(@, 5)").expect("read updated log");
    assert!(
        updated_log
            .iter()
            .any(|change| change.description == "renamed from core test"),
        "expected parent change to remain visible after creating a child"
    );

    repo.create_bookmark("test-bookmark", "@")
        .expect("create bookmark");
    let bookmarks = repo.list_bookmarks().expect("list bookmarks");
    assert!(bookmarks.iter().any(|bookmark| {
        bookmark.name == "test-bookmark" && bookmark.change_id == child.info.change_id.id
    }));
}

#[test]
fn change_info_surfaces_git_tags() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo_str = repo_path.to_str().expect("repo path utf-8");

    // Move off the initial change so it gains a git commit that HEAD points to,
    // then tag it. A jj command imports the git tag into jj's view.
    run_jj(&["-R", repo_str, "new", "-m", "child change"]);
    run_git(&repo_path, &["tag", "v1.0", "HEAD"]);
    run_git(&repo_path, &["tag", "shipped", "HEAD"]);
    run_jj(&["-R", repo_str, "new", "-m", "grandchild change"]);
    run_git(&repo_path, &["tag", "v1.1", "HEAD"]);
    run_jj(&["-R", repo_str, "status"]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let changes = repo.log("all()").expect("load log");
    assert_eq!(
        change_by_description(&changes, "initial change").tags,
        ["shipped", "v1.0"]
    );
    assert_eq!(
        change_by_description(&changes, "child change").tags,
        ["v1.1"]
    );
    assert!(
        change_by_description(&changes, "grandchild change")
            .tags
            .is_empty(),
        "the untagged working copy must not pick up a tag"
    );

    let parent = repo.show("@--").expect("show tagged change");
    assert_eq!(parent.info.tags, ["shipped", "v1.0"]);
}
#[test]
fn refresh_working_copy_snapshots_uncommitted_changes() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(
        repo_path.join("hello.txt"),
        "hello from jayjay\nupdated in working copy\n",
    )
    .expect("update tracked file");
    fs::write(
        repo_path.join("notes.md"),
        "# scratch\n\nworking copy only\n",
    )
    .expect("write new file");

    repo.refresh_working_copy()
        .expect("snapshot working copy changes");

    let current = repo.show("@").expect("show refreshed working copy");
    assert!(current.info.is_working_copy);
    assert_eq!(
        current.diff.len(),
        2,
        "expected tracked and new file in diff"
    );

    let hello = current
        .diff
        .iter()
        .find(|hunk| hunk.path == "hello.txt")
        .expect("hello.txt diff");
    assert_eq!(hello.hunk_type, jayjay_core::HunkType::Added);
    assert_eq!(
        hello.new.content.as_deref(),
        Some("hello from jayjay\nupdated in working copy\n")
    );

    let notes = current
        .diff
        .iter()
        .find(|hunk| hunk.path == "notes.md")
        .expect("notes.md diff");
    assert_eq!(notes.hunk_type, jayjay_core::HunkType::Added);
    assert_eq!(
        notes.new.content.as_deref(),
        Some("# scratch\n\nworking copy only\n")
    );
}
#[test]
fn image_file_is_cached_and_surfaced_as_diff_preview() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    // Minimum-viable PNG-ish binary. extract_image_preview doesn't decode the
    // bytes — it only routes by extension — so any non-empty binary works.
    let png_bytes: Vec<u8> = vec![
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0xff, 0xfe, 0xfd, 0xfc,
    ];
    fs::write(repo_path.join("icon.png"), &png_bytes).expect("write png");
    repo.refresh_working_copy().expect("snapshot png add");

    let current = repo.show("@").expect("show working copy");
    let icon = current
        .diff
        .iter()
        .find(|hunk| hunk.path == "icon.png")
        .expect("icon.png in diff");

    assert_eq!(icon.hunk_type, jayjay_core::HunkType::Added);
    assert!(
        icon.old.preview.is_none() && icon.old.content.is_none(),
        "added file has no old side"
    );

    let Some(jayjay_core::DiffPreview::Image { path: cache_path }) = &icon.new.preview else {
        panic!(
            "expected DiffPreview::Image on new side, got {:?}",
            icon.new.preview
        );
    };

    let cached_bytes =
        fs::read(cache_path).unwrap_or_else(|err| panic!("read cache file {cache_path}: {err}"));
    assert_eq!(
        cached_bytes, png_bytes,
        "cache file contents must match the original bytes"
    );

    let new_content = icon.new.content.as_deref().unwrap_or("");
    assert!(
        new_content.starts_with("<image "),
        "new_content should be the image placeholder, got {new_content:?}"
    );

    repo.new_change("@", "").expect("new change");
    fs::remove_file(repo_path.join("icon.png")).expect("remove png");
    repo.refresh_working_copy().expect("snapshot png removal");
    let removed = repo.show("@").expect("show removal");
    let icon = removed
        .diff
        .iter()
        .find(|hunk| hunk.path == "icon.png")
        .expect("icon.png removal in diff");
    assert!(icon.new.preview.is_none() && icon.new.content.is_none());
}
#[test]
fn revert_change_uses_jj_revert_and_creates_reverse_change() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    repo.new_change("@", "child change")
        .expect("create child working copy");
    let reverted_id = repo.revert_change("@-").expect("revert parent change");

    let current = repo.show("@").expect("show unchanged working copy");
    assert_eq!(current.info.description.trim(), "child change");

    let changes = repo.log("all()").expect("log changes");
    let reverted = changes
        .iter()
        .find(|change| change.description.contains("Revert"))
        .expect("revert change");
    assert!(
        reverted.description.contains("Revert"),
        "expected revert description, got {:?}",
        reverted.description
    );
    assert_eq!(reverted.commit_id.id, reverted_id);
    assert_eq!(reverted.parents, vec![current.info.commit_id.id.clone()]);
    let reverted = repo.show(&reverted.change_id.id).expect("show revert");
    assert_eq!(
        reverted
            .diff
            .iter()
            .map(|hunk| hunk.path.as_str())
            .collect::<Vec<_>>(),
        ["hello.txt"],
        "the revert must take back the fixture's initial file"
    );
    assert!(
        reverted.diff[0].new.content.is_none(),
        "the file is removed again"
    );
}

#[test]
fn split_parallel_makes_a_sibling_and_moves_the_working_copy_to_the_remainder() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    run_jj_in(&repo_path, &["describe", "-m", "both files"]);
    run_jj_in(&repo_path, &["bookmark", "create", "topic", "-r", "@"]);
    fs::write(repo_path.join("other.txt"), "other\n").expect("write other");
    repo.refresh_working_copy().expect("snapshot");
    let original = repo.log("@").expect("log")[0].clone();

    repo.split("@", &["other.txt".to_owned()], "just other", true)
        .expect("parallel split");

    let changes = repo.log("all()").expect("log");
    let first = change_by_description(&changes, "just other");
    let remainder = change_by_description(&changes, "both files");
    assert_eq!(
        first.change_id.id, original.change_id.id,
        "the split-out part keeps the change id"
    );
    assert_ne!(remainder.change_id.id, original.change_id.id);
    assert_eq!(
        first.parents, remainder.parents,
        "parallel split makes siblings"
    );
    assert!(
        remainder.is_working_copy,
        "the working copy follows the remainder"
    );
    assert_eq!(
        remainder.bookmarks,
        ["topic"],
        "bookmarks follow the remainder"
    );
    assert_eq!(changed_paths(&repo, &first.commit_id.id), ["other.txt"]);
    assert_eq!(changed_paths(&repo, "@"), ["hello.txt"]);
}

#[test]
fn repository_context_lists_operations_without_snapshotting() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let ids = |entries: Vec<OpLogEntry>| entries.into_iter().map(|op| op.id.id).collect::<Vec<_>>();
    let before = ids(repo.op_log().expect("op log"));
    std::fs::write(repo_path.join("pending.txt"), "edit").expect("write file");

    let RecentOperations::Entries(operations) =
        repo.repository_context().expect("context").operations
    else {
        panic!("expected operation entries");
    };
    let listed = ids(operations);

    assert_eq!(listed, before);
    assert_eq!(repo.op_log().expect("op log").len(), before.len() + 1);
}

#[test]
fn recent_operations_reports_a_damaged_operation_store() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let RecentOperations::Entries(entries) = repo.recent_operations() else {
        panic!("expected operation entries on a fresh repository");
    };
    assert!(!entries.is_empty());

    let parent_id = &entries[0].parent_ids[0];
    fs::remove_file(
        repo_path
            .join(".jj/repo/op_store/operations")
            .join(parent_id),
    )
    .expect("remove parent operation");

    let RecentOperations::Failed(message) = repo.recent_operations() else {
        panic!("expected a failed walk");
    };
    assert!(!message.is_empty());
    assert!(matches!(
        repo.repository_context().expect("context").operations,
        RecentOperations::Failed(_)
    ));
}

#[test]
fn split_refuses_a_selection_that_no_longer_differs() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let before = repo.op_log().expect("op log").len();

    let err = repo
        .split("@", &["missing.txt".to_owned()], "nothing", false)
        .expect_err("a selection without changes must not split");

    assert!(err.to_string().contains("differ from the parent"), "{err}");
    assert_eq!(repo.op_log().expect("op log").len(), before);
}

#[test]
fn split_without_legacy_bookmark_behavior_keeps_bookmarks_on_the_split_out_part() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(
        &repo_path,
        &[
            "config",
            "set",
            "--repo",
            "split.legacy-bookmark-behavior",
            "false",
        ],
    );
    run_jj_in(&repo_path, &["describe", "-m", "both files"]);
    run_jj_in(&repo_path, &["bookmark", "create", "topic", "-r", "@"]);
    fs::write(repo_path.join("other.txt"), "other\n").expect("write other");
    let repo = Repo::open(&repo_path).expect("open repo");

    repo.split("@", &["other.txt".to_owned()], "just other", false)
        .expect("split");

    let changes = repo.log("all()").expect("log");
    assert!(change_by_description(&changes, "both files").is_working_copy);
    assert_eq!(
        change_by_description(&changes, "just other").bookmarks,
        ["topic"]
    );
    assert!(
        change_by_description(&changes, "both files")
            .bookmarks
            .is_empty()
    );
}

#[test]
fn move_to_working_copy_refuses_a_selection_that_does_not_differ() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    repo.new_change("@", "on top").expect("new change");
    let before = repo.op_log().expect("op log").len();

    let err = repo
        .move_to_working_copy("@-", &["missing.txt".to_owned()])
        .expect_err("nothing to move");

    assert!(err.to_string().contains("differ from the parent"), "{err}");
    assert_eq!(repo.op_log().expect("op log").len(), before);

    repo.new_change("@", "empty source").expect("empty change");
    repo.new_change("@", "on top of empty").expect("new change");
    let before = repo.op_log().expect("op log").len();
    let err = repo
        .move_to_working_copy("@-", &["hello.txt".to_owned()])
        .expect_err("an already-empty source must not be abandoned into @");
    assert!(err.to_string().contains("differ from the parent"), "{err}");
    assert_eq!(repo.op_log().expect("op log").len(), before);
    assert!(
        repo.log("all()")
            .expect("log")
            .iter()
            .any(|change| change.description.trim() == "empty source"),
        "the empty source must survive"
    );
    assert_eq!(
        repo.log("@").expect("log")[0].description.trim(),
        "on top of empty"
    );
}

#[test]
fn move_to_working_copy_abandons_an_emptied_source_and_keeps_its_message() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    repo.new_change("@", "on top").expect("new change");

    repo.move_to_working_copy("@-", &["hello.txt".to_owned()])
        .expect("move the only file");

    let changes = repo.log("all()").expect("log");
    assert!(
        changes
            .iter()
            .all(|change| change.description.trim() != "initial change"),
        "the emptied source is abandoned"
    );
    let head = &repo.log("@").expect("log")[0];
    assert_eq!(head.description.trim(), "on top\ninitial change");
    assert!(!head.is_empty);
    assert_eq!(
        repo.current_operation_description(),
        "move files to working copy"
    );
}

#[test]
fn move_files_into_an_ancestor_descendant_or_unrelated_change() {
    for placement in DestinationPlacement::ALL {
        let fixture = MoveFixture::build(
            placement,
            &[("move.txt", "moved\n"), ("keep.txt", "kept\n")],
            &[("dest.txt", "dest\n")],
        );
        let MoveFixture {
            repo, source, dest, ..
        } = &fixture;

        repo.move_files(source, dest, &["move.txt".to_owned()])
            .expect("move files");

        assert_eq!(
            changed_paths(repo, dest),
            ["dest.txt", "move.txt"],
            "{placement:?}"
        );
        assert_eq!(changed_paths(repo, source), ["keep.txt"], "{placement:?}");
        assert_eq!(
            repo.file_content(dest, "move.txt").expect("moved content"),
            "moved\n"
        );
        assert_eq!(repo.current_operation_description(), "move files");

        let undo_id = repo.undo_state().operation_id;
        repo.undo(&undo_id).expect("undo");
        assert_eq!(changed_paths(repo, dest), ["dest.txt"], "{placement:?}");
        assert_eq!(
            changed_paths(repo, source),
            ["keep.txt", "move.txt"],
            "{placement:?}"
        );
    }
}

#[test]
fn move_files_out_of_the_working_copy_abandons_it_once_emptied() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    repo.new_change("@", "dest").expect("new dest");
    let dest_id = find_change(&repo, "dest").change_id.id;
    run_jj_in(&repo_path, &["new", "@-", "-m", "wc"]);
    fs::write(repo_path.join("moved.txt"), "from wc\n").expect("write moved");

    repo.move_files("@", &dest_id, &["moved.txt".to_owned()])
        .expect("move out of @");

    assert_eq!(find_change(&repo, "dest\nwc").change_id.id, dest_id);
    assert_eq!(changed_paths(&repo, &dest_id), ["moved.txt"]);
    repo.refresh_working_copy().expect("the new @ is valid");
    let head = &repo.log("@").expect("log @")[0];
    assert!(
        head.is_empty && head.description.is_empty(),
        "a new empty @ replaces the abandoned one"
    );
    assert!(!repo_path.join("moved.txt").exists());
}

#[test]
fn move_files_records_a_conflict_at_the_destination() {
    let fixture = MoveFixture::build(
        DestinationPlacement::Unrelated,
        &[("hello.txt", "source edit\n"), ("keep.txt", "keep\n")],
        &[("hello.txt", "dest edit\n")],
    );
    let MoveFixture {
        repo, source, dest, ..
    } = &fixture;

    repo.move_files(source, dest, &["hello.txt".to_owned()])
        .expect("a conflicting move succeeds");

    assert_eq!(repo.resolve_list(dest).expect("conflicts"), ["hello.txt"]);
    assert_eq!(changed_paths(repo, source), ["keep.txt"]);
}

#[test]
fn move_files_refuses_immutable_changes_and_a_move_into_itself() {
    let fixture = MoveFixture::build(
        DestinationPlacement::Unrelated,
        &[("source.txt", "source\n")],
        &[],
    );
    let MoveFixture {
        path,
        repo,
        source,
        dest,
        ..
    } = &fixture;
    let frozen = "root()+";
    run_jj_in(path, &["tag", "set", "release", "-r", frozen]);
    repo.refresh_working_copy().expect("reload");
    let ops_before = repo.op_log().expect("op log").len();

    for (from, into, refusal) in [
        (frozen, dest.as_str(), "immutable"),
        (source.as_str(), frozen, "immutable"),
        (source.as_str(), source.as_str(), "into itself"),
    ] {
        let err = repo
            .move_files(from, into, &["hello.txt".to_owned()])
            .expect_err(refusal);
        assert!(err.to_string().contains(refusal), "{err}");
    }
    assert_eq!(repo.op_log().expect("op log").len(), ops_before);
}

#[test]
fn merge_accepts_an_ancestor_parent_and_rejects_a_repeated_one() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    repo.describe("@", "parent").expect("describe parent");
    repo.new_change("@", "child").expect("create child");

    let parent = "description(\"parent\")".to_owned();
    repo.merge(&[parent.clone(), parent.clone()])
        .expect_err("one change cannot be both parents");

    repo.merge(&[parent, "description(\"child\")".to_owned()])
        .expect("jj new accepts an ancestor of another parent");
    let merge = repo.show("@").expect("show merge").info;
    assert_eq!(merge.parents.len(), 2);
}

/// Look up a revision in the log by its description (trimmed).
#[test]
fn squash_merges_descriptions_and_moves_content_into_parent() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    // Parent A with its own file, child B (working copy) with a distinct file.
    fs::write(repo_path.join("a.txt"), "from A\n").expect("write a.txt");
    repo.refresh_working_copy().expect("snapshot A");
    repo.describe("@", "base msg").expect("describe A");
    repo.new_change("@", "child msg").expect("create child B");
    fs::write(repo_path.join("b.txt"), "from B\n").expect("write b.txt");
    repo.refresh_working_copy().expect("snapshot B");

    repo.squash("@", None).expect("squash B into A");

    let parent = repo.show("@-").expect("show squashed parent");
    assert_eq!(
        parent.info.description.trim(),
        "base msg\nchild msg",
        "dest description must come first, then source"
    );

    let added: Vec<&str> = parent
        .diff
        .iter()
        .filter(|hunk| hunk.hunk_type == jayjay_core::HunkType::Added)
        .map(|hunk| hunk.path.as_str())
        .collect();
    assert!(
        added.contains(&"a.txt") && added.contains(&"b.txt"),
        "squashed parent must hold both files, got {added:?}"
    );
    let b_file = parent
        .diff
        .iter()
        .find(|hunk| hunk.path == "b.txt")
        .expect("b.txt landed in parent");
    assert_eq!(b_file.new.content.as_deref(), Some("from B\n"));
}

#[test]
fn squash_with_empty_source_description_leaves_dest_unchanged() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    repo.describe("@", "kept description").expect("describe A");
    // Child B has no description but does carry a file edit to squash.
    repo.new_change("@", "").expect("create empty-desc child B");
    fs::write(repo_path.join("b.txt"), "from B\n").expect("write b.txt");
    repo.refresh_working_copy().expect("snapshot B");

    repo.squash("@", None).expect("squash empty-desc child");

    let parent = repo.show("@-").expect("show squashed parent");
    assert_eq!(
        parent.info.description.trim(),
        "kept description",
        "empty source description must not alter the destination"
    );
    assert!(
        parent.diff.iter().any(|hunk| hunk.path == "b.txt"),
        "child content must still land in the destination"
    );
}

#[test]
fn squash_into_explicit_grandparent_target() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    // Grandparent G -> parent P -> child C (working copy).
    repo.describe("@", "grandparent").expect("describe G");
    repo.new_change("@", "parent").expect("create P");
    repo.new_change("@", "child").expect("create C");
    fs::write(repo_path.join("c.txt"), "from C\n").expect("write c.txt");
    repo.refresh_working_copy().expect("snapshot C");

    // Squash C directly into the grandparent, skipping the parent.
    repo.squash("@", Some("@--"))
        .expect("squash into grandparent");

    let changes = repo.log("all()").expect("log changes");
    let grandparent = change_by_description(&changes, "grandparent\nchild");
    let detail = repo.show(&grandparent.commit_id).expect("show grandparent");
    let c_file = detail
        .diff
        .iter()
        .find(|hunk| hunk.path == "c.txt")
        .expect("child content must land in the grandparent");
    assert_eq!(c_file.new.content.as_deref(), Some("from C\n"));

    // The intermediate parent retains its own identity and gains no content.
    let parent = change_by_description(&changes, "parent");
    let parent_detail = repo.show(&parent.commit_id).expect("show parent");
    assert!(
        !parent_detail.diff.iter().any(|hunk| hunk.path == "c.txt"),
        "content must not pass through the skipped parent"
    );
}

#[test]
fn squash_into_follows_a_working_copy_rewritten_by_the_snapshot() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    fs::write(repo_path.join("a.txt"), "from A\n").expect("write a.txt");
    repo.describe("@", "source").expect("describe A");
    repo.new_change("@", "target").expect("create B");
    let target = repo.show("@").expect("show target").info;
    fs::write(repo_path.join("work.txt"), "fresh edit\n").expect("write unsnapshotted edit");

    repo.squash("@-", Some(&target.commit_id.id))
        .expect("squash into the stale working-copy commit id");

    let changes = repo.log("all()").expect("log after squash");
    let versions = changes
        .iter()
        .filter(|change| change.change_id.id == target.change_id.id)
        .count();
    assert_eq!(versions, 1, "the squash must not leave a divergent target");
    let paths = changed_paths(&repo, "@");
    assert!(paths.contains(&"a.txt".to_owned()) && paths.contains(&"work.txt".to_owned()));
}

#[test]
fn open_fails_on_conflict_markers_in_global_gitconfig() {
    if let Ok(repo_path) = std::env::var("JAYJAY_BROKEN_GITCONFIG_REPO") {
        let error = match Repo::open(std::path::Path::new(&repo_path)) {
            Ok(_) => panic!("conflicted global gitconfig should fail to open"),
            Err(error) => error,
        };
        let message = error.to_string();
        assert!(
            message.contains("failed to load repo") && message.contains("configuration"),
            "open should report the unreadable git configuration, got: {message}"
        );
        return;
    }

    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let broken = temp_dir.path().join("broken.gitconfig");
    fs::write(
        &broken,
        "[user]\n\tname = Test\n<<<<<<< Conflict 1 of 1\n\temail = a@b.com\n=======\n\temail = c@d.com\n>>>>>>> Conflict 1 of 1 ends\n",
    )
    .expect("write conflicted gitconfig");

    // Keep GIT_CONFIG_GLOBAL out of this process so parallel jj fixtures stay valid.
    let output = std::process::Command::new(std::env::current_exe().expect("test executable"))
        .arg("repo::open_fails_on_conflict_markers_in_global_gitconfig")
        .arg("--exact")
        .env("JAYJAY_BROKEN_GITCONFIG_REPO", &repo_path)
        .env("GIT_CONFIG_GLOBAL", &broken)
        .output()
        .expect("run isolated child");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "child must run exactly this test and pass\nstdout:\n{stdout}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn squash_into_itself_changes_nothing() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    repo.new_change("@", "child").expect("new child change");
    fs::write(repo_path.join("a.txt"), "edit\n").expect("write a.txt");
    repo.refresh_working_copy().expect("snapshot");
    let before = current_op_id(&repo_path);

    repo.squash("@", Some("@")).expect("squash into itself");

    assert_eq!(current_op_id(&repo_path), before);
    assert!(changed_paths(&repo, "@").contains(&"a.txt".to_owned()));
}

#[test]
fn squash_root_commit_is_rejected() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let err = repo
        .squash("root()", None)
        .expect_err("squashing the root commit must fail");
    assert!(
        err.to_string().contains("immutable"),
        "unexpected error: {err}"
    );
}

#[test]
fn squash_snapshots_unsnapshotted_working_copy_edit() {
    // Regression: mutations must snapshot the working copy first, or the
    // post-transaction checkout discards on-disk edits that were never snapshotted.
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    repo.new_change("@", "child").expect("new child change");
    fs::write(repo_path.join("notes.md"), "edit in progress\n").expect("disk edit");

    repo.squash("@", None).expect("squash @ into parent");

    let parent = repo.show("@-").expect("show parent");
    let notes = parent
        .diff
        .iter()
        .find(|hunk| hunk.path == "notes.md")
        .expect("squash must capture the un-snapshotted disk edit");
    assert_eq!(notes.new.content.as_deref(), Some("edit in progress\n"));
}

#[test]
fn loaded_repo_knows_when_an_operation_landed_elsewhere() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    assert!(repo.is_at_operation_head().expect("read heads"));

    run_jj_in(&repo_path, &["describe", "-m", "elsewhere"]);
    assert!(!repo.is_at_operation_head().expect("read heads"));

    repo.refresh_working_copy()
        .expect("snapshot adopts the head");
    assert!(repo.is_at_operation_head().expect("read heads"));
}

#[test]
fn log_reports_immutability_from_the_current_operation() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["describe", "-m", "protected"]);
    run_jj_in(&repo_path, &["new", "-m", "child"]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let before = repo.log("all()").expect("log all");
    assert!(!change_by_description(&before, "protected").is_immutable);

    run_git(&repo_path, &["tag", "release"]);
    run_jj_in(&repo_path, &["st"]);
    repo.refresh_working_copy()
        .expect("adopt the operation that imported the tag");

    let after = repo.log("all()").expect("log all again");
    assert!(
        change_by_description(&after, "protected").is_immutable,
        "a tag imported by a later operation must make its ancestors immutable"
    );
}

#[test]
fn log_reloads_immutability_config_without_a_new_operation() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["describe", "-m", "protected"]);
    run_jj_in(&repo_path, &["new", "-m", "child"]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let before = repo.log("all()").expect("load log");
    assert!(!change_by_description(&before, "protected").is_immutable);
    let operation = current_op_id(&repo_path);

    for (heads, immutable) in [("@-", true), ("none()", false)] {
        run_jj_in(
            &repo_path,
            &[
                "config",
                "set",
                "--repo",
                "revset-aliases.\"immutable_heads()\"",
                heads,
            ],
        );
        repo.refresh_working_copy().expect("reload settings");
        assert_eq!(current_op_id(&repo_path), operation);
        let changes = repo.log("all()").expect("reload log");
        assert_eq!(
            change_by_description(&changes, "protected").is_immutable,
            immutable,
            "immutable_heads() = {heads}"
        );
    }
}

#[test]
fn log_graph_keeps_each_stack_contiguous_with_the_working_copy_stack_first() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    for (parent, description) in [
        ("@", "a1"),
        ("@-", "b1"),
        ("subject(exact:a1)", "a2"),
        ("subject(exact:b1)", "b2"),
        ("subject(exact:a2)", "a3"),
        ("subject(exact:b2)", "b3"),
    ] {
        run_jj_in(&repo_path, &["new", parent, "-m", description]);
    }
    let repo = Repo::open(&repo_path).expect("open repo");

    let order: Vec<String> = repo
        .log_graph("subject(exact:a1):: | subject(exact:b1)::")
        .expect("log")
        .into_iter()
        .map(|entry| entry.change.description.trim().to_owned())
        .collect();
    assert_eq!(order, ["b3", "b2", "b1", "a3", "a2", "a1"]);
}

#[test]
fn log_graph_dates_a_change_by_its_last_rewrite() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(
        &repo_path,
        &["metaedit", "--author-timestamp", "2020-01-01T00:00:00Z"],
    );
    let repo = Repo::open(&repo_path).expect("open repo");

    let head = &repo.log_graph("@").expect("log")[0].change;
    assert_eq!(head.author.timestamp_millis, 1_577_836_800_000);
    assert!(head.committed_at_millis > head.author.timestamp_millis);
}

#[test]
fn log_emptiness_and_bookmarks_follow_new_operations_on_one_repo() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    repo.new_change("@", "").expect("new change");
    let head = &repo.log_graph("@").expect("log")[0].change;
    assert!(head.is_empty && head.bookmarks.is_empty());

    repo.create_bookmark("zeta", "@").expect("create zeta");
    repo.create_bookmark("alpha", "@").expect("create alpha");
    let head = &repo.log_graph("@").expect("log")[0].change;
    assert_eq!(head.bookmarks, ["alpha", "zeta"]);

    fs::write(repo_path.join("hello.txt"), "edited\n").expect("edit hello");
    repo.refresh_working_copy().expect("snapshot");
    let head = &repo.log_graph("@").expect("log")[0].change;
    assert!(!head.is_empty);
    assert_eq!(head.bookmarks, ["alpha", "zeta"]);
}

#[test]
fn jj_commit_describes_the_working_copy_and_starts_an_empty_child() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    fs::write(repo_path.join("hello.txt"), "committed\n").expect("edit hello");

    repo.jj_commit("finish hello").expect("commit");

    let changes = repo.log("all()").expect("log");
    let committed = change_by_description(&changes, "finish hello");
    let head = changes
        .iter()
        .find(|change| change.is_working_copy)
        .expect("working copy");
    assert!(!committed.is_empty && !committed.is_working_copy);
    assert_eq!(head.description, "");
    assert_eq!(head.parents, vec![committed.commit_id.id.clone()]);
    assert!(head.is_empty, "the new working copy must start empty");
    assert_eq!(
        fs::read_to_string(repo_path.join("hello.txt")).expect("read hello"),
        "committed\n",
        "the committed edit must stay on disk"
    );
    assert_eq!(
        git_stdout(&repo_path, &["rev-parse", "HEAD"]),
        committed.commit_id.id,
        "the colocated Git HEAD must follow @'s parent"
    );
}

#[test]
fn native_bookmark_moves_reach_the_colocated_git_refs() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    repo.create_bookmark("topic", "@").expect("create bookmark");

    assert_eq!(
        git_stdout(&repo_path, &["rev-parse", "refs/heads/topic"]),
        repo.log("@").expect("log")[0].commit_id.id
    );
}

#[test]
fn op_log_snapshots_pending_edits_before_listing() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    fs::write(repo_path.join("hello.txt"), "pending\n").expect("edit hello");

    let entries = repo.op_log().expect("op log");

    assert!(entries[0].is_current);
    assert_eq!(entries[0].description, "snapshot working copy");
}

#[test]
fn op_log_matches_the_cli_listing() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    repo.describe("@", "described natively").expect("describe");

    let entries = repo.op_log().expect("op log");
    let cli = run_jj_in(
        &repo_path,
        &[
            "op",
            "log",
            "--no-graph",
            "--limit",
            "20",
            "-T",
            r#"self.id() ++ "\t" ++ self.description() ++ "\t" ++ self.time().start().format("%s") ++ "\n""#,
        ],
    );
    let cli: Vec<Vec<&str>> = std::str::from_utf8(&cli.stdout)
        .expect("utf8")
        .lines()
        .map(|line| line.split('\t').collect())
        .collect();

    assert_eq!(entries.len(), cli.len());
    for (entry, line) in entries.iter().zip(&cli) {
        assert_eq!(entry.id.id, line[0]);
        assert_eq!(
            entry.timestamp_millis / 1000,
            line[2].parse::<i64>().expect("epoch seconds")
        );
    }
    assert!(entries[0].is_current);
    assert!(entries[1..].iter().all(|entry| !entry.is_current));
    assert_eq!(entries[0].description, "describe");
    assert_eq!(repo.current_operation_description(), "describe");
    let fixture_describe = cli[1][1]
        .strip_prefix("describe commit ")
        .expect("the fixture's CLI describe carries a full commit id");
    assert_eq!(fixture_describe.len(), 40);
    assert_eq!(
        entries[1].description,
        format!("describe commit {}", &fixture_describe[..12])
    );
}

#[test]
fn op_restore_returns_the_view_to_the_target_operation() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let before = repo.op_log().expect("op log")[0].id.id.clone();
    repo.describe("@", "rewritten").expect("describe");
    assert_eq!(
        repo.log("@").expect("log")[0].description.trim(),
        "rewritten"
    );

    repo.op_restore(&before).expect("restore");

    assert_eq!(
        repo.log("@").expect("log")[0].description.trim(),
        "initial change"
    );
    let entries = repo.op_log().expect("op log");
    assert!(entries[0].is_current);
    assert_eq!(
        entries[0].description,
        format!("restore to operation {}", &before[..12])
    );
    assert!(repo.op_restore("0000000000000000").is_err());
}

#[test]
fn undo_and_redo_walk_the_operation_stack() {
    let temp_dir = init_jj_repo();
    let repo = Repo::open(&temp_dir.path().join("repo")).expect("open repo");
    let description = |repo: &Repo| repo.log("@").expect("log")[0].description.trim().to_owned();
    repo.describe("@", "first").expect("describe");
    repo.describe("@", "second").expect("describe");
    let state = repo.undo_state();
    assert_eq!(state.undo_description.as_deref(), Some("describe"));
    assert_eq!(state.redo_description, None);

    assert_eq!(
        repo.undo(&state.operation_id).expect("undo").as_deref(),
        Some("describe")
    );
    assert_eq!(description(&repo), "first");
    assert!(
        repo.op_log().expect("op log")[0]
            .description
            .starts_with("undo: restore to operation ")
    );
    assert!(
        repo.undo(&repo.undo_state().operation_id)
            .expect("undo again")
            .is_some()
    );
    assert_eq!(description(&repo), "initial change");

    let state = repo.undo_state();
    assert_eq!(state.redo_description.as_deref(), Some("describe"));
    let stale = state.operation_id;
    assert!(repo.redo(&stale).expect("redo").is_some());
    assert_eq!(description(&repo), "first");
    assert_eq!(
        repo.undo(&stale).expect("stale undo"),
        None,
        "a moved-on repo must not be undone"
    );
    assert_eq!(description(&repo), "first");
    assert!(
        repo.redo(&repo.undo_state().operation_id)
            .expect("redo again")
            .is_some()
    );
    assert_eq!(description(&repo), "second");

    let state = repo.undo_state();
    assert_eq!(state.redo_description, None);
    assert!(repo.redo(&state.operation_id).is_err());
}

#[test]
fn mutation_receipt_survives_a_concurrent_action_and_ignores_refreshes() {
    let temp_dir = init_jj_repo();
    let repo = Repo::open(&temp_dir.path().join("repo")).expect("open repo");
    jayjay_core::take_mutation_operation_id();
    repo.describe("@", "first").expect("first action");
    let first = repo.undo_state().operation_id;
    std::thread::scope(|scope| {
        scope
            .spawn(|| repo.describe("@", "second").expect("second action"))
            .join()
            .unwrap();
    });
    repo.refresh_working_copy().expect("refresh");
    assert_ne!(repo.undo_state().operation_id, first);
    assert_eq!(
        jayjay_core::take_mutation_operation_id(),
        Some(first.clone())
    );
    assert_eq!(repo.undo(&first).expect("stale receipt"), None);
    assert_eq!(repo.log("@").unwrap()[0].description.trim(), "second");

    fs::write(repo.path().join("pending.txt"), "pending edits").unwrap();
    repo.refresh_working_copy().expect("snapshot");
    assert_eq!(jayjay_core::take_mutation_operation_id(), None);
}

#[test]
fn undoing_file_deletion_restores_the_unsnapshotted_contents() {
    let temp_dir = init_jj_repo();
    let repo = Repo::open(&temp_dir.path().join("repo")).expect("open repo");
    let file = repo.path().join("hello.txt");
    fs::write(&file, "unsaved contents").unwrap();
    repo.delete_files(&["hello.txt".to_owned()])
        .expect("delete");
    assert!(!file.exists());
    let operation = jayjay_core::take_mutation_operation_id().expect("deletion receipt");
    assert!(repo.undo(&operation).expect("undo deletion").is_some());
    assert_eq!(fs::read_to_string(file).unwrap(), "unsaved contents");
}

#[test]
fn undo_stops_at_a_working_copy_snapshot() {
    let temp_dir = init_jj_repo();
    let repo = Repo::open(&temp_dir.path().join("repo")).expect("open repo");
    let file = repo.path().join("added.txt");
    fs::write(&file, "new edits").unwrap();
    repo.refresh_working_copy().expect("snapshot");
    let state = repo.undo_state();
    assert_eq!(state.undo_description, None);
    assert!(repo.undo(&state.operation_id).is_err());
    assert!(file.exists());
    assert_eq!(repo.undo_state().operation_id, state.operation_id);

    repo.describe("@", "work").expect("describe");
    let state = repo.undo_state();
    assert_eq!(
        repo.undo(&state.operation_id).expect("undo").as_deref(),
        Some("describe")
    );
    assert!(file.exists());
    let state = repo.undo_state();
    assert_eq!(state.undo_description, None);
    assert_eq!(
        repo.redo(&state.operation_id).expect("redo").as_deref(),
        Some("describe")
    );
    assert!(file.exists());
    assert_eq!(repo.log("@").unwrap()[0].description.trim(), "work");
}

#[test]
fn undo_reverts_ignore_and_untrack_one_step_at_a_time() {
    let temp_dir = init_jj_repo();
    let path = temp_dir.path().join("repo");
    let repo = Repo::open(&path).expect("open repo");
    fs::write(path.join("secret.env"), "token").unwrap();
    repo.refresh_working_copy().expect("snapshot");
    repo.ignore_and_untrack(&["secret.env".to_owned()])
        .expect("ignore and untrack");
    let tracked =
        || String::from_utf8_lossy(&run_jj_in(&path, &["file", "list"]).stdout).into_owned();
    assert!(!tracked().contains("secret.env"));

    repo.undo(&repo.undo_state().operation_id)
        .expect("undo untrack");
    assert!(tracked().contains("secret.env"));
    assert!(path.join(".gitignore").exists());

    repo.undo(&repo.undo_state().operation_id)
        .expect("undo ignore");
    assert!(!path.join(".gitignore").exists());
    assert_eq!(
        fs::read_to_string(path.join("secret.env")).unwrap(),
        "token"
    );
}

#[test]
fn a_new_operation_invalidates_redo() {
    let temp_dir = init_jj_repo();
    let repo = Repo::open(&temp_dir.path().join("repo")).expect("open repo");
    repo.describe("@", "first").unwrap();
    repo.undo(&repo.undo_state().operation_id).unwrap();
    assert!(repo.undo_state().redo_description.is_some());
    repo.describe("@", "replacement").unwrap();
    let state = repo.undo_state();
    assert_eq!(state.redo_description, None);
    assert!(repo.redo(&state.operation_id).is_err());
    assert_eq!(repo.log("@").unwrap()[0].description.trim(), "replacement");
}

#[test]
fn undo_refuses_a_merge_of_concurrent_operations() {
    let temp_dir = init_jj_repo();
    let path = temp_dir.path().join("repo");
    let base = Repo::open(&path).unwrap().undo_state().operation_id;
    run_jj_in(&path, &["--at-op", &base, "describe", "-m", "one"]);
    run_jj_in(&path, &["--at-op", &base, "describe", "-m", "two"]);
    let repo = Repo::open(&path).unwrap();
    let state = repo.undo_state();
    assert_eq!(state.undo_description, None);
    assert!(repo.undo(&state.operation_id).is_err());
    let entries = repo.op_log().unwrap();
    assert_eq!(entries[0].parent_ids.len(), 2);
}

#[test]
fn undo_runs_out_at_the_operation_that_added_the_workspace() {
    let temp_dir = init_jj_repo();
    let repo = Repo::open(&temp_dir.path().join("repo")).expect("open repo");
    repo.describe("@", "work").expect("describe");
    for _ in 0..8 {
        let state = repo.undo_state();
        if state.undo_description.is_none() {
            return;
        }
        repo.undo(&state.operation_id)
            .expect("an offered undo must succeed");
    }
    panic!("undo never ran out");
}

#[test]
fn undo_skips_operations_from_another_workspace() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let dest = temp_dir.path().join("repo-feature");
    repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
        .expect("workspace add");
    let feature = Repo::open(&dest).expect("open feature workspace");
    feature.describe("@", "feature work").expect("describe");

    let repo = Repo::open(&repo_path).expect("reopen repo");
    let state = repo.undo_state();
    assert_eq!(state.undo_description, None);
    assert!(repo.undo(&state.operation_id).is_err());
    let reason = repo.undo_unavailable_reason().expect("undo is unavailable");
    assert!(reason.contains("feature"), "{reason}");
}

#[test]
fn op_restore_refuses_an_operation_that_predates_this_workspace() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let before = repo.op_log().expect("op log")[0].id.id.clone();
    let dest = temp_dir.path().join("repo-feature");
    repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
        .expect("workspace add");
    let feature = Repo::open(&dest).expect("open feature workspace");

    let err = feature
        .op_restore(&before)
        .expect_err("restore must be refused");

    assert!(
        err.to_string().contains("predates workspace 'feature'"),
        "{err}"
    );
    assert!(
        feature
            .workspace_list()
            .expect("workspaces")
            .iter()
            .any(|ws| ws.name == "feature")
    );
}

#[test]
fn co_authors_credit_trailers_and_a_distinct_committer_but_not_github_web_flow_or_no_identity() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo_str = repo_path.to_str().expect("repo path utf-8");
    let description = "fix\n\nbody\n\nCo-authored-by: Bob <bob@example.com>\nCo-authored-by: alice <ALICE@example.com>\nCo-authored-by: bob <BOB@example.com>\n";
    run_jj(&["-R", repo_str, "describe", "-m", description]);
    run_jj(&[
        "-R",
        repo_str,
        "metaedit",
        "--author",
        "Alice <alice@example.com>",
    ]);
    run_jj(&["-R", repo_str, "new", "-m", "merged"]);
    run_jj(&[
        "-R",
        repo_str,
        "--config=user.email=noreply@github.com",
        "metaedit",
        "--author",
        "Alice <alice@example.com>",
    ]);
    run_jj(&[
        "-R",
        repo_str,
        "new",
        "-m",
        "from home\n\nCo-authored-by: Alice <alice@other.example>",
    ]);
    run_jj(&[
        "-R",
        repo_str,
        "--config=user.name=Alice",
        "--config=user.email=alice@home.example",
        "metaedit",
        "--author",
        "Alice <alice@example.com>",
    ]);
    run_jj(&[
        "-R",
        repo_str,
        "--config=user.name=''",
        "--config=user.email=''",
        "new",
    ]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let info = |rev: &str| repo.show_summary(rev).expect("show summary").info;
    let co_authors = |rev: &str| {
        info(rev)
            .co_authors
            .into_iter()
            .map(|p| p.email)
            .collect::<Vec<_>>()
    };
    assert_eq!(co_authors("@---"), ["bob@example.com", "test@example.com"]);
    assert!(co_authors("@--").is_empty());
    assert_eq!(
        co_authors("@-"),
        ["alice@other.example"],
        "a trailer credits another Alice, but the committer is the author"
    );
    assert_eq!(
        info("@-").author.committed_as.as_deref(),
        Some("alice@home.example")
    );
    assert!(co_authors("@").is_empty());
}

#[test]
fn opening_a_repo_with_an_unknown_backend_names_the_backend() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    fs::write(repo_path.join(".jj/repo/store/type"), "piper").expect("write store type");

    let Err(error) = Repo::open(&repo_path) else {
        panic!("opened a repo with an unknown backend");
    };

    let message = error.to_string();
    assert!(message.contains("“piper” commit backend"), "{message}");
}

#[test]
fn deferred_summary_lists_files_before_pairing_many_renames() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo_str = repo_path.to_str().expect("repo path utf-8");
    let content = |index: usize| format!("file {index}\n{}", "shared line\n".repeat(8));
    fs::create_dir(repo_path.join("old")).expect("create old dir");
    for index in 0..101 {
        fs::write(repo_path.join(format!("old/{index}.txt")), content(index)).expect("write file");
    }
    run_jj(&["-R", repo_str, "new"]);
    fs::rename(repo_path.join("old"), repo_path.join("new")).expect("rename dir");
    run_jj(&["-R", repo_str, "status"]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let deferred = repo
        .show_summary_deferring_renames("@")
        .expect("deferred summary");
    assert!(deferred.renames_pending);
    assert_eq!(deferred.diff.len(), 202);

    let full = repo.show_summary("@").expect("full summary");
    assert!(!full.renames_pending);
    assert_eq!(full.diff.len(), 101);
    assert!(
        full.diff
            .iter()
            .all(|hunk| hunk.hunk_type == jayjay_core::HunkType::Renamed)
    );

    let cached = repo
        .show_summary_deferring_renames("@")
        .expect("summary after detection");
    assert!(!cached.renames_pending, "known renames were left out");
    assert_eq!(cached.diff.len(), 101);
}

#[test]
fn server_workspace_review_cli_refuses_server_before_loading_legacy_config() {
    let fixture = jj_test::LinearFixture::build();
    let dir = fixture.path.join(".jj/repo");
    fs::write(dir.join("store/type"), "jj_server").unwrap();
    let legacy = dir.join("config.toml");
    fs::write(&legacy, "[revset-aliases]\nexample = 'root()'").unwrap();
    let before = fs::read(dir.join("config-id")).ok();
    let expected = if cfg!(feature = "jj-server") {
        jayjay_i18n::repo::server_action_unavailable()
    } else {
        assert_eq!(
            workspace_root(&fixture.path).as_deref(),
            Some(dunce::canonicalize(&fixture.path).unwrap().as_path())
        );
        let err = Repo::open(&fixture.path)
            .err()
            .expect("default build must refuse JJ Server");
        let message = jayjay_i18n::repo::server_build_unavailable();
        assert!(err.to_string().contains(&message), "{err}");
        message
    };
    let error =
        review_notes_output(&fixture.path, "@", ReviewOutputFormat::Text, false).unwrap_err();
    assert!(error.to_string().contains(&expected), "{error}");
    assert_eq!(fs::read(dir.join("config-id")).ok(), before);
    assert!(!legacy.is_symlink());
    assert_eq!(
        fs::read_to_string(legacy).unwrap(),
        "[revset-aliases]\nexample = 'root()'"
    );
}

#[test]
fn server_workspace_git_checkout_still_uses_the_local_session() {
    let fixture = jj_test::LinearFixture::build();
    let repo = Repo::open(&fixture.path).unwrap();
    assert!(!repo.log_graph("@").unwrap().is_empty());
}
