use std::fs;

use jj_lib::config::{ConfigLayer, ConfigSource, StackedConfig};
use jj_lib::settings::UserSettings;
use jj_test::{current_op_id, init_jj_repo, run_jj_in};

use crate::{ConflictEditorData, MergeEditorHunkExt, MergeHunkChoice, Repo};

fn conflict_fixture() -> (tempfile::TempDir, Repo) {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");

    run_jj_in(&repo_path, &["new", "@"]);
    fs::write(repo_path.join("hello.txt"), "left\n").expect("write left");
    run_jj_in(&repo_path, &["describe", "-m", "left"]);
    run_jj_in(&repo_path, &["bookmark", "create", "left", "-r", "@"]);

    run_jj_in(&repo_path, &["new", "@-"]);
    fs::write(repo_path.join("hello.txt"), "right\n").expect("write right");
    run_jj_in(&repo_path, &["describe", "-m", "right"]);
    run_jj_in(&repo_path, &["new", "left", "@"]);

    let repo = Repo::open(&repo_path).expect("open conflicted repo");
    (temp_dir, repo)
}

#[test]
fn loads_and_applies_an_embedded_conflict_edit() {
    let (temp_dir, repo) = conflict_fixture();
    let summary = repo.show_summary("@").expect("show conflict summary");
    assert!(
        summary
            .diff
            .iter()
            .find(|hunk| hunk.path == "hello.txt")
            .is_some_and(|hunk| hunk.supports_conflict_editor)
    );
    let editor = repo.conflict_editor("@", "hello.txt").expect("load editor");

    assert_eq!(editor.base.content, "hello from jayjay\n");
    assert!(editor.left.content == "left\n" || editor.left.content == "right\n");
    assert!(editor.right.content == "left\n" || editor.right.content == "right\n");
    assert_eq!(editor.side_count, 2);
    assert!(editor.is_text);
    assert!(
        editor
            .result
            .contains(&"<".repeat(editor.marker_length as usize))
    );

    repo.apply_conflict_editor("@", &editor, "combined\n")
        .expect("apply editor");

    assert!(!repo.show("@").expect("show change").info.has_conflict);
    assert_eq!(
        repo.file_content("@", "hello.txt").expect("file content"),
        "combined\n"
    );
    assert_eq!(
        fs::read_to_string(temp_dir.path().join("repo/hello.txt")).expect("working-copy content"),
        "combined\n"
    );
}

#[test]
fn inherited_conflict_points_to_the_matching_direct_parent() {
    let (_temp_dir, repo) = conflict_fixture();
    let original = repo.conflict_editor("@", "hello.txt").unwrap();
    assert!(original.inherited_from.is_none());
    repo.new_change("@", "child").unwrap();
    let child = repo.conflict_editor("@", "hello.txt").unwrap();
    let parent = repo.show_summary("@-").unwrap().info;
    assert_eq!(
        child.inherited_from.as_ref().unwrap().id,
        parent.change_id.id
    );

    let edited = child.result.replace("right", "different");
    repo.apply_conflict_editor("@", &child, &edited).unwrap();
    let changed = repo.conflict_editor("@", "hello.txt").unwrap();
    assert!(changed.inherited_from.is_none());
}

#[test]
fn inherited_conflict_names_a_divergent_parent_by_commit() {
    let (temp_dir, repo) = conflict_fixture();
    let repo_path = temp_dir.path().join("repo");
    drop(repo);
    let base_op = current_op_id(&repo_path);
    run_jj_in(&repo_path, &["describe", "-m", "first version"]);
    run_jj_in(
        &repo_path,
        &["--at-op", &base_op, "describe", "-m", "second version"],
    );

    let repo = Repo::open(&repo_path).unwrap();
    let parent = repo.show_summary("@").unwrap().info;
    assert!(parent.is_divergent());
    repo.new_change(&parent.commit_id.id, "child").unwrap();
    let child = repo.conflict_editor("@", "hello.txt").unwrap();
    assert_eq!(
        child.inherited_from.as_ref().unwrap().id,
        parent.commit_id.id
    );
}

#[test]
fn labels_each_side_with_the_change_jj_recorded_for_it() {
    let (_temp_dir, repo) = conflict_fixture();
    let editor = repo.conflict_editor("@", "hello.txt").expect("load editor");

    assert_eq!(editor.left.label.as_deref(), Some("left"));
    assert_eq!(editor.left.detail, None);
    assert_eq!(editor.left.description.trim(), "left");
    assert!(editor.right.label.unwrap().ends_with("\"right\""));
    assert_eq!(editor.base.label.as_deref(), Some("Common ancestor"));
    assert!(editor.base.detail.is_some());
}

#[test]
fn agent_prompt_points_at_the_conflict_and_says_how_to_reach_it() {
    let (_temp_dir, repo) = conflict_fixture();
    let editor = repo.conflict_editor("@", "hello.txt").expect("load editor");

    let prompt = editor.agent_prompt("/work/repo");
    assert!(prompt.contains("`hello.txt`") && prompt.contains("`/work/repo`"));
    assert!(prompt.contains(&editor.change_id) && prompt.contains("- left: left\n"));
    assert!(!prompt.contains("jj new"));

    let ancestor = ConflictEditorData {
        is_working_copy: false,
        ..editor
    };
    assert!(ancestor.agent_prompt("/work/repo").contains("jj new"));
}

#[test]
fn caps_a_long_change_title_in_a_side_name() {
    let temp = init_jj_repo();
    let path = temp.path().join("repo");
    let title = "a change title far longer than any control that names its side";
    for description in ["left", title] {
        run_jj_in(&path, &["new", "root()+", "-m", description]);
        fs::write(path.join("hello.txt"), format!("{description}\n")).unwrap();
    }
    run_jj_in(&path, &["new", "subject(left)", "@"]);
    let data = Repo::open(&path)
        .unwrap()
        .conflict_editor("@", "hello.txt")
        .unwrap();
    let name = data.right.label.unwrap();
    assert!(
        name.ends_with("a change title far longer than any contr…\""),
        "{name}"
    );
    assert!(data.right.description.contains(title));
}

#[test]
fn revert_names_the_revision_being_undone_in_the_base_slot() {
    let temp = init_jj_repo();
    let path = temp.path().join("repo");
    for name in ["feature", "later"] {
        run_jj_in(&path, &["new", "-m", name]);
        fs::write(path.join("hello.txt"), format!("{name}\n")).unwrap();
    }
    run_jj_in(&path, &["revert", "-r", "@-", "-o", "@"]);
    let repo = Repo::open(&path).unwrap();
    let data = repo.conflict_editor("@+", "hello.txt").unwrap();
    assert_eq!(data.left.label.as_deref(), Some("Revert destination"));
    assert_eq!(data.base.label.as_deref(), Some("Reverted revision"));
    assert_eq!(
        data.right.label.as_deref(),
        Some("Parents of reverted revision")
    );
    assert!(data.left.detail.unwrap().ends_with("\"later\""));
    assert!(data.base.detail.unwrap().ends_with("\"feature\""));
}

#[test]
fn tree_conflicts_do_not_offer_the_file_conflict_editor() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let item = repo_path.join("item");

    run_jj_in(&repo_path, &["new", "@"]);
    fs::write(&item, "file side\n").expect("write file side");
    run_jj_in(&repo_path, &["describe", "-m", "file side"]);
    run_jj_in(&repo_path, &["bookmark", "create", "file-side", "-r", "@"]);

    run_jj_in(&repo_path, &["new", "@-"]);
    fs::create_dir(&item).expect("create directory side");
    fs::write(item.join("child.txt"), "directory side\n").expect("write directory side");
    run_jj_in(&repo_path, &["describe", "-m", "directory side"]);
    run_jj_in(&repo_path, &["new", "file-side", "@"]);

    let repo = Repo::open(&repo_path).expect("open tree conflict");
    let conflicts = repo.resolve_list("@").expect("list tree conflict");
    assert_eq!(conflicts, vec!["item".to_owned()]);
    let summary = repo.show_summary("@").expect("show tree conflict");
    let hunk = summary
        .diff
        .iter()
        .find(|hunk| hunk.path == "item")
        .expect("tree conflict summary");

    assert!(!hunk.supports_conflict_editor);
    assert!(repo.conflict_editor("@", "item").is_err());
}

#[test]
fn non_text_conflicts_do_not_offer_the_file_conflict_editor() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let path = repo_path.join("data.bin");
    run_jj_in(&repo_path, &["new", "@"]);
    fs::write(&path, b"left\0bytes").expect("write left binary");
    run_jj_in(
        &repo_path,
        &["bookmark", "create", "left-binary", "-r", "@"],
    );
    run_jj_in(&repo_path, &["new", "@-"]);
    fs::write(&path, b"right\0bytes").expect("write right binary");
    run_jj_in(&repo_path, &["new", "left-binary", "@"]);

    let repo = Repo::open(&repo_path).expect("open binary conflict");
    let summary = repo.show_summary("@").expect("show binary conflict");
    let hunk = summary
        .diff
        .iter()
        .find(|hunk| hunk.path == "data.bin")
        .expect("binary conflict summary");

    assert!(!hunk.supports_conflict_editor);
    assert!(!repo.conflict_editor("@", "data.bin").unwrap().is_text);
}

#[test]
fn saving_unchanged_markers_keeps_the_conflict() {
    let (_temp_dir, repo) = conflict_fixture();
    let editor = repo.conflict_editor("@", "hello.txt").expect("load editor");

    repo.apply_conflict_editor("@", &editor, &editor.result)
        .expect("save partial resolution");

    assert!(repo.show("@").expect("show change").info.has_conflict);
}

#[test]
fn applies_one_hunk_source_without_editing_marker_prefixes() {
    let (_temp_dir, repo) = conflict_fixture();
    let editor = repo.conflict_editor("@", "hello.txt").expect("load editor");
    let hunk = editor.hunks.first().expect("conflict hunk");

    let result = hunk
        .use_source(&editor.result, MergeHunkChoice::Right)
        .expect("use right hunk");
    repo.apply_conflict_editor("@", &editor, &result)
        .expect("apply hunk resolution");

    assert!(!repo.show("@").expect("show change").info.has_conflict);
    assert_eq!(repo.file_content("@", "hello.txt").unwrap(), hunk.right);
}

#[cfg(unix)]
#[test]
fn metadata_only_conflicts_do_not_offer_the_file_conflict_editor() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let script_path = repo_path.join("script.sh");
    let original = "#!/bin/sh\necho original\n";

    run_jj_in(&repo_path, &["new", "@"]);
    fs::write(&script_path, original).expect("write executable side");
    crate::filesystem::set_executable(&script_path, true).expect("make executable");
    run_jj_in(&repo_path, &["describe", "-m", "executable side"]);
    run_jj_in(&repo_path, &["bookmark", "create", "executable", "-r", "@"]);

    run_jj_in(&repo_path, &["new", "@-"]);
    fs::write(&script_path, original).expect("write non-executable side");
    crate::filesystem::set_executable(&script_path, false).expect("make non-executable");
    run_jj_in(&repo_path, &["describe", "-m", "non-executable side"]);
    run_jj_in(&repo_path, &["new", "executable", "@"]);

    let repo = Repo::open(&repo_path).expect("open executable conflict");
    let summary = repo.show_summary("@").expect("show executable conflict");
    let hunk = summary
        .diff
        .iter()
        .find(|hunk| hunk.path == "script.sh")
        .expect("executable conflict summary");
    let editor = repo
        .conflict_editor("@", "script.sh")
        .expect("load executable conflict");

    assert!(!hunk.supports_conflict_editor);
    assert!(!editor.is_text);
    assert!(editor.hunks.is_empty());
    assert!(
        repo.apply_conflict_editor("@", &editor, &editor.result)
            .is_err()
    );
}

#[test]
fn applies_after_the_same_change_was_amended() {
    let (temp_dir, repo) = conflict_fixture();
    let editor = repo.conflict_editor("@", "hello.txt").expect("load editor");
    repo.describe("@", "rewritten conflict")
        .expect("rewrite conflict");
    fs::write(temp_dir.path().join("repo/other.txt"), "unrelated\n").expect("write other");

    repo.apply_conflict_editor("@", &editor, "combined\n")
        .expect("apply after amend");

    assert!(!repo.show("@").expect("show change").info.has_conflict);
    assert_eq!(
        repo.file_content("@", "hello.txt").expect("file content"),
        "combined\n"
    );
}

#[test]
fn applies_to_a_divergent_working_copy_after_snapshots_rewrite_its_commit() {
    let (temp_dir, repo) = conflict_fixture();
    let repo_path = temp_dir.path().join("repo");
    drop(repo);

    let base_op = current_op_id(&repo_path);
    run_jj_in(&repo_path, &["describe", "-m", "first divergent version"]);
    run_jj_in(
        &repo_path,
        &[
            "--at-op",
            &base_op,
            "describe",
            "-m",
            "second divergent version",
        ],
    );

    let repo = Repo::open(&repo_path).expect("open divergent conflicted repo");
    let working_copy = repo.show("@").expect("show working copy").info;
    assert!(working_copy.is_divergent(), "fixture must be divergent");
    let rev = working_copy.commit_id.id;

    fs::write(repo_path.join("other.txt"), "first snapshot\n").expect("write first edit");
    let editor = repo
        .conflict_editor(&rev, "hello.txt")
        .expect("load current divergent conflict");
    assert!(editor.is_working_copy);

    fs::write(repo_path.join("other.txt"), "second snapshot\n").expect("write second edit");
    repo.apply_conflict_editor(&rev, &editor, "combined\n")
        .expect("apply to the rewritten working copy");

    assert!(
        !repo
            .show("@")
            .expect("show resolved working copy")
            .info
            .has_conflict
    );
    assert_eq!(
        fs::read_to_string(repo_path.join("other.txt")).expect("read preserved edit"),
        "second snapshot\n"
    );
}

#[test]
fn applies_to_a_descendant_the_snapshot_rebased() {
    let (temp_dir, repo) = conflict_fixture();
    let repo_path = temp_dir.path().join("repo");
    repo.describe("@", "merge").expect("describe merge");
    let merge = repo.show("@").expect("show conflicted merge").info;
    repo.edit("left").expect("edit a parent of the merge");
    let editor = repo
        .conflict_editor(&merge.commit_id.id, "hello.txt")
        .expect("load descendant conflict");
    assert!(!editor.is_working_copy);
    fs::write(repo_path.join("other.txt"), "fresh edit\n").expect("write unsnapshotted edit");

    repo.apply_conflict_editor(&merge.commit_id.id, &editor, "combined\n")
        .expect("apply to the stale merge commit id");

    let changes = repo.log("all()").expect("log after apply");
    assert!(
        changes.iter().all(|change| !change.is_divergent()),
        "the apply must not revive the pre-snapshot parent"
    );
    let resolved = changes
        .iter()
        .find(|change| change.change_id.id == merge.change_id.id)
        .expect("resolved merge");
    assert!(!resolved.has_conflict);
    let working_copy = repo.show("@").expect("show working copy").info;
    assert!(resolved.parents.contains(&working_copy.commit_id.id));
}

#[test]
fn rejects_a_conflict_edit_after_the_sides_changed_underneath() {
    let (temp_dir, repo) = conflict_fixture();
    let editor = repo.conflict_editor("@", "hello.txt").expect("load editor");
    let edited = editor.result.replace("right", "changed underneath");
    assert_ne!(edited, editor.result);
    fs::write(temp_dir.path().join("repo/hello.txt"), &edited).expect("write edited markers");

    let error = repo
        .apply_conflict_editor("@", &editor, "combined\n")
        .expect_err("a conflict rewritten underneath the editor must be stale");

    assert!(matches!(error, crate::JayError::ConflictEditorStale { .. }));
}

#[test]
fn rejects_a_conflict_edit_after_the_working_copy_moved_to_another_change() {
    let (_temp_dir, repo) = conflict_fixture();
    let editor = repo.conflict_editor("@", "hello.txt").expect("load editor");
    repo.new_change("@", "different change")
        .expect("move @ to a new change");

    let error = repo
        .apply_conflict_editor("@", &editor, "combined\n")
        .expect_err("stale edit should fail");

    assert!(matches!(error, crate::JayError::ConflictEditorStale { .. }));
}

#[test]
fn merge_editor_name_reads_each_command_form_and_skips_own_actions() {
    let name = |text: &str| {
        let mut config = StackedConfig::with_defaults();
        config.add_layer(ConfigLayer::parse(ConfigSource::User, text).expect("parse config"));
        let settings = UserSettings::from_config_and_home_dir(config, None).expect("settings");
        super::merge_editor_name(&settings)
    };

    assert_eq!(
        name(r#"ui.merge-editor = "p4merge""#).as_deref(),
        Some("p4merge")
    );
    assert_eq!(
        name(r#"ui.merge-editor = "/opt/bin/meld --auto""#).as_deref(),
        Some("meld")
    );
    assert_eq!(
        name(r#"ui.merge-editor = ["/opt/bin/kdiff3", "$base"]"#).as_deref(),
        Some("kdiff3")
    );
    assert_eq!(
        name(r#"ui.merge-editor = { env = {}, command = ["smerge"] }"#).as_deref(),
        Some("smerge")
    );
    assert_eq!(name(r#"ui.merge-editor = ":builtin""#), None);
    assert_eq!(name(r#"ui.merge-editor = "jayjay""#), None);
    assert_eq!(name(""), None);
}

#[cfg(unix)]
#[test]
fn resolves_with_the_configured_merge_editor() {
    let (temp_dir, _) = conflict_fixture();
    let repo_path = temp_dir.path().join("repo");
    jj_test::configure_merge_editor(&repo_path);
    let repo = Repo::open(&repo_path).expect("reopen with merge editor");

    assert_eq!(repo.merge_editor_name().as_deref(), Some("fake"));
    repo.resolve_with_merge_editor("@", "hello.txt")
        .expect("resolve with merge editor");

    assert!(!repo.show("@").expect("show change").info.has_conflict);
    assert_eq!(
        repo.file_content("@", "hello.txt").expect("file content"),
        "merged\n"
    );
}

#[cfg(unix)]
#[test]
fn closing_a_merge_tool_without_saving_keeps_the_conflict_without_an_error() {
    let (temp_dir, repo) = conflict_fixture();
    let repo_path = temp_dir.path().join("repo");
    for (key, value) in [
        ("merge-tools.noop.program", r#""true""#),
        ("merge-tools.noop.merge-args", r#"["$output"]"#),
    ] {
        run_jj_in(&repo_path, &["config", "set", "--repo", key, value]);
    }

    repo.resolve_with_tool("@", "hello.txt", "noop")
        .expect("closing the tool is not an error");

    assert!(repo.show("@").expect("show change").info.has_conflict);
}
