use std::fs;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use jayjay_core::diff::LinePosition;
use jayjay_core::{ChangeInfo, Repo};
use jayjay_gpui::app::actions::UndoOperation;
use jayjay_gpui::repo::RepoWindow;
use jj_test::{LinearFixture, changed_paths, current_op_id, run_git, run_jj_in};

use crate::harness::*;

const NOTES_BASE: &str = "alpha\nctx1\nctx2\nctx3\nctx4\nbeta\n";
const NOTES_EDITED: &str = "alpha\nfirst edit\nctx1\nctx2\nctx3\nctx4\nbeta\nsecond edit\n";
const NOTES_FIRST_ONLY: &str = "alpha\nfirst edit\nctx1\nctx2\nctx3\nctx4\nbeta\n";
const NOTES_SECOND_ONLY: &str = "alpha\nctx1\nctx2\nctx3\nctx4\nbeta\nsecond edit\n";

fn select_change_by_subject(
    view: &Entity<RepoWindow>,
    cx: &mut VisualTestContext,
    subject: &str,
) -> ChangeInfo {
    let target = change_with_subject(view, cx, subject);
    let ix = view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .position(|c| c.commit_id.id == target.commit_id.id)
            .expect("change row")
    });
    view.update(cx, |view, cx| {
        view.handle_change_row_click(ix, Modifiers::default(), cx);
    });
    settle_visual(cx);
    target
}

fn file_row_selector(
    view: &Entity<RepoWindow>,
    cx: &mut VisualTestContext,
    path: &str,
) -> &'static str {
    let ix = view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .files
            .as_ref()
            .and_then(|files| files.iter().position(|h| h.path == path))
            .unwrap_or_else(|| panic!("missing file {path}"))
    });
    selector(format!("file-row-{ix}"))
}

fn build_multi_file_fixture(files: &[(&str, &str)], targets: &[&str]) -> LinearFixture {
    let fixture = LinearFixture::build();
    for &target in targets {
        run_jj_in(&fixture.path, &["new", "--no-edit", "-m", target, "@"]);
    }
    run_jj_in(&fixture.path, &["new", "-m", "source"]);
    for &(name, content) in files {
        fs::write(fixture.path.join(name), content).unwrap();
    }
    run_jj_in(&fixture.path, &["st"]);
    fixture
}

#[gpui::test]
fn dragging_one_file_moves_it_and_one_undo_reverts(cx: &mut TestAppContext) {
    let fixture = build_multi_file_fixture(&[("beta.txt", "beta\n")], &["target"]);
    fs::rename(
        fixture.path.join("hello.txt"),
        fixture.path.join("renamed.txt"),
    )
    .unwrap();
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_fixture(&fixture, cx);
    let source = select_change_by_subject(&view, cx, "source");
    let target = change_with_subject(&view, cx, "target");

    let renamed_row = file_row_selector(&view, cx, "renamed.txt");
    drag_between(
        cx,
        renamed_row,
        selector(format!("dag-change-{}", target.commit_id.id)),
    );

    let repo = Repo::open(&fixture.path).unwrap();
    let target_diff = repo.show_summary(&target.change_id.id).unwrap().diff;
    assert_eq!(
        changed_paths(&repo, &target.change_id.id),
        vec!["renamed.txt"]
    );
    assert_eq!(target_diff[0].old_path.as_deref(), Some("hello.txt"));
    assert_eq!(changed_paths(&repo, &source.change_id.id), vec!["beta.txt"]);
    view.read_with(cx, |view, cx| {
        assert!(view.view_model().read(cx).error.is_none());
        assert_eq!(
            view.toast().as_deref(),
            Some("Moved renamed.txt into target.")
        );
    });

    cx.dispatch_action(UndoOperation);
    settle_visual(cx);

    let repo = Repo::open(&fixture.path).unwrap();
    assert_eq!(
        changed_paths(&repo, &target.change_id.id),
        Vec::<String>::new()
    );
    assert_eq!(
        changed_paths(&repo, &source.change_id.id),
        vec!["beta.txt", "renamed.txt"]
    );
}

#[gpui::test]
fn dragging_part_of_multi_file_selection_moves_all_selected_files(cx: &mut TestAppContext) {
    let fixture = build_multi_file_fixture(
        &[("a.txt", "a\n"), ("b.txt", "b\n"), ("c.txt", "c\n")],
        &["target"],
    );
    let (view, cx) = open_fixture(&fixture, cx);
    let source = select_change_by_subject(&view, cx, "source");
    let target = change_with_subject(&view, cx, "target");

    let (a_ix, b_ix) = view.read_with(cx, |view, cx| {
        let files = view.view_model().read(cx).files.as_ref().unwrap();
        (
            files.iter().position(|h| h.path == "a.txt").unwrap(),
            files.iter().position(|h| h.path == "b.txt").unwrap(),
        )
    });
    view.update(cx, |view, cx| {
        view.handle_file_row_click(a_ix, Modifiers::default(), cx);
        view.handle_file_row_click(b_ix, Modifiers::secondary_key(cx), cx);
    });
    settle_visual(cx);

    drag_between(
        cx,
        selector(format!("file-row-{b_ix}")),
        selector(format!("dag-change-{}", target.commit_id.id)),
    );

    let repo = Repo::open(&fixture.path).unwrap();
    assert_eq!(
        changed_paths(&repo, &target.change_id.id),
        vec!["a.txt", "b.txt"]
    );
    assert_eq!(changed_paths(&repo, &source.change_id.id), vec!["c.txt"]);
    view.read_with(cx, |view, _| {
        assert_eq!(view.toast().as_deref(), Some("Moved 2 files into target."));
    });
}

#[gpui::test]
fn dragging_diff_edit_selection_moves_only_selected_lines_and_exits(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    fs::write(fixture.path.join("notes.txt"), NOTES_BASE).unwrap();
    run_jj_in(&fixture.path, &["new", "--no-edit", "-m", "target", "@"]);
    run_jj_in(&fixture.path, &["new", "-m", "source"]);
    fs::write(fixture.path.join("notes.txt"), NOTES_EDITED).unwrap();
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_fixture(&fixture, cx);
    let source = select_change_by_subject(&view, cx, "source");
    let target = change_with_subject(&view, cx, "target");

    view.update_in(cx, |view, _, cx| view.enter_diff_edit(cx));
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| view.toggle_diff_edit_all(cx));
    settle_visual(cx);
    assert!(
        cx.debug_bounds("diff-edit-drag-handle").is_none(),
        "drag handle must hide when nothing is selected"
    );

    view.update_in(cx, |view, _, cx| {
        view.toggle_diff_edit_line("notes.txt", LinePosition::from_index(1), cx);
    });
    settle_visual(cx);
    assert!(cx.debug_bounds("diff-edit-drag-handle").is_some());

    drag_between(
        cx,
        "diff-edit-drag-handle",
        selector(format!("dag-change-{}", target.commit_id.id)),
    );

    assert!(!view.read_with(cx, |view, _| view.diff_edit_active()));
    let repo = Repo::open(&fixture.path).unwrap();
    assert_eq!(
        repo.file_content(&target.change_id.id, "notes.txt")
            .unwrap(),
        NOTES_FIRST_ONLY
    );
    assert_eq!(
        repo.file_content(&source.change_id.id, "notes.txt")
            .unwrap(),
        NOTES_SECOND_ONLY
    );
    view.read_with(cx, |view, _| {
        assert_eq!(view.toast().as_deref(), Some("Moved 1 line into target."));
    });
}

#[gpui::test]
fn dragging_from_a_selection_leaves_out_files_under_a_collapsed_folder(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["new", "--no-edit", "-m", "target", "@"]);
    run_jj_in(&fixture.path, &["new", "-m", "source"]);
    fs::create_dir_all(fixture.path.join("src")).unwrap();
    for path in ["src/nested.txt", "top.txt"] {
        fs::write(fixture.path.join(path), "new file\n").unwrap();
    }
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_fixture(&fixture, cx);
    cx.update(|_, cx| jayjay_gpui::app::config::update(cx, |c| c.diff.tree_file_list = true));
    let source = select_change_by_subject(&view, cx, "source");
    let target = change_with_subject(&view, cx, "target");

    let (nested_ix, top_ix) = view.read_with(cx, |view, cx| {
        let files = view.view_model().read(cx).files.as_ref().unwrap();
        (
            files
                .iter()
                .position(|h| h.path == "src/nested.txt")
                .unwrap(),
            files.iter().position(|h| h.path == "top.txt").unwrap(),
        )
    });
    view.update(cx, |view, cx| {
        view.handle_file_row_click(nested_ix, Modifiers::default(), cx);
        view.handle_file_row_click(top_ix, Modifiers::secondary_key(cx), cx);
        view.toggle_dir("src".to_owned(), cx);
    });
    settle_visual(cx);

    let top_row = (0..2)
        .map(|row| selector(format!("tree-file-{row}")))
        .find(|row| cx.debug_bounds(row).is_some())
        .expect("the one file row left visible");
    drag_between(
        cx,
        top_row,
        selector(format!("dag-change-{}", target.commit_id.id)),
    );

    let repo = Repo::open(&fixture.path).unwrap();
    assert_eq!(changed_paths(&repo, &target.change_id.id), vec!["top.txt"]);
    assert_eq!(
        changed_paths(&repo, &source.change_id.id),
        vec!["src/nested.txt"]
    );
}

#[gpui::test]
fn a_move_whose_source_or_selection_changed_since_it_was_shown_is_cancelled(
    cx: &mut TestAppContext,
) {
    let fixture = LinearFixture::build();
    fs::write(fixture.path.join("notes.txt"), NOTES_BASE).unwrap();
    run_jj_in(&fixture.path, &["new", "--no-edit", "-m", "target", "@"]);
    run_jj_in(&fixture.path, &["new", "-m", "source"]);
    fs::write(fixture.path.join("notes.txt"), NOTES_EDITED).unwrap();
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_fixture(&fixture, cx);
    select_change_by_subject(&view, cx, "source");
    let target = change_with_subject(&view, cx, "target");
    let cancelled = "Move cancelled: the changes were rewritten meanwhile";

    let notes_row = file_row_selector(&view, cx, "notes.txt");
    let bounds = cx.debug_bounds(notes_row).expect("notes row");
    cx.simulate_mouse_down(bounds.center(), MouseButton::Right, Modifiers::default());
    settle_visual(cx);
    cx.simulate_keystrokes("m");
    settle_visual(cx);
    assert!(cx.debug_bounds("move-picker-panel").is_some());
    fs::write(fixture.path.join("late.txt"), "late\n").unwrap();
    run_jj_in(&fixture.path, &["st"]);
    view.update_in(cx, |view, _, cx| {
        view.view_model().update(cx, |vm, cx| vm.refresh(false, cx));
    });
    settle_visual(cx);
    let op_before = current_op_id(&fixture.path);
    cx.simulate_keystrokes("enter");
    settle_visual(cx);
    assert_eq!(current_op_id(&fixture.path), op_before);
    view.read_with(cx, |view, cx| {
        assert_eq!(view.view_model().read(cx).error.as_deref(), Some(cancelled));
    });
    click(cx, "error-ok");

    view.update_in(cx, |view, _, cx| view.enter_diff_edit(cx));
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| view.toggle_diff_edit_all(cx));
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| {
        view.toggle_diff_edit_line("notes.txt", LinePosition::from_index(1), cx);
    });
    settle_visual(cx);
    let handle = cx.debug_bounds("diff-edit-drag-handle").expect("handle");
    let row = cx
        .debug_bounds(selector(format!("dag-change-{}", target.commit_id.id)))
        .expect("target row");
    cx.simulate_mouse_down(handle.center(), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(row.center(), MouseButton::Left, Modifiers::default());
    view.update_in(cx, |view, _, cx| {
        view.toggle_diff_edit_line("notes.txt", LinePosition::from_index(7), cx);
    });
    cx.simulate_mouse_up(row.center(), MouseButton::Left, Modifiers::default());
    settle_visual(cx);
    assert_eq!(current_op_id(&fixture.path), op_before);
    assert!(view.read_with(cx, |view, _| view.diff_edit_active()));
}

#[gpui::test]
fn keys_cannot_swap_the_line_selection_under_a_drag(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    for name in ["a.txt", "b.txt"] {
        fs::write(fixture.path.join(name), "base\n").unwrap();
    }
    run_jj_in(&fixture.path, &["new", "--no-edit", "-m", "target", "@"]);
    run_jj_in(&fixture.path, &["new", "-m", "source"]);
    for name in ["a.txt", "b.txt"] {
        fs::write(fixture.path.join(name), "base\nedit\n").unwrap();
    }
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_fixture(&fixture, cx);
    select_change_by_subject(&view, cx, "source");
    let target = change_with_subject(&view, cx, "target");

    view.update_in(cx, |view, _, cx| view.enter_diff_edit(cx));
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| view.toggle_diff_edit_all(cx));
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| {
        view.toggle_diff_edit_line("a.txt", LinePosition::from_index(1), cx);
    });
    settle_visual(cx);
    let handle = cx.debug_bounds("diff-edit-drag-handle").expect("handle");
    let row = cx
        .debug_bounds(selector(format!("dag-change-{}", target.commit_id.id)))
        .expect("target row");
    cx.simulate_mouse_down(handle.center(), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(row.center(), MouseButton::Left, Modifiers::default());
    assert!(cx.debug_bounds("drag-ghost-esc-hint").is_some());
    cx.simulate_keystrokes("down space down space");
    cx.simulate_mouse_move(row.center(), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(row.center(), MouseButton::Left, Modifiers::default());
    settle_visual(cx);

    let repo = Repo::open(&fixture.path).unwrap();
    assert_eq!(changed_paths(&repo, &target.change_id.id), vec!["a.txt"]);
}

#[gpui::test]
fn move_drop_refuses_immutable_and_source_without_recording_an_op(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_git(&fixture.path, &["tag", "pinned"]);
    run_jj_in(&fixture.path, &["new", "-m", "source"]);
    fs::write(
        fixture.path.join("README.md"),
        "# Sample project\nline one\n",
    )
    .unwrap();
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_fixture(&fixture, cx);
    let source = select_change_by_subject(&view, cx, "source");
    let immutable = change_with_subject(&view, cx, "add feature");
    assert!(immutable.is_immutable, "tagged commit must be immutable");
    let op_before = current_op_id(&fixture.path);

    let file_row = file_row_selector(&view, cx, "README.md");
    for target_commit_id in [&immutable.commit_id.id, &source.commit_id.id] {
        drag_between(
            cx,
            file_row,
            selector(format!("dag-change-{target_commit_id}")),
        );
        assert_eq!(current_op_id(&fixture.path), op_before);
        view.read_with(cx, |view, cx| {
            assert!(view.toast().is_none());
            assert!(view.view_model().read(cx).error.is_none());
        });
    }

    view.update_in(cx, |view, _, cx| view.enter_diff_edit(cx));
    settle_visual(cx);
    for target_commit_id in [&immutable.commit_id.id, &source.commit_id.id] {
        drag_between(
            cx,
            "diff-edit-drag-handle",
            selector(format!("dag-change-{target_commit_id}")),
        );
        assert_eq!(current_op_id(&fixture.path), op_before);
        view.read_with(cx, |view, cx| {
            assert!(view.diff_edit_active());
            assert!(view.toast().is_none());
            assert!(view.view_model().read(cx).error.is_none());
        });
    }
}

#[gpui::test]
fn file_drag_and_menu_refused_in_compare_multi_change_and_immutable(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_git(&fixture.path, &["tag", "pinned"]);
    run_jj_in(
        &fixture.path,
        &["new", "--no-edit", "-m", "target", "subject(\"initial\")"],
    );
    run_jj_in(&fixture.path, &["new", "-m", "source"]);
    fs::write(fixture.path.join("alpha.txt"), "alpha\n").unwrap();
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_fixture(&fixture, cx);
    let target = change_with_subject(&view, cx, "target");
    let immutable = change_with_subject(&view, cx, "add feature");
    assert!(immutable.is_immutable);
    let op_before = current_op_id(&fixture.path);

    let has_move_menu = |view: &Entity<RepoWindow>, cx: &mut VisualTestContext, path: &str| {
        view.read_with(cx, |view, cx| {
            view.build_file_context_menu(path, cx)
                .iter()
                .any(|item| item.label.as_ref() == "Move into Change…")
        })
    };

    select_change_by_subject(&view, cx, "add feature");
    let imm_file = view.read_with(cx, |view, cx| {
        view.view_model().read(cx).files.as_ref().unwrap()[0]
            .path
            .clone()
    });
    assert!(!has_move_menu(&view, cx, &imm_file));
    let imm_row = file_row_selector(&view, cx, &imm_file);
    drag_between(
        cx,
        imm_row,
        selector(format!("dag-change-{}", target.commit_id.id)),
    );
    assert_eq!(current_op_id(&fixture.path), op_before);
    view.read_with(cx, |view, cx| {
        assert!(view.view_model().read(cx).error.is_none());
    });

    let source = select_change_by_subject(&view, cx, "source");
    let (source_ix, target_ix) = view.read_with(cx, |view, cx| {
        let changes = &view.view_model().read(cx).graph.changes;
        (
            changes
                .iter()
                .position(|c| c.commit_id.id == source.commit_id.id)
                .unwrap(),
            changes
                .iter()
                .position(|c| c.commit_id.id == target.commit_id.id)
                .unwrap(),
        )
    });
    view.update(cx, |view, cx| {
        view.handle_change_row_click(target_ix, Modifiers::secondary_key(cx), cx);
    });
    settle_visual(cx);
    assert!(view.read_with(cx, |view, cx| view.view_model().read(cx).compare.is_some()));
    assert!(!has_move_menu(&view, cx, "alpha.txt"));
    let cmp_row = file_row_selector(&view, cx, "alpha.txt");
    drag_between(
        cx,
        cmp_row,
        selector(format!("dag-change-{}", target.commit_id.id)),
    );
    assert_eq!(current_op_id(&fixture.path), op_before);
    view.read_with(cx, |view, cx| {
        assert!(view.view_model().read(cx).error.is_none());
    });

    view.update(cx, |view, cx| {
        view.handle_change_row_click(source_ix, Modifiers::default(), cx);
        view.handle_change_row_click(
            target_ix,
            Modifiers {
                shift: true,
                ..Default::default()
            },
            cx,
        );
    });
    settle_visual(cx);
    assert!(view.read_with(cx, |view, cx| {
        view.view_model().read(cx).has_multiple_change_selection()
    }));
    assert!(!has_move_menu(&view, cx, "alpha.txt"));
}

#[gpui::test]
fn move_into_change_picker_filters_navigates_and_moves_by_keyboard(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_git(&fixture.path, &["tag", "pinned"]);
    fs::write(fixture.path.join("notes.txt"), NOTES_BASE).unwrap();
    run_jj_in(
        &fixture.path,
        &["new", "--no-edit", "-m", "dest-alpha", "@"],
    );
    run_jj_in(&fixture.path, &["new", "--no-edit", "-m", "dest-beta", "@"]);
    run_jj_in(&fixture.path, &["new", "-m", "source"]);
    fs::write(fixture.path.join("alpha.txt"), "alpha\n").unwrap();
    fs::write(fixture.path.join("notes.txt"), NOTES_EDITED).unwrap();
    run_jj_in(&fixture.path, &["st"]);

    let (view, cx) = open_fixture(&fixture, cx);
    let source = select_change_by_subject(&view, cx, "source");
    let dest_alpha = change_with_subject(&view, cx, "dest-alpha");
    let dest_beta = change_with_subject(&view, cx, "dest-beta");
    let immutable = change_with_subject(&view, cx, "add feature");
    assert!(immutable.is_immutable);

    let candidates = [
        ("dest-beta", &dest_beta),
        ("dest-alpha", &dest_alpha),
        ("add feature", &immutable),
        ("source", &source),
    ];
    let shown_destinations = |cx: &mut VisualTestContext| -> Vec<&'static str> {
        candidates
            .iter()
            .filter(|(_, change)| {
                cx.debug_bounds(selector(format!(
                    "move-picker-change-{}",
                    change.commit_id.id
                )))
                .is_some()
            })
            .map(|(name, _)| *name)
            .collect()
    };

    let alpha_row = file_row_selector(&view, cx, "alpha.txt");
    let open_file_move_picker = |cx: &mut VisualTestContext| {
        let bounds = cx.debug_bounds(alpha_row).expect("alpha row");
        cx.simulate_mouse_down(bounds.center(), MouseButton::Right, Modifiers::default());
        settle_visual(cx);
        cx.simulate_keystrokes("m");
        settle_visual(cx);
    };

    open_file_move_picker(cx);
    assert!(cx.debug_bounds("move-picker-panel").is_some());
    assert_eq!(shown_destinations(cx), vec!["dest-beta", "dest-alpha"]);

    let op_before = current_op_id(&fixture.path);
    cx.simulate_input("beta");
    settle_visual(cx);
    assert_eq!(shown_destinations(cx), vec!["dest-beta"]);
    cx.simulate_keystrokes("escape");
    settle_visual(cx);
    assert!(cx.debug_bounds("move-picker-panel").is_none());
    assert_eq!(current_op_id(&fixture.path), op_before);

    open_file_move_picker(cx);
    cx.simulate_keystrokes("down enter");
    settle_visual(cx);

    let repo = Repo::open(&fixture.path).unwrap();
    assert_eq!(
        changed_paths(&repo, &dest_alpha.change_id.id),
        vec!["alpha.txt"]
    );
    assert_eq!(
        changed_paths(&repo, &source.change_id.id),
        vec!["notes.txt"]
    );
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.toast().as_deref(),
            Some("Moved alpha.txt into dest-alpha.")
        );
    });

    view.update_in(cx, |view, _, cx| view.enter_diff_edit(cx));
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| view.toggle_diff_edit_all(cx));
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| {
        view.toggle_diff_edit_line("notes.txt", LinePosition::from_index(1), cx);
    });
    settle_visual(cx);
    click(cx, "diff-edit-move-into-change");
    assert!(cx.debug_bounds("move-picker-panel").is_some());
    cx.simulate_input("beta");
    settle_visual(cx);
    cx.simulate_keystrokes("enter");
    settle_visual(cx);

    assert!(!view.read_with(cx, |view, _| view.diff_edit_active()));
    let repo = Repo::open(&fixture.path).unwrap();
    assert_eq!(
        repo.file_content(&dest_beta.change_id.id, "notes.txt")
            .unwrap(),
        NOTES_FIRST_ONLY
    );
    assert_eq!(
        repo.file_content(&source.change_id.id, "notes.txt")
            .unwrap(),
        NOTES_SECOND_ONLY
    );
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.toast().as_deref(),
            Some("Moved 1 line into dest-beta.")
        );
    });
}
