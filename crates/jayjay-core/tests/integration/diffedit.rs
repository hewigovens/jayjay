use std::fs;

use jayjay_core::{DiffEditDestination, LinePosition, LineSpan, Repo};
use jj_test::{
    DestinationPlacement, MoveFixture, changed_paths, current_op_id, find_change, init_jj_repo,
    run_jj, run_jj_in, selection_for_lines, setup_source_change_with_child, whole_file_selection,
};

#[test]
fn diffedit_remove_from_source_updates_working_copy() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(
        repo_path.join("notes.md"),
        "# keep this file\n\nremove this whole file from source\n",
    )
    .expect("write new file");
    repo.refresh_working_copy()
        .expect("snapshot working copy changes");

    let selection = whole_file_selection(&repo, "@", "notes.md");
    repo.apply_diff_selection(
        "@",
        DiffEditDestination::RemoveFromSource,
        &[selection],
        "",
        false,
    )
    .expect("remove selected line from working copy");

    let current = repo.show("@").expect("show updated working copy");
    assert!(
        current.diff.iter().all(|hunk| hunk.path != "notes.md"),
        "notes.md should be removed from the working copy diff"
    );
    let hello = current
        .diff
        .iter()
        .find(|hunk| hunk.path == "hello.txt")
        .expect("hello.txt initial diff remains");
    assert_eq!(hello.new.content.as_deref(), Some("hello from jayjay\n"));

    assert!(
        !repo_path.join("notes.md").exists(),
        "notes.md should be removed from disk after updating the working copy"
    );

    repo.refresh_working_copy()
        .expect("refresh updated working copy");
    let refreshed = repo.show("@").expect("show refreshed working copy");
    assert!(
        refreshed.diff.iter().all(|hunk| hunk.path != "notes.md"),
        "refresh should not reintroduce notes.md after removing it from @"
    );
}
#[test]
fn diffedit_remove_selected_lines_updates_working_copy_on_disk() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(
        repo_path.join("notes.md"),
        "first line\nremove me\nlast line\n",
    )
    .expect("write new file");
    repo.refresh_working_copy()
        .expect("snapshot working copy changes");

    let selection = selection_for_lines(
        &repo,
        "@",
        "notes.md",
        &[LineSpan::through(
            LinePosition::from_index(1),
            LinePosition::from_index(1),
        )],
    );
    repo.apply_diff_selection(
        "@",
        DiffEditDestination::RemoveFromSource,
        &[selection],
        "",
        false,
    )
    .expect("remove selected lines from working copy");

    let expected = "first line\nlast line\n";
    let current = repo.show("@").expect("show updated working copy");
    let notes = current
        .diff
        .iter()
        .find(|hunk| hunk.path == "notes.md")
        .expect("notes.md remains in working copy");
    assert_eq!(notes.new.content.as_deref(), Some(expected));
    assert_eq!(
        fs::read_to_string(repo_path.join("notes.md")).expect("read updated working copy file"),
        expected
    );

    repo.refresh_working_copy()
        .expect("refresh updated working copy");
    let refreshed = repo.show("@").expect("show refreshed working copy");
    let refreshed_notes = refreshed
        .diff
        .iter()
        .find(|hunk| hunk.path == "notes.md")
        .expect("notes.md remains after refresh");
    assert_eq!(refreshed_notes.new.content.as_deref(), Some(expected));
}
#[test]
fn diffedit_new_parent_commits_selected_lines_below_the_working_copy() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let on_disk = "first line\ncommit me\nlast line\n";
    fs::write(repo_path.join("notes.md"), on_disk).expect("write new file");
    repo.refresh_working_copy()
        .expect("snapshot working copy changes");

    let source = repo.show("@").expect("show working copy");
    let selection = selection_for_lines(
        &repo,
        "@",
        "notes.md",
        &[LineSpan::through(
            LinePosition::from_index(1),
            LinePosition::from_index(1),
        )],
    );
    fs::write(repo_path.join("unrelated.md"), "added after selection\n")
        .expect("write unrelated file");
    repo.apply_diff_selection(
        source.info.selection_revision(),
        DiffEditDestination::NewParent,
        &[selection],
        "commit one line",
        false,
    )
    .expect("commit selected lines");

    let notes = |rev: &str| {
        let detail = repo.show(rev).expect("show change");
        let content = detail
            .diff
            .iter()
            .find(|hunk| hunk.path == "notes.md")
            .and_then(|hunk| hunk.new.content.clone());
        (detail.info.description, content)
    };
    assert_eq!(
        notes("@-"),
        ("commit one line".to_owned(), Some("commit me\n".to_owned()))
    );
    assert_eq!(notes("@").1.as_deref(), Some(on_disk));
    assert_eq!(
        repo.file_content("@", "unrelated.md")
            .expect("read unrelated file"),
        "added after selection\n"
    );
    assert_eq!(
        fs::read_to_string(repo_path.join("notes.md")).expect("read working copy file"),
        on_disk
    );
}
#[test]
fn diffedit_new_parent_rejects_a_former_working_copy() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let on_disk = "selected\nremaining\n";
    fs::write(repo_path.join("notes.md"), on_disk).expect("write new file");
    repo.refresh_working_copy().expect("snapshot working copy");

    let source = repo.show("@").expect("show working copy");
    let selection = selection_for_lines(
        &repo,
        "@",
        "notes.md",
        &[LineSpan::through(LinePosition::START, LinePosition::START)],
    );
    run_jj_in(&repo_path, &["new", "-m", "new working copy"]);
    let before = current_op_id(&repo_path);

    let err = repo
        .apply_diff_selection(
            source.info.selection_revision(),
            DiffEditDestination::NewParent,
            &[selection],
            "commit one line",
            false,
        )
        .expect_err("reject a selection captured from a former working copy");
    assert!(
        err.to_string().contains("no longer the working copy"),
        "{err}"
    );
    assert_eq!(current_op_id(&repo_path), before);
    assert_eq!(
        fs::read_to_string(repo_path.join("notes.md")).expect("read working copy file"),
        on_disk
    );
}
#[test]
fn diffedit_move_to_working_copy_moves_selected_file() {
    let (_temp_dir, _repo_path, repo) = setup_source_change_with_child();
    let selection = whole_file_selection(&repo, "@-", "notes.md");

    repo.apply_diff_selection(
        "@-",
        DiffEditDestination::MoveToWorkingCopy,
        &[selection],
        "",
        false,
    )
    .expect("move selected file to working copy");

    let source = repo.show("@-").expect("show rewritten source");
    assert!(
        source.diff.iter().all(|hunk| hunk.path != "notes.md"),
        "source change should no longer contain notes.md"
    );

    let current = repo.show("@").expect("show updated working copy");
    let notes = current
        .diff
        .iter()
        .find(|hunk| hunk.path == "notes.md")
        .expect("notes.md moved to working copy");
    assert_eq!(
        notes.new.content.as_deref(),
        Some("# moved content\n\nline for diffedit\n")
    );
    assert_eq!(
        repo.current_operation_description(),
        "move selected changes to working copy"
    );
}
#[test]
fn diffedit_new_child_extracts_selected_file_between_source_and_working_copy() {
    let (_temp_dir, _repo_path, repo) = setup_source_change_with_child();
    let selection = whole_file_selection(&repo, "@-", "notes.md");

    repo.apply_diff_selection(
        "@-",
        DiffEditDestination::NewChild,
        &[selection],
        "selected child",
        false,
    )
    .expect("extract selected file as child");

    let all = repo.log("all()").expect("read all changes");
    let child = all
        .iter()
        .find(|change| change.description == "selected child")
        .expect("selected child visible");
    let source = all
        .iter()
        .filter(|change| change.description == "source change")
        .find(|change| {
            repo.show(&change.commit_id)
                .expect("show candidate source")
                .diff
                .iter()
                .all(|hunk| hunk.path != "notes.md")
        })
        .expect("rewritten source change still visible");
    assert_eq!(child.parents, vec![source.commit_id.id.clone()]);

    let source_detail = repo.show(&source.commit_id).expect("show rewritten source");
    assert!(
        source_detail
            .diff
            .iter()
            .all(|hunk| hunk.path != "notes.md"),
        "rewritten source should no longer contain notes.md"
    );

    let child_detail = repo.show(&child.commit_id).expect("show selected child");
    let notes = child_detail
        .diff
        .iter()
        .find(|hunk| hunk.path == "notes.md")
        .expect("notes.md extracted to child");
    assert_eq!(
        notes.new.content.as_deref(),
        Some("# moved content\n\nline for diffedit\n")
    );
}
#[test]
fn diffedit_new_parallel_extracts_selected_file_as_sibling() {
    let (_temp_dir, _repo_path, repo) = setup_source_change_with_child();
    let selection = whole_file_selection(&repo, "@-", "notes.md");

    repo.apply_diff_selection(
        "@-",
        DiffEditDestination::NewParallel,
        &[selection],
        "selected parallel",
        false,
    )
    .expect("extract selected file as parallel");

    let all = repo.log("all()").expect("read all changes");
    let parallel = all
        .iter()
        .find(|change| change.description == "selected parallel")
        .expect("selected parallel visible");
    let source = all
        .iter()
        .filter(|change| change.description == "source change")
        .find(|change| {
            repo.show(&change.commit_id)
                .expect("show candidate source")
                .diff
                .iter()
                .all(|hunk| hunk.path != "notes.md")
        })
        .expect("rewritten source change still visible");

    assert_eq!(parallel.parents, source.parents);

    let source_detail = repo.show(&source.commit_id).expect("show rewritten source");
    assert!(
        source_detail
            .diff
            .iter()
            .all(|hunk| hunk.path != "notes.md"),
        "rewritten source should no longer contain notes.md"
    );

    let parallel_detail = repo
        .show(&parallel.commit_id)
        .expect("show selected parallel");
    let notes = parallel_detail
        .diff
        .iter()
        .find(|hunk| hunk.path == "notes.md")
        .expect("notes.md extracted to parallel change");
    assert_eq!(
        notes.new.content.as_deref(),
        Some("# moved content\n\nline for diffedit\n")
    );
}

#[test]
fn diffedit_snapshots_unsnapshotted_working_copy_edit() {
    // Regression: rewriting @ and re-checking it out clobbers an un-snapshotted disk edit
    // unless apply_diff_selection snapshots first.
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(repo_path.join("notes.md"), "from source\n").expect("write notes");
    repo.refresh_working_copy().expect("snapshot source change");
    repo.describe("@", "source change")
        .expect("describe source");
    repo.new_change("@", "working copy")
        .expect("new working copy");

    let selection = whole_file_selection(&repo, "@-", "notes.md");

    // In-progress edit to a different tracked file, not yet snapshotted.
    fs::write(repo_path.join("hello.txt"), "edit in progress\n").expect("disk edit");

    repo.apply_diff_selection(
        "@-",
        DiffEditDestination::MoveToWorkingCopy,
        &[selection],
        "",
        false,
    )
    .expect("move selection into working copy");

    let current = repo.show("@").expect("show working copy");
    let hello = current
        .diff
        .iter()
        .find(|hunk| hunk.path == "hello.txt")
        .expect("diff edit must snapshot the un-snapshotted disk edit");
    assert_eq!(hello.new.content.as_deref(), Some("edit in progress\n"));
}
#[test]
fn diffedit_remove_from_source_follows_a_divergent_working_copy_rewritten_by_the_snapshot() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo_str = repo_path.to_str().expect("repo path utf-8");
    let base_op = current_op_id(&repo_path);
    fs::write(repo_path.join("hello.txt"), "left\n").expect("write left");
    run_jj(&["-R", repo_str, "describe", "-m", "left"]);
    fs::write(repo_path.join("hello.txt"), "right\n").expect("write right");
    run_jj(&[
        "-R", repo_str, "--at-op", &base_op, "describe", "-m", "right",
    ]);

    let repo = Repo::open(&repo_path).expect("open repo");
    let stale = repo
        .log("all()")
        .expect("log")
        .into_iter()
        .find(|change| change.is_working_copy)
        .expect("working copy in log");
    assert!(
        stale.is_divergent(),
        "fixture working copy must be divergent"
    );
    let selection = whole_file_selection(&repo, &stale.commit_id.id, "hello.txt");
    let hello = selection.new_content.as_deref().expect("hello.txt content");
    fs::write(repo_path.join("hello.txt"), hello).expect("match disk to the working copy");
    fs::write(repo_path.join("work.txt"), "fresh edit\n").expect("write unsnapshotted edit");

    repo.apply_diff_selection(
        &stale.commit_id.id,
        DiffEditDestination::RemoveFromSource,
        &[selection],
        "",
        false,
    )
    .expect("remove hello.txt from the stale working-copy commit id");

    let changes = repo.log("all()").expect("log after remove");
    let siblings = changes
        .iter()
        .filter(|change| change.change_id.id == stale.change_id.id)
        .count();
    assert_eq!(siblings, 2, "the rewrite must not add a third version");
    let current = repo.show("@").expect("show working copy").diff;
    assert!(current.iter().all(|hunk| hunk.path != "hello.txt"));
    assert!(
        current.iter().any(|hunk| hunk.path == "work.txt"),
        "the freshly snapshotted edit must stay in @"
    );
}

#[test]
fn move_diff_selection_into_an_ancestor_descendant_or_unrelated_change() {
    for placement in DestinationPlacement::ALL {
        let fixture = MoveFixture::build(
            placement,
            &[("hello.txt", "first\nhello from jayjay\nsecond\n")],
            &[("dest.txt", "dest\n")],
        );
        let MoveFixture {
            repo, source, dest, ..
        } = &fixture;
        let added_lines = |rev: &str| {
            let hunk = repo.show_file(rev, "hello.txt").expect("hello.txt diff");
            let old = hunk.old.content.unwrap_or_default();
            let new = hunk.new.content.unwrap_or_default();
            new.lines()
                .filter(|line| !old.lines().any(|kept| kept == *line))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let first_line = selection_for_lines(
            repo,
            source,
            "hello.txt",
            &[LineSpan::through(LinePosition::START, LinePosition::START)],
        );

        repo.move_diff_selection(source, dest, &[first_line], false)
            .expect("move selection");

        assert_eq!(added_lines(dest), ["first"], "{placement:?}");
        assert_eq!(added_lines(source), ["second"], "{placement:?}");
        assert_eq!(
            changed_paths(repo, dest),
            ["dest.txt", "hello.txt"],
            "{placement:?}"
        );
        assert_eq!(
            repo.current_operation_description(),
            "move selected changes"
        );

        let undo_id = repo.undo_state().operation_id;
        repo.undo(&undo_id).expect("undo");
        assert_eq!(changed_paths(repo, dest), ["dest.txt"], "{placement:?}");
        assert_eq!(added_lines(source), ["first", "second"], "{placement:?}");
    }
}

#[test]
fn move_diff_selection_keeps_an_emptied_source_and_records_a_conflict() {
    let fixture = MoveFixture::build(
        DestinationPlacement::Unrelated,
        &[("hello.txt", "source edit\n")],
        &[("hello.txt", "dest edit\n")],
    );
    let MoveFixture {
        repo, source, dest, ..
    } = &fixture;
    let whole_file = whole_file_selection(repo, source, "hello.txt");

    repo.move_diff_selection(source, dest, &[whole_file], false)
        .expect("a conflicting move succeeds");

    assert_eq!(repo.resolve_list(dest).expect("conflicts"), ["hello.txt"]);
    assert!(find_change(repo, "source").is_empty);
    assert_eq!(find_change(repo, "dest").change_id.id, *dest);
}
