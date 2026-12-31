use std::fs;

use jayjay_core::{HunkType, LineCount, Repo};
use jj_test::{FormatFixture, init_jj_repo, run_jj_in};

#[test]
fn diff_stats_totals_the_per_file_counts() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["new", "-m", "edit files"]);
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(
        repo_path.join("hello.txt"),
        "hello from tests\nsecond line\n",
    )
    .expect("modify hello.txt");
    fs::write(repo_path.join("added.txt"), "one\ntwo\nthree\n").expect("write added.txt");
    repo.refresh_working_copy().expect("snapshot working copy");

    let files = repo.diff_file_stats("@", false).expect("diff file stats");
    let mut counts: Vec<_> = files
        .iter()
        .map(|file| (file.path.as_str(), [file.insertions, file.deletions]))
        .collect();
    counts.sort_unstable();
    assert_eq!(
        counts,
        [
            ("added.txt", [3, 0].map(LineCount::new)),
            ("hello.txt", [2, 1].map(LineCount::new))
        ]
    );
    let stats = repo.diff_stats("@").expect("diff stats");
    assert_eq!(stats.files_changed, 2);
    assert_eq!(
        [stats.insertions, stats.deletions],
        [5, 1].map(LineCount::new)
    );
}

#[test]
fn diff_file_stats_pairs_same_basename_moves_like_the_card_list() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["new", "-m", "move hello"]);
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::create_dir(repo_path.join("moved")).expect("create dir");
    fs::rename(
        repo_path.join("hello.txt"),
        repo_path.join("moved/hello.txt"),
    )
    .expect("move hello.txt");
    repo.refresh_working_copy().expect("snapshot working copy");

    let stats = repo.diff_file_stats("@", false).expect("diff file stats");
    assert_eq!(stats.len(), 1, "same-basename move pairs: {stats:?}");
    assert_eq!(stats[0].path, "moved/hello.txt");
    assert_eq!(
        [stats[0].insertions, stats[0].deletions],
        [LineCount::ZERO; 2]
    );
}

#[test]
fn renames_pair_by_content_not_basename() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    fs::create_dir(repo_path.join("rules")).expect("create dir");
    let rules: String = (1..=30).map(|n| format!("rule {n}\n")).collect();
    fs::write(repo_path.join("rules/AGENTS.md"), rules).expect("write rules");
    run_jj_in(&repo_path, &["new", "-m", "replace agents"]);
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::remove_file(repo_path.join("rules/AGENTS.md")).expect("remove rules");
    fs::write(repo_path.join("AGENTS.md"), "unrelated\n").expect("write agents");
    fs::rename(repo_path.join("hello.txt"), repo_path.join("greeting.txt"))
        .expect("rename hello.txt");
    repo.refresh_working_copy().expect("snapshot working copy");

    let mut cards: Vec<_> = repo
        .show_summary("@")
        .expect("summary")
        .diff
        .into_iter()
        .map(|hunk| (hunk.path, hunk.old_path, hunk.hunk_type))
        .collect();
    cards.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        cards,
        [
            ("AGENTS.md".to_owned(), None, HunkType::Added),
            (
                "greeting.txt".to_owned(),
                Some("hello.txt".to_owned()),
                HunkType::Renamed
            ),
            ("rules/AGENTS.md".to_owned(), None, HunkType::Removed),
        ]
    );
    let renamed = repo.show_summary("@").expect("summary").diff;
    let renamed = renamed
        .iter()
        .find(|hunk| hunk.path == "greeting.txt")
        .expect("rename");
    assert!(
        renamed.is_content_free_rename_or_copy(),
        "identical rename has nothing to diff"
    );
    let stats = repo.diff_file_stats("@", false).expect("diff file stats");
    assert_eq!(stats.len(), 3, "stats follow the cards: {stats:?}");
}

#[test]
fn copies_diff_against_their_source() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let source: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    fs::write(repo_path.join("source.txt"), &source).expect("write source");
    run_jj_in(&repo_path, &["new", "-m", "copy source"]);
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(repo_path.join("copy.txt"), format!("{source}copied tail\n")).expect("write copy");
    repo.refresh_working_copy().expect("snapshot copy");
    let before_source_edit = repo.show_summary("@").expect("summary").diff;
    let added = before_source_edit
        .iter()
        .find(|hunk| hunk.path == "copy.txt")
        .expect("copy card");
    assert_eq!(
        added.hunk_type,
        HunkType::Added,
        "git only finds copies of modified files"
    );
    let added_identity = added.review_identity.clone();
    fs::write(
        repo_path.join("source.txt"),
        format!("{source}source tail\n"),
    )
    .expect("edit source");
    repo.refresh_working_copy().expect("snapshot working copy");

    let summary = repo.show_summary("@").expect("summary").diff;
    let copy = summary
        .iter()
        .find(|hunk| hunk.path == "copy.txt")
        .expect("copy card");
    assert_eq!(copy.hunk_type, HunkType::Copied);
    assert_eq!(copy.old_path.as_deref(), Some("source.txt"));
    assert!(
        !copy.is_content_free_rename_or_copy(),
        "edited copy has a diff"
    );
    assert_eq!(
        copy.review_identity, added_identity,
        "editing the source keeps the copy's mark"
    );
    assert!(summary.iter().any(|hunk| hunk.path == "source.txt"));

    let loaded = repo
        .show_file_rename("@", "source.txt", "copy.txt")
        .expect("copy content");
    assert_eq!(loaded.hunk_type, HunkType::Copied);
    assert_eq!(loaded.old.content.as_deref(), Some(source.as_str()));
    let full = repo.show("@").expect("show").diff;
    let full_copy = full
        .iter()
        .find(|hunk| hunk.path == "copy.txt")
        .expect("full copy");
    assert_eq!(full_copy.old.content, loaded.old.content);
    assert_eq!(full_copy.review_identity, copy.review_identity);

    let stats = repo.diff_file_stats("@", false).expect("diff file stats");
    let copy_stats = stats
        .iter()
        .find(|s| s.path == "copy.txt")
        .expect("copy stats");
    assert_eq!(
        [copy_stats.insertions, copy_stats.deletions],
        [1, 0].map(LineCount::new)
    );
}

#[test]
fn merge_copy_records_need_a_file_source_in_the_merged_parent() {
    for replace_source_with_directory in [false, true] {
        let temp_dir = init_jj_repo();
        let repo_path = temp_dir.path().join("repo");
        let source: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        fs::write(repo_path.join("x.txt"), &source).expect("write x");
        run_jj_in(&repo_path, &["bookmark", "create", "base", "-r", "@"]);
        run_jj_in(&repo_path, &["new", "base", "-m", "drop x"]);
        fs::remove_file(repo_path.join("x.txt")).expect("remove x");
        if replace_source_with_directory {
            fs::create_dir(repo_path.join("x.txt")).expect("create dir");
            fs::write(repo_path.join("x.txt/inner.txt"), "inner\n").expect("write inner");
        }
        run_jj_in(&repo_path, &["bookmark", "create", "p1", "-r", "@"]);
        run_jj_in(&repo_path, &["new", "base", "-m", "unrelated"]);
        fs::write(repo_path.join("other.txt"), "other\n").expect("write other");
        run_jj_in(&repo_path, &["new", "p1", "@", "-m", "merge"]);
        fs::write(repo_path.join("y.txt"), &source).expect("write y");
        let repo = Repo::open(&repo_path).expect("open repo");
        repo.refresh_working_copy().expect("snapshot working copy");

        let summary = repo.show_summary("@").expect("summary").diff;
        let y = summary
            .iter()
            .find(|hunk| hunk.path == "y.txt")
            .expect("y card");
        assert_eq!(
            (y.hunk_type, y.old_path.as_deref()),
            (HunkType::Added, None)
        );
        let loaded = repo.show_file("@", "y.txt").expect("load y");
        assert_eq!(loaded.review_identity, y.review_identity);
    }
}

#[test]
fn merge_parents_pairing_a_removed_file_with_different_targets_keep_one_rename() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let lines: Vec<_> = (1..=30).map(|n| format!("line {n}\n")).collect();
    let base = lines.concat();
    let first_edited = format!("first\n{}", lines[1..].concat());
    let last_edited = format!("{}last\n", lines[..29].concat());
    fs::write(repo_path.join("notes.txt"), &base).expect("write base");
    run_jj_in(&repo_path, &["bookmark", "create", "base", "-r", "@"]);
    run_jj_in(&repo_path, &["new", "base", "-m", "edit first line"]);
    fs::write(repo_path.join("notes.txt"), &first_edited).expect("edit first line");
    run_jj_in(&repo_path, &["bookmark", "create", "p1", "-r", "@"]);
    run_jj_in(&repo_path, &["new", "base", "-m", "edit last line"]);
    fs::write(repo_path.join("notes.txt"), &last_edited).expect("edit last line");
    run_jj_in(&repo_path, &["new", "p1", "@", "-m", "split notes"]);
    fs::remove_file(repo_path.join("notes.txt")).expect("remove notes");
    fs::write(repo_path.join("a.txt"), &first_edited).expect("write a");
    fs::write(repo_path.join("b.txt"), &last_edited).expect("write b");
    let repo = Repo::open(&repo_path).expect("open repo");
    repo.refresh_working_copy().expect("snapshot working copy");

    let merged = format!("first\n{}last\n", lines[1..29].concat());
    let summary = repo.show_summary("@").expect("summary").diff;
    let cards: Vec<_> = summary
        .iter()
        .map(|hunk| (hunk.path.as_str(), hunk.old_path.as_deref(), hunk.hunk_type))
        .collect();
    assert_eq!(
        cards,
        [
            ("a.txt", Some("notes.txt"), HunkType::Copied),
            ("b.txt", Some("notes.txt"), HunkType::Renamed),
        ]
    );
    let full = repo.show("@").expect("show").diff;
    for (card, full) in summary.iter().zip(&full) {
        let loaded = repo
            .show_file_rename("@", "notes.txt", &card.path)
            .expect("load card");
        for hunk in [&loaded, full] {
            assert_eq!(hunk.hunk_type, card.hunk_type, "{}", card.path);
            assert_eq!(hunk.review_identity, card.review_identity, "{}", card.path);
            assert_eq!(hunk.old.content.as_deref(), Some(merged.as_str()));
        }
    }
    let stats = repo.diff_file_stats("@", false).expect("diff file stats");
    let counts: Vec<_> = stats
        .iter()
        .map(|file| (file.path.as_str(), [file.insertions, file.deletions]))
        .collect();
    assert_eq!(
        counts,
        ["a.txt", "b.txt"].map(|path| (path, [LineCount::ONE; 2]))
    );
}

#[cfg(unix)]
#[test]
fn diff_file_stats_counts_symlinks_as_zero() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    std::os::unix::fs::symlink("hello.txt", repo_path.join("link.txt")).expect("create symlink");
    repo.refresh_working_copy().expect("snapshot working copy");

    let stats = repo.diff_file_stats("@", false).expect("diff file stats");
    let link = stats
        .iter()
        .find(|file| file.path == "link.txt")
        .expect("missing stats for link.txt");
    assert_eq!([link.insertions, link.deletions], [LineCount::ZERO; 2]);
}

#[test]
fn diff_file_stats_count_processed_default_formats_in_processed_mode() {
    let fixture = FormatFixture::build();
    let repo = Repo::open(&fixture.path).expect("open repo");
    repo.refresh_working_copy().expect("snapshot working copy");

    let stats = repo.diff_file_stats("@", false).expect("diff file stats");
    for path in [
        FormatFixture::PLIST,
        FormatFixture::NOTEBOOK,
        FormatFixture::SARIF,
    ] {
        let file = stats
            .iter()
            .find(|file| file.path == path)
            .unwrap_or_else(|| panic!("missing stats for {path}"));
        let projected = repo
            .show_file("@", path)
            .expect("projected hunk")
            .new
            .content
            .expect("projected content");
        let projected_lines = LineCount::from_len(projected.lines().count());
        assert_eq!(
            [file.insertions, file.deletions],
            [projected_lines, LineCount::ZERO],
            "{path}"
        );
    }
}

#[test]
fn diff_file_stats_counts_binary_files_as_zero() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(repo_path.join("blob.bin"), [0u8, 159, 146, 150, 0, 1]).expect("write binary file");
    repo.refresh_working_copy().expect("snapshot working copy");

    let stats = repo.diff_file_stats("@", false).expect("diff file stats");
    let blob = stats
        .iter()
        .find(|file| file.path == "blob.bin")
        .expect("missing stats for blob.bin");
    assert_eq!([blob.insertions, blob.deletions], [LineCount::ZERO; 2]);
}
