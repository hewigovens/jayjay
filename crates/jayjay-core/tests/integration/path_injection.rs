//! Repository-controlled filenames must reach jj as literal paths, never as
//! options or fileset expressions. Each test plants a hostile filename and
//! asserts the mutation touches only that file (and launches nothing).

use std::fs;

use jayjay_core::{JjCommand, Repo};
use jj_test::{LinearFixture, git_stdout, init_jj_repo, run_git, run_jj_in};

/// Paths in a change's diff, for asserting exactly which files an action touched.
fn diff_paths(repo: &Repo, rev: &str) -> Vec<String> {
    repo.show(rev)
        .expect("show change")
        .diff
        .into_iter()
        .map(|hunk| hunk.path)
        .collect()
}

/// Finding 1 (medium): a file named like a jj option must not be parsed as one.
/// Without the fix, `--config=ui.diff-editor=...` makes split launch that editor
/// (here a missing binary), so the call would error instead of splitting the file.
#[test]
fn split_treats_option_shaped_filename_as_literal_path() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let hostile = "--config=ui.diff-editor=jayjay-pwned-editor";
    fs::write(repo_path.join("keep.txt"), "keep\n").expect("write keep");
    fs::write(repo_path.join(hostile), "payload\n").expect("write hostile file");
    repo.refresh_working_copy().expect("snapshot");

    repo.split("@", &[hostile.to_owned()], "split out hostile", false)
        .expect("split must succeed and not launch an editor");

    // The split-out parent holds the named file; the child keeps the rest.
    let parent = diff_paths(&repo, "@-");
    let child = diff_paths(&repo, "@");
    assert!(
        parent.contains(&hostile.to_owned()),
        "split-out parent must hold the named file: {parent:?}"
    );
    assert!(
        !child.contains(&hostile.to_owned()) && child.contains(&"keep.txt".to_owned()),
        "child must keep the rest and not the split-out file: {child:?}"
    );
}

#[test]
fn resolve_treats_option_and_fileset_shaped_filename_as_literal_path() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let hostile = "--tool=theirs all()";

    run_jj_in(&repo_path, &["new", "@"]);
    fs::write(repo_path.join(hostile), "left\n").expect("write left");
    fs::write(repo_path.join("other.txt"), "left\n").expect("write other left");
    run_jj_in(&repo_path, &["bookmark", "create", "left", "-r", "@"]);
    run_jj_in(&repo_path, &["new", "@-"]);
    fs::write(repo_path.join(hostile), "right\n").expect("write right");
    fs::write(repo_path.join("other.txt"), "right\n").expect("write other right");
    run_jj_in(&repo_path, &["new", "left", "@"]);
    let repo = Repo::open(&repo_path).expect("open conflicted repo");

    repo.resolve_use_ours("@", hostile)
        .expect("resolve must take the filename as a path");

    assert_eq!(repo.resolve_list("@").expect("conflicts"), ["other.txt"]);
    assert_eq!(
        repo.file_content("@", hostile).expect("file content"),
        "left\n"
    );
}

/// Finding 3: a file named `all()` must restore only itself, not every file.
#[test]
fn restore_working_copy_matches_only_the_named_fileset_filename() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(repo_path.join("keep.txt"), "base\n").expect("write keep base");
    fs::write(repo_path.join("all()"), "base\n").expect("write all() base");
    repo.refresh_working_copy().expect("snapshot parent");

    repo.new_change("@", "edits").expect("new change");
    fs::write(repo_path.join("keep.txt"), "edited\n").expect("edit keep");
    fs::write(repo_path.join("all()"), "edited\n").expect("edit all()");
    repo.refresh_working_copy().expect("snapshot edits");

    repo.restore_files("@", None, &["all()".to_owned()])
        .expect("restore all()");

    let paths = diff_paths(&repo, "@");
    assert!(
        paths.contains(&"keep.txt".to_owned()),
        "keep.txt must remain modified: {paths:?}"
    );
    assert!(
        !paths.contains(&"all()".to_owned()),
        "only all() should have been restored: {paths:?}"
    );
}

/// Finding 3: untrack must drop only the named file, not every tracked file.
#[test]
fn ignore_and_untrack_matches_only_the_named_fileset_filename() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(repo_path.join("keep.txt"), "keep\n").expect("write keep");
    fs::write(repo_path.join("all()"), "payload\n").expect("write all()");
    repo.refresh_working_copy().expect("snapshot");

    repo.ignore_and_untrack(&["all()".to_owned()])
        .expect("ignore and untrack all()");

    let tracked =
        String::from_utf8_lossy(&run_jj_in(&repo_path, &["file", "list"]).stdout).into_owned();
    assert!(
        tracked.contains("keep.txt"),
        "keep.txt must stay tracked: {tracked:?}"
    );
    assert!(
        !tracked.contains("all()"),
        "only all() should have been untracked: {tracked:?}"
    );
}

/// Finding 3: move-to-working-copy (squash) must move only the named file.
#[test]
fn move_to_working_copy_matches_only_the_named_fileset_filename() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(repo_path.join("keep.txt"), "keep\n").expect("write keep");
    fs::write(repo_path.join("all()"), "payload\n").expect("write all()");
    repo.refresh_working_copy().expect("snapshot source");
    repo.describe("@", "source").expect("describe source");
    let source = repo
        .log("description(\"source\")")
        .expect("log source")
        .into_iter()
        .find(|c| c.description.trim() == "source")
        .expect("find source");

    repo.new_change("@", "child").expect("new child");

    repo.move_to_working_copy(&source.change_id, &["all()".to_owned()])
        .expect("move all() to working copy");

    let child = diff_paths(&repo, "@");
    assert!(
        child.contains(&"all()".to_owned()),
        "all() must move into the working copy: {child:?}"
    );
    let source_paths = diff_paths(&repo, &source.change_id);
    assert!(
        source_paths.contains(&"keep.txt".to_owned())
            && !source_paths.contains(&"all()".to_owned()),
        "only all() should have moved out of the source: {source_paths:?}"
    );
}

/// Finding 2: a newline in a filename must not inject extra .gitignore patterns.
#[test]
fn ignore_and_untrack_rejects_control_character_paths() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let hostile = "evil\n*.pem".to_owned();
    let result = repo.ignore_and_untrack(&[hostile]);
    assert!(result.is_err(), "newline-bearing path must be rejected");

    // No pattern was injected (.gitignore is untouched / has no *.pem line).
    let gitignore = fs::read_to_string(repo_path.join(".gitignore")).unwrap_or_default();
    assert!(
        !gitignore.lines().any(|line| line.trim() == "*.pem"),
        "no injected ignore pattern: {gitignore:?}"
    );
}

/// A leading `!` filename must be ignored literally, not become a negation rule.
#[test]
fn ignore_and_untrack_escapes_negation_filename() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    fs::write(repo_path.join("!important.txt"), "x\n").expect("write file");
    repo.refresh_working_copy().expect("snapshot");

    repo.ignore_and_untrack(&["!important.txt".to_owned()])
        .expect("ignore negation-shaped filename");

    let gitignore = fs::read_to_string(repo_path.join(".gitignore")).expect("read .gitignore");
    assert!(
        gitignore
            .lines()
            .any(|line| line.trim() == "\\!important.txt"),
        "leading ! must be escaped: {gitignore:?}"
    );
}

#[test]
fn ignore_and_untrack_keeps_the_file_on_disk_and_out_of_git() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    fs::write(repo_path.join("secret.env"), "token\n").expect("write secret");
    fs::write(
        repo_path.join(".gitignore"),
        b"# legacy comment \xff\ntarget",
    )
    .expect("write unterminated non-UTF-8 .gitignore");
    repo.refresh_working_copy().expect("snapshot");

    repo.ignore_and_untrack(&["secret.env".to_owned()])
        .expect("ignore and untrack");

    assert_eq!(
        fs::read(repo_path.join(".gitignore")).expect("read .gitignore"),
        b"# legacy comment \xff\ntarget\nsecret.env\n"
    );

    assert_eq!(
        fs::read_to_string(repo_path.join("secret.env")).expect("file stays"),
        "token\n"
    );
    let tracked = run_jj_in(&repo_path, &["file", "list"]).stdout;
    assert!(!String::from_utf8_lossy(&tracked).contains("secret.env"));
    assert!(
        run_git(&repo_path, &["ls-files", "--", "secret.env"])
            .stdout
            .is_empty(),
        "git must not keep an intent-to-add entry"
    );
    repo.refresh_working_copy().expect("second snapshot");
    let paths = diff_paths(&repo, "@");
    assert!(
        !paths.contains(&"secret.env".to_owned()),
        "the ignored file must not be tracked again: {paths:?}"
    );
}

#[test]
fn ignore_and_untrack_reports_a_path_a_nested_ignore_file_takes_back() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    fs::create_dir(repo_path.join("sub")).expect("create sub");
    fs::write(repo_path.join("sub/.gitignore"), "!secret.env\n").expect("write nested ignore");
    fs::write(repo_path.join("sub/secret.env"), "token\n").expect("write secret");
    repo.refresh_working_copy().expect("snapshot");

    let err = repo
        .ignore_and_untrack(&["sub/secret.env".to_owned()])
        .expect_err("a path the nested ignore file re-includes cannot be untracked");

    assert!(err.to_string().contains("is not ignored"), "{err}");
    let tracked = String::from_utf8_lossy(&run_jj_in(&repo_path, &["file", "list"]).stdout)
        .replace('\\', "/");
    assert!(
        tracked.contains("sub/secret.env"),
        "the file stays tracked: {tracked}"
    );
}

#[test]
fn tag_push_treats_pattern_operators_as_literal_name_characters() {
    let fixture = LinearFixture::build();
    let remote = fixture.add_bare_origin();
    let repo = Repo::open(&fixture.path).unwrap();
    for name in ["release", "staging", "release&staging"] {
        repo.create_tag(name, "@-").unwrap();
    }
    repo.git_push_tag("release&staging", &repo.sync_token())
        .unwrap();
    assert_eq!(
        git_stdout(remote.path(), &["tag", "--list"]),
        "release&staging"
    );
}

#[test]
fn bookmark_push_and_fetch_treat_pattern_operators_as_literal_name_characters() {
    let fixture = LinearFixture::build();
    let remote = fixture.add_bare_origin();
    let repo = Repo::open(&fixture.path).unwrap();
    for name in ["release", "staging", "release&staging"] {
        repo.create_bookmark(name, "@-").unwrap();
    }
    repo.git_push("release&staging", &repo.sync_token())
        .unwrap();
    assert_eq!(
        git_stdout(
            remote.path(),
            &["branch", "--list", "--format=%(refname:short)"]
        ),
        "release&staging"
    );
    repo.git_pull_bookmark("release&staging", &repo.sync_token())
        .unwrap();
}

/// A clone source shaped like a jj option must reach jj as the source, never configure the clone.
#[cfg(unix)]
#[test]
fn clone_treats_option_shaped_source_as_literal() {
    use std::os::unix::fs::PermissionsExt;

    let location = tempfile::tempdir().expect("tempdir");
    let marker = location.path().join("git-ran");
    let fake_git = location.path().join("git");
    fs::write(
        &fake_git,
        format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    )
    .expect("write fake git");
    fs::set_permissions(&fake_git, fs::Permissions::from_mode(0o755)).expect("chmod fake git");
    let hostile = format!("--config=git.executable-path={}", fake_git.display());
    let destination = location.path().join("dest");
    let clone = jayjay_core::CloneRequest::new(&hostile, destination.to_str().expect("utf-8 path"))
        .expect("valid request");

    clone
        .run(&jayjay_core::SyncToken::standalone())
        .expect_err("no repository has that name");

    assert!(
        !marker.exists(),
        "the source configured jj's git executable"
    );
}

#[cfg(unix)]
#[test]
fn ignore_and_untrack_refuses_symlinked_gitignore_without_touching_its_target() {
    let fixture = init_jj_repo();
    let root = fixture.path().join("repo");
    let repo = Repo::open(&root).unwrap();
    fs::write(root.join("touch pwned"), "tracked\n").unwrap();
    repo.refresh_working_copy().unwrap();
    for exists in [true, false] {
        let outside = fixture.path().join("outside");
        if exists {
            fs::write(&outside, "original\n").unwrap();
        }
        std::os::unix::fs::symlink(&outside, root.join(".gitignore")).unwrap();
        let result = repo.ignore_and_untrack(&["touch pwned".into()]);
        assert!(result.is_err(), "a symlinked ignore file must be refused");
        if exists {
            assert_eq!(fs::read_to_string(&outside).unwrap(), "original\n");
            fs::remove_file(&outside).unwrap();
        } else {
            assert!(!outside.exists());
        }
        fs::remove_file(root.join(".gitignore")).unwrap();
    }
    assert!(diff_paths(&repo, "@").contains(&"touch pwned".into()));
}

#[cfg(unix)]
#[test]
fn delete_files_stays_inside_the_repository_and_unlinks_terminal_symlinks() {
    let fixture = init_jj_repo();
    let root = fixture.path().join("repo");
    let repo = Repo::open(&root).unwrap();
    let outside = fixture.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("victim.txt"), "outside\n").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("item")).unwrap();
    for path in [
        "item/victim.txt".to_owned(),
        "../outside/victim.txt".to_owned(),
        outside.join("victim.txt").to_string_lossy().into_owned(),
    ] {
        assert!(repo.delete_files(&[path]).is_err());
        assert_eq!(
            fs::read_to_string(outside.join("victim.txt")).unwrap(),
            "outside\n"
        );
    }
    std::os::unix::fs::symlink("missing", root.join("dangling")).unwrap();
    fs::create_dir(root.join("directory")).unwrap();
    fs::write(root.join("directory/child"), "inside").unwrap();
    fs::write(root.join("file"), "inside").unwrap();
    repo.delete_files(&[
        "item".into(),
        "dangling".into(),
        "directory".into(),
        "file".into(),
    ])
    .unwrap();
    for name in ["item", "dangling", "directory", "file"] {
        assert!(fs::symlink_metadata(root.join(name)).is_err());
    }
    assert_eq!(
        fs::read_to_string(outside.join("victim.txt")).unwrap(),
        "outside\n"
    );
}

#[cfg(unix)]
#[test]
fn symlinked_jj_state_is_refused_without_touching_its_target() {
    let temp_dir = init_jj_repo();
    let root = temp_dir.path().join("repo");
    let outside = temp_dir.path().join("outside");
    fs::create_dir(&outside).unwrap();
    let precious = outside.join("precious");
    fs::write(&precious, "precious\n").unwrap();
    let repo = Repo::open(&root).expect("open repo");

    for (state, target) in [
        ("working_copy", &outside),
        ("working_copy/working_copy.lock", &precious),
        ("repo/git_import_export.lock", &precious),
        ("repo/index", &outside),
        ("repo/index/changed_paths", &outside),
        ("repo/index/op_links", &outside),
        ("repo/index/operations", &outside),
        ("repo/index/segments", &outside),
        ("repo/op_heads", &outside),
        ("repo/op_heads/heads", &outside),
        ("repo/op_heads/heads/lock", &precious),
        ("repo/op_store", &outside),
        ("repo/op_store/operations", &outside),
        ("repo/op_store/views", &outside),
        ("repo/store", &outside),
        ("repo/store/extra", &outside),
        ("repo/store/extra/heads", &outside),
        ("repo/store/extra/lock", &precious),
        ("repo/submodule_store", &outside),
        ("repo/workspace_store", &outside),
        ("repo/workspace_store/index.lock", &precious),
        ("repo/workspace_store/type", &outside.join("missing")),
    ] {
        let link = root.join(".jj").join(state);
        let kept = temp_dir.path().join("kept");
        let existed = fs::rename(&link, &kept).is_ok();
        std::os::unix::fs::symlink(target, &link).unwrap();

        for result in [
            repo.refresh_working_copy(),
            JjCommand::new("st").run_in_repo(&repo).map(drop),
            Repo::open(&root).map(drop),
        ] {
            let error = result.expect_err(state).to_string();
            assert!(error.contains("is a symlink"), "{state}: {error}");
        }
        assert_eq!(fs::read_to_string(&precious).unwrap(), "precious\n");
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 1, "{state}");

        fs::remove_file(&link).unwrap();
        if existed {
            fs::rename(&kept, &link).unwrap();
        }
    }
}

#[cfg(unix)]
#[test]
fn the_config_symlink_jj_creates_is_accepted() {
    let temp_dir = init_jj_repo();
    let root = temp_dir.path().join("repo");
    let config = temp_dir.path().join("config.toml");
    fs::write(&config, "").unwrap();
    let link = root.join(".jj/repo/config.toml");
    fs::remove_file(&link).ok();
    std::os::unix::fs::symlink(&config, &link).unwrap();

    let repo = Repo::open(&root).expect("open repo");
    repo.refresh_working_copy().expect("refresh");
}
