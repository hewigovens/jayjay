use std::fs;
use std::path::Path;

use crate::harness::{click, open_repo, scroll_wheel, scrollable_merge_side, settle_visual};
use gpui::{Modifiers, TestAppContext, px};
use jayjay_core::{MergePane, Repo};
use jj_test::{conflicted_repo, init_jj_repo, run_git, run_jj_in};

fn scrollable_conflicted_repo() -> tempfile::TempDir {
    let temp_dir = init_jj_repo();
    let path = temp_dir.path().join("repo");
    fs::write(path.join("values.rs"), scrollable_merge_side(0)).expect("write base");
    run_jj_in(&path, &["describe", "-m", "base"]);
    run_jj_in(&path, &["new", "@"]);
    fs::write(path.join("values.rs"), scrollable_merge_side(10)).expect("write left");
    run_jj_in(&path, &["describe", "-m", "left"]);
    run_jj_in(&path, &["bookmark", "create", "left-values", "-r", "@"]);
    run_jj_in(&path, &["new", "@-"]);
    fs::write(path.join("values.rs"), scrollable_merge_side(20)).expect("write right");
    run_jj_in(&path, &["describe", "-m", "right"]);
    run_jj_in(&path, &["new", "left-values", "@"]);
    without_user_merge_editor(&path);

    temp_dir
}

/// Ignores the developer's own `ui.merge-editor`.
fn without_user_merge_editor(path: &Path) {
    run_jj_in(
        path,
        &["config", "set", "--repo", "ui.merge-editor", ":builtin"],
    );
}

fn rebased_binary_conflict_repo() -> tempfile::TempDir {
    let temp_dir = init_jj_repo();
    let path = temp_dir.path().join("repo");
    let file = path.join("data.bin");

    fs::write(&file, b"base\0bytes").expect("write base binary");
    run_jj_in(&path, &["describe", "-m", "binary base"]);
    run_jj_in(&path, &["new", "@"]);
    fs::write(&file, b"left\0bytes").expect("write left binary");
    run_jj_in(&path, &["describe", "-m", "left binary"]);
    run_jj_in(&path, &["bookmark", "create", "left-binary", "-r", "@"]);

    run_jj_in(&path, &["new", "@-"]);
    fs::write(&file, b"right\0bytes").expect("write right binary");
    run_jj_in(&path, &["describe", "-m", "right binary"]);
    run_jj_in(&path, &["rebase", "-s", "left-binary", "-d", "@"]);
    run_jj_in(&path, &["edit", "left-binary"]);

    temp_dir
}

#[gpui::test]
fn conflict_only_file_row_hides_unusable_review_controls(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    let detail = Repo::open(&path)
        .expect("open conflicted repo")
        .show_summary("@")
        .expect("show conflict summary");
    assert!(detail.info.is_working_copy);
    assert!(detail.diff[0].is_conflict_only_placeholder());

    let (view, cx) = open_repo(path, cx);
    assert!(cx.debug_bounds("file-row-0").is_some());
    assert!(cx.debug_bounds("review-flat-0").is_none());

    view.update_in(cx, |_, _, cx| {
        jayjay_gpui::app::config::update(cx, |config| config.diff.tree_file_list = true);
        cx.notify();
    });
    settle_visual(cx);
    assert!(cx.debug_bounds("tree-file-0").is_some());
    assert!(cx.debug_bounds("review-tree-0").is_none());
}

#[gpui::test]
fn conflict_banner_edits_and_saves_inside_the_repository_window(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    let initial = Repo::open(&path).expect("open conflicted repo");
    let detail = initial.show("@").expect("show conflicted change");
    assert!(detail.info.has_conflict, "fixture must be conflicted");
    assert_eq!(
        initial.show_summary("@").expect("show summary").diff.len(),
        1,
        "conflicts with no ordinary diff still appear in the file list"
    );
    let (view, cx) = open_repo(path.clone(), cx);

    let edit = cx
        .debug_bounds("conflict-resolve-jayjay")
        .expect("Edit in JayJay button");
    cx.simulate_click(edit.center(), Modifiers::default());
    settle_visual(cx);

    assert!(view.read_with(cx, |view, _| view.conflict_editor_active()));
    assert!(view.read_with(cx, |view, cx| {
        view.conflict_editor_has_syntax_highlights(cx)
    }));
    assert!(view.read_with(cx, |view, cx| {
        view.conflict_editor_has_diff_highlights(cx)
    }));
    assert!(
        cx.debug_bounds("conflict-editor-use-base").is_none(),
        "base should stay hidden until requested"
    );
    assert!(cx.debug_bounds("conflict-editor-use-left").is_some());
    assert!(cx.debug_bounds("conflict-editor-use-right").is_some());
    let base_toggle = cx
        .debug_bounds("conflict-editor-base-toggle")
        .expect("Show Base button");
    cx.simulate_click(base_toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("conflict-editor-use-base").is_some());
    assert!(cx.debug_bounds("conflict-editor-use-left").is_none());
    assert!(cx.debug_bounds("conflict-editor-use-right").is_none());
    let base_toggle = cx
        .debug_bounds("conflict-editor-base-toggle")
        .expect("Back to Left & Right button");
    cx.simulate_click(base_toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("conflict-editor-use-base").is_none());
    assert!(cx.debug_bounds("conflict-editor-use-left").is_some());
    assert!(cx.debug_bounds("conflict-editor-use-right").is_some());

    view.update_in(cx, |view, _, cx| {
        view.set_conflict_editor_result("combined in JayJay\n".to_owned(), cx);
    });
    settle_visual(cx);
    let save = cx
        .debug_bounds("conflict-editor-save")
        .expect("Save Resolution button");
    cx.simulate_click(save.center(), Modifiers::default());
    settle_visual(cx);

    assert!(!view.read_with(cx, |view, _| view.conflict_editor_active()));
    let repo = Repo::open(&path).expect("reopen repo");
    assert!(!repo.show("@").expect("show change").info.has_conflict);
    assert_eq!(
        fs::read_to_string(path.join("greeting.rs")).expect("read resolved file"),
        "combined in JayJay\n"
    );
}

#[gpui::test]
fn accepting_both_saves_the_requested_order(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    let (_view, cx) = open_repo(path.clone(), cx);
    for selector in [
        "conflict-resolve-jayjay",
        "conflict-hunk-0-RightThenLeft",
        "conflict-editor-save",
    ] {
        let button = cx.debug_bounds(selector).expect(selector);
        cx.simulate_click(button.center(), Modifiers::default());
        settle_visual(cx);
    }
    assert!(
        cx.debug_bounds("conflict-use-ours").is_none(),
        "a resolved file drops the conflict banner although its parents still conflict"
    );
    let text = fs::read_to_string(path.join("greeting.rs")).expect("read saved resolution");
    assert_eq!(
        text,
        "fn greeting(name: &str) -> String {\n    format!(\"Welcome from right, {name}\")\n    format!(\"Welcome from left, {name}\")\n}\n"
    );
}

#[cfg(unix)]
#[gpui::test]
fn conflict_banner_resolves_with_the_configured_merge_editor(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    jj_test::configure_merge_editor(&path);
    let (_view, cx) = open_repo(path.clone(), cx);

    let resolve = cx
        .debug_bounds("conflict-resolve-merge-editor")
        .expect("Resolve in merge editor button");
    cx.simulate_click(resolve.center(), Modifiers::default());
    settle_visual(cx);

    let repo = Repo::open(&path).expect("reopen repo");
    assert!(!repo.show("@").expect("show change").info.has_conflict);
    assert_eq!(
        fs::read_to_string(path.join("greeting.rs")).expect("read resolved file"),
        "merged\n"
    );
}

#[cfg(unix)]
#[gpui::test]
fn conflict_banner_menu_offers_the_other_resolutions(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    jj_test::configure_merge_editor(&path);
    let (view, cx) = open_repo(path, cx);

    assert!(cx.debug_bounds("conflict-resolve-jayjay").is_none());
    let more = cx
        .debug_bounds("conflict-resolve-more")
        .expect("more resolutions button");
    cx.simulate_click(more.center(), Modifiers::default());
    settle_visual(cx);
    let edit = cx
        .debug_bounds("context-menu-Edit in JayJay")
        .expect("Edit in JayJay menu item");
    cx.simulate_click(edit.center(), Modifiers::default());
    settle_visual(cx);

    assert!(view.read_with(cx, |view, _| view.conflict_editor_active()));
}

#[gpui::test]
fn rebased_non_text_conflict_shows_banner_without_in_app_editor(cx: &mut TestAppContext) {
    let fixture = rebased_binary_conflict_repo();
    let path = fixture.path().join("repo");
    let repo = Repo::open(&path).expect("open binary conflict");
    let detail = repo.show_summary("@").expect("show binary conflict");
    let hunk = detail
        .diff
        .iter()
        .find(|hunk| hunk.path == "data.bin")
        .expect("binary conflict hunk");
    assert_eq!(
        repo.resolve_list("@").expect("list conflicts"),
        ["data.bin"]
    );
    assert!(!hunk.is_conflict_only_placeholder());
    assert!(!hunk.supports_conflict_editor);

    let (_view, cx) = open_repo(path, cx);

    assert!(cx.debug_bounds("conflict-use-ours").is_some());
    assert!(cx.debug_bounds("conflict-use-theirs").is_some());
    assert!(cx.debug_bounds("conflict-resolve-jayjay").is_none());
}

#[gpui::test]
fn selecting_another_change_cancels_an_in_flight_conflict_load(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let (view, cx) = open_repo(fixture.path().join("repo"), cx);

    let edit = cx
        .debug_bounds("conflict-resolve-jayjay")
        .expect("Edit in JayJay button");
    cx.simulate_click(edit.center(), Modifiers::default());
    view.update_in(cx, |view, _, cx| view.select_change(1, cx));
    settle_visual(cx);

    assert!(!view.read_with(cx, |view, _| view.conflict_editor_active()));
    assert!(
        cx.debug_bounds("conflict-editor-save").is_none(),
        "a superseded conflict load must not open its editor"
    );
}

#[gpui::test]
fn immutable_conflict_offers_no_editor(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    let conflict_rev = Repo::open(&path)
        .expect("open conflicted repo")
        .show("@")
        .expect("show conflicted change")
        .info
        .change_id
        .id;
    run_jj_in(&path, &["new", "-m", "resolved child"]);
    fs::write(path.join("greeting.rs"), "fn greeting() {}\n").expect("resolve child");
    run_jj_in(&path, &["new", "-m", "working child"]);
    run_git(&path, &["tag", "release"]);
    run_jj_in(&path, &["st"]);
    let detail = Repo::open(&path)
        .expect("open conflicted repo")
        .show(&conflict_rev)
        .expect("show conflicted change");
    assert!(
        detail.info.is_immutable,
        "conflict below a tagged resolution must be immutable"
    );
    let (view, cx) = open_repo(path, cx);
    let conflict_ix = view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .position(|change| change.change_id.id == conflict_rev)
            .expect("conflicted change in graph")
    });
    view.update_in(cx, |view, _, cx| view.select_change(conflict_ix, cx));
    settle_visual(cx);

    assert!(cx.debug_bounds("conflict-resolve-jayjay").is_none());
}

#[gpui::test]
fn opens_the_parent_with_the_same_conflict(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    run_jj_in(&path, &["new", "-m", "child"]);
    let parent = Repo::open(&path).unwrap().show_summary("@-").unwrap().info;
    let (view, cx) = open_repo(path, cx);
    click(cx, "conflict-resolve-jayjay");
    click(cx, "conflict-inherited");
    view.read_with(cx, |view, cx| {
        assert!(!view.conflict_editor_active());
        assert_eq!(
            view.view_model()
                .read(cx)
                .selected_change()
                .unwrap()
                .commit_id,
            parent.commit_id
        );
    });
}

#[gpui::test]
fn opens_a_conflicted_parent_outside_the_current_revset(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    run_jj_in(&path, &["new", "-m", "child"]);
    let parent = Repo::open(&path).unwrap().show_summary("@-").unwrap().info;
    let (view, cx) = open_repo(path, cx);
    view.update_in(cx, |view, _, cx| {
        view.view_model()
            .update(cx, |vm, cx| vm.apply_revset("@", cx));
    });
    settle_visual(cx);
    view.read_with(cx, |view, cx| {
        assert_eq!(view.view_model().read(cx).graph.changes.len(), 1);
    });
    click(cx, "conflict-resolve-jayjay");
    click(cx, "conflict-inherited");
    settle_visual(cx);
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(vm.selected_change().unwrap().commit_id, parent.commit_id);
    });
}

#[gpui::test]
fn filtered_hunks_keep_their_original_indices(cx: &mut TestAppContext) {
    let fixture = scrollable_conflicted_repo();
    let (_, cx) = open_repo(fixture.path().join("repo"), cx);
    click(cx, "conflict-resolve-jayjay");
    click(cx, "conflict-unresolved-only");
    click(cx, "conflict-hunk-0-Left");
    assert!(cx.debug_bounds("merge-hunk-0").is_none());
    assert!(cx.debug_bounds("merge-hunk-1").is_some());
    click(cx, "conflict-unresolved-only");
    click(cx, "conflict-hunk-0-Reset");
    assert!(cx.debug_bounds("conflict-hunk-0-Reset").is_none());
    click(cx, "conflict-unresolved-only");
    assert!(cx.debug_bounds("merge-hunk-0").is_some());
}

#[gpui::test]
fn a_pick_after_a_hand_edit_offers_no_reset(cx: &mut TestAppContext) {
    let fixture = scrollable_conflicted_repo();
    let path = fixture.path().join("repo");
    let (view, cx) = open_repo(path.clone(), cx);
    click(cx, "conflict-resolve-jayjay");
    click(cx, "conflict-hunk-0-Left");
    assert!(cx.debug_bounds("conflict-hunk-0-Reset").is_some());
    let original = Repo::open(&path)
        .unwrap()
        .conflict_editor("@", "values.rs")
        .unwrap()
        .result;
    view.update(cx, |view, cx| {
        view.set_conflict_editor_result(format!("edited\n{original}"), cx)
    });
    settle_visual(cx);
    let selected = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |view, _| view.selected_conflict_hunk())
    };
    assert_eq!(selected(cx), 1);
    click(cx, "conflict-hunk-1-Left");
    assert_eq!(selected(cx), 0, "the pick advances to the other conflict");
    assert!(cx.debug_bounds("conflict-hunk-1-Reset").is_none());

    view.update(cx, |view, cx| view.set_conflict_editor_result(original, cx));
    settle_visual(cx);
    click(cx, "conflict-hunk-0-Left");
    assert!(cx.debug_bounds("conflict-hunk-0-Reset").is_some());
}

#[gpui::test]
fn returning_to_an_earlier_conflict_scrolls_it_into_view(cx: &mut TestAppContext) {
    let fixture = scrollable_conflicted_repo();
    let path = fixture.path().join("repo");
    let (view, cx) = open_repo(path.clone(), cx);
    click(cx, "conflict-resolve-jayjay");
    let original = Repo::open(&path)
        .unwrap()
        .conflict_editor("@", "values.rs")
        .unwrap()
        .result;
    click(cx, "conflict-hunk-0-Left");
    view.update(cx, |view, cx| view.set_conflict_editor_result(original, cx));
    settle_visual(cx);
    click(cx, "conflict-hunk-1-Left");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected_conflict_hunk()),
        0
    );
    let header = cx.debug_bounds("conflict-result-hunks").unwrap();
    let action = cx.debug_bounds("conflict-hunk-0-Left").unwrap();
    assert!(action.top() > header.bottom());
}

#[gpui::test]
fn conflict_editor_panes_stay_aligned_while_scrolling(cx: &mut TestAppContext) {
    let fixture = scrollable_conflicted_repo();
    let (view, cx) = open_repo(fixture.path().join("repo"), cx);

    let edit = cx
        .debug_bounds("conflict-resolve-jayjay")
        .expect("Edit in JayJay button");
    cx.simulate_click(edit.center(), Modifiers::default());
    settle_visual(cx);
    assert!(view.read_with(cx, |view, _| view.conflict_editor_active()));

    let second_before = cx
        .debug_bounds("merge-hunk-1")
        .expect("second conflict card");
    let left = cx
        .debug_bounds("conflict-editor-source-scroll-0")
        .expect("left source pane");
    scroll_wheel(cx, left.center(), px(-900.));

    let (left_line, right_line) = view.read_with(cx, |view, cx| {
        (
            view.conflict_editor_pane_center(MergePane::Left, cx)
                .expect("left center"),
            view.conflict_editor_pane_center(MergePane::Right, cx)
                .expect("right center"),
        )
    });
    assert!(left_line > 1., "wheel input should scroll the left source");
    assert!(
        (left_line - right_line).abs() < 1.,
        "the right source should follow the left one ({left_line} vs {right_line})"
    );
    let second_after = cx
        .debug_bounds("merge-hunk-1")
        .expect("tracked second conflict card");
    assert!(
        second_after.origin.y < second_before.origin.y,
        "scrolling toward the second conflict should reveal its card"
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.selected_conflict_hunk()),
        0,
        "tracking the visible conflict must not move the explicit selection"
    );
}

#[gpui::test]
fn keyboard_shortcuts_merge_hunks_accept_left(cx: &mut TestAppContext) {
    let fixture = conflicted_repo();
    let path = fixture.path().join("repo");
    let (_, cx) = open_repo(path.clone(), cx);
    let edit = cx.debug_bounds("conflict-resolve-jayjay").unwrap();
    cx.simulate_click(edit.center(), Modifiers::default());
    settle_visual(cx);
    cx.update(|window, cx| window.focus_next(cx));
    crate::harness::keys(cx, "alt-left");
    let save = cx.debug_bounds("conflict-editor-save").unwrap();
    cx.simulate_click(save.center(), Modifiers::default());
    settle_visual(cx);
    let result = fs::read_to_string(path.join("greeting.rs")).unwrap();
    assert!(result.contains("Welcome from left"), "{result}");
    assert!(!result.contains("Welcome from right"), "{result}");
}
