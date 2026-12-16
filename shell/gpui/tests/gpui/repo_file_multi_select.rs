use std::fs;

use crate::harness::{install_test_globals, load_selected_change_files, settle_visual};
use gpui::{Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, px, size};
use jayjay_gpui::repo::window::context_menu::ContextMenuItem;
use jayjay_gpui::repo::{ActivePane, RepoWindow};
use jj_test::{LinearFixture, run_jj_in};

/// Working copy with four files in list order: README.md, feature.txt, wip1.txt, wip2.txt.
fn open_repo(
    cx: &mut TestAppContext,
) -> (LinearFixture, Entity<RepoWindow>, &mut VisualTestContext) {
    let fixture = LinearFixture::build();
    fixture.add_tracked_working_copy_edits();
    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    (fixture, view, cx)
}

fn file_index(view: &Entity<RepoWindow>, cx: &mut VisualTestContext, path: &str) -> usize {
    view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .files
            .as_ref()
            .and_then(|files| files.iter().position(|h| h.path == path))
            .unwrap_or_else(|| panic!("file {path} present in the loaded diff"))
    })
}

fn click(view: &Entity<RepoWindow>, cx: &mut VisualTestContext, path: &str, modifiers: Modifiers) {
    let ix = file_index(view, cx, path);
    view.update_in(cx, |view, _, cx| {
        view.handle_file_row_click(ix, modifiers, cx);
    });
    settle_visual(cx);
}

fn selection(view: &Entity<RepoWindow>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| view.multi_selected_file_paths(cx))
}

fn primary_path(view: &Entity<RepoWindow>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .selected_hunk()
            .map(|h| h.path.clone())
    })
}

fn reviewed(view: &Entity<RepoWindow>, cx: &mut VisualTestContext, path: &str) -> bool {
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        let change_id = vm.selected_change().expect("change").change_id.id.clone();
        let hunk = vm
            .files
            .as_ref()
            .and_then(|files| files.iter().find(|h| h.path == path).cloned())
            .expect("hunk");
        view.is_reviewed(&change_id, &hunk.path, &hunk.review_identity)
    })
}

fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Default::default()
    }
}

#[gpui::test]
fn secondary_click_toggles_files_in_and_out_of_the_selection(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo(cx);

    click(&view, cx, "wip1.txt", Modifiers::default());
    assert_eq!(selection(&view, cx), ["wip1.txt"]);

    let secondary = cx.read(Modifiers::secondary_key);
    click(&view, cx, "wip2.txt", secondary);
    assert_eq!(selection(&view, cx), ["wip1.txt", "wip2.txt"]);
    assert_eq!(
        primary_path(&view, cx).as_deref(),
        Some("wip2.txt"),
        "toggle-add moves the primary selection to the added file"
    );

    click(&view, cx, "wip1.txt", secondary);
    assert_eq!(
        selection(&view, cx),
        ["wip2.txt"],
        "toggling a member removes it without disturbing the rest"
    );
}

#[gpui::test]
fn shift_click_extends_a_range_from_the_anchor(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo(cx);

    click(&view, cx, "README.md", Modifiers::default());
    click(&view, cx, "wip1.txt", shift());
    assert_eq!(
        selection(&view, cx),
        ["README.md", "feature.txt", "wip1.txt"]
    );

    // The anchor stays put, so a second shift-click re-ranges from README.md.
    click(&view, cx, "wip2.txt", shift());
    assert_eq!(
        selection(&view, cx),
        ["README.md", "feature.txt", "wip1.txt", "wip2.txt"]
    );
}

#[gpui::test]
fn plain_click_collapses_the_selection_to_one_file(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo(cx);

    click(&view, cx, "README.md", Modifiers::default());
    click(&view, cx, "wip2.txt", shift());
    assert_eq!(selection(&view, cx).len(), 4);

    click(&view, cx, "feature.txt", Modifiers::default());
    assert_eq!(selection(&view, cx), ["feature.txt"]);
}

#[gpui::test]
fn switching_changes_clears_the_multi_selection(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo(cx);

    click(&view, cx, "wip1.txt", Modifiers::default());
    let secondary = cx.read(Modifiers::secondary_key);
    click(&view, cx, "wip2.txt", secondary);
    assert_eq!(selection(&view, cx).len(), 2);

    let other_ix = view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .position(|c| c.description.trim() == "add feature")
            .expect("fixture contains add feature change")
    });
    view.update_in(cx, |view, _, cx| view.select_change(other_ix, cx));
    settle_visual(cx);

    assert!(selection(&view, cx).is_empty());
}

fn menu_labels(items: &[ContextMenuItem]) -> Vec<String> {
    items.iter().map(|item| item.label.to_string()).collect()
}

#[gpui::test]
fn batch_menu_targets_the_whole_selection_and_drops_single_file_items(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo(cx);

    click(&view, cx, "wip1.txt", Modifiers::default());
    let secondary = cx.read(Modifiers::secondary_key);
    click(&view, cx, "wip2.txt", secondary);

    let items = view.read_with(cx, |view, cx| view.build_file_context_menu("wip1.txt", cx));
    let labels = menu_labels(&items);
    assert!(
        labels.iter().any(|l| l == "Split 2 Files to New Change"),
        "{labels:?}"
    );
    assert!(labels.iter().any(|l| l == "Commit 2 Files"), "{labels:?}");
    assert!(
        !labels.iter().any(|l| l == "Copy Path"),
        "single-file inspection items must not appear on a batch selection: {labels:?}"
    );

    // A right-click outside the selection targets just the clicked file.
    let items = view.read_with(cx, |view, cx| view.build_file_context_menu("README.md", cx));
    let labels = menu_labels(&items);
    assert!(
        labels.iter().any(|l| l == "Split to New Change"),
        "{labels:?}"
    );
}

#[gpui::test]
fn hiding_reviewed_files_prunes_them_from_the_multi_selection(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo(cx);

    click(&view, cx, "README.md", Modifiers::default());
    click(&view, cx, "wip1.txt", shift());
    assert_eq!(
        selection(&view, cx),
        ["README.md", "feature.txt", "wip1.txt"]
    );

    mark_reviewed(&view, cx, "wip1.txt");

    let toggle = cx
        .debug_bounds("file-hide-reviewed")
        .expect("hide reviewed button shows once a file is reviewed");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert_eq!(selection(&view, cx), ["README.md", "feature.txt"]);
    assert_eq!(primary_path(&view, cx).as_deref(), Some("README.md"));
    mark_reviewed(&view, cx, "feature.txt");
    settle_visual(cx);
    assert_eq!(selection(&view, cx), ["README.md"]);

    let toggle = cx
        .debug_bounds("file-hide-reviewed")
        .expect("hide reviewed button stays visible while the filter is on");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert_eq!(selection(&view, cx), ["README.md"]);
}

fn mark_reviewed(view: &Entity<RepoWindow>, cx: &mut VisualTestContext, path: &str) {
    view.update_in(cx, |view, _, cx| {
        let (change_id, identity) = {
            let vm = view.view_model().read(cx);
            let change = vm.selected_change().expect("selected change");
            let hunk = vm
                .files
                .as_ref()
                .and_then(|files| files.iter().find(|h| h.path == path))
                .expect("hunk");
            (change.change_id.id.clone(), hunk.review_identity.clone())
        };
        view.toggle_reviewed(change_id, path.to_owned(), identity, cx);
    });
    settle_visual(cx);
}

#[gpui::test]
fn space_toggles_review_marks_for_the_whole_selection(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo(cx);
    click(&view, cx, "README.md", Modifiers::default());
    click(&view, cx, "wip1.txt", shift());
    let selected = selection(&view, cx);
    assert!(selected.len() >= 2, "range selection active: {selected:?}");

    view.update_in(cx, |view, _, cx| {
        view.toggle_reviewed_for_selected_files(cx)
    });
    settle_visual(cx);
    for path in &selected {
        assert!(
            reviewed(&view, cx, path),
            "{path} marked with the selection"
        );
    }
    assert_eq!(
        selection(&view, cx),
        ["wip2.txt"],
        "marking moves on to the next unreviewed file"
    );

    click(&view, cx, "README.md", Modifiers::default());
    click(&view, cx, "wip1.txt", shift());
    view.update_in(cx, |view, _, cx| {
        view.toggle_reviewed_for_selected_files(cx)
    });
    settle_visual(cx);
    assert_eq!(
        selection(&view, cx),
        selected,
        "unmarking keeps the selection"
    );
    for path in &selected {
        assert!(
            !reviewed(&view, cx, path),
            "{path} unmarked with the selection"
        );
    }
}

fn focus_file_list(view: &Entity<RepoWindow>, cx: &mut VisualTestContext) {
    view.update_in(cx, |view, window, cx| {
        view.set_active_pane(ActivePane::FileColumn);
        view.focus_handle(cx).focus(window, cx);
    });
}

#[gpui::test]
fn select_all_keeps_the_primary_file_and_space_marks_every_file(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo(cx);
    click(&view, cx, "feature.txt", Modifiers::default());
    focus_file_list(&view, cx);

    cx.simulate_keystrokes("secondary-a");
    assert_eq!(
        selection(&view, cx),
        ["README.md", "feature.txt", "wip1.txt", "wip2.txt"]
    );
    assert_eq!(primary_path(&view, cx).as_deref(), Some("feature.txt"));

    cx.simulate_keystrokes("space");
    settle_visual(cx);
    for path in ["README.md", "feature.txt", "wip1.txt", "wip2.txt"] {
        assert!(reviewed(&view, cx, path), "{path} marked with select all");
    }
}

#[gpui::test]
fn select_all_skips_files_under_collapsed_folders_and_leaves_text_fields_alone(
    cx: &mut TestAppContext,
) {
    let fixture = LinearFixture::build();
    fs::create_dir_all(fixture.path.join("src")).unwrap();
    for path in ["src/a.txt", "src/b.txt", "top.txt"] {
        fs::write(fixture.path.join(path), "new file\n").unwrap();
    }
    run_jj_in(&fixture.path, &["st"]);
    install_test_globals(cx);
    cx.update(|cx| jayjay_gpui::app::config::update(cx, |c| c.diff.tree_file_list = true));
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    click(&view, cx, "top.txt", Modifiers::default());
    focus_file_list(&view, cx);
    view.update_in(cx, |view, _, cx| view.toggle_dir("src".to_owned(), cx));

    cx.simulate_keystrokes("secondary-a");
    let selected = selection(&view, cx);
    assert!(selected.contains(&"top.txt".to_owned()), "{selected:?}");
    assert!(
        selected.iter().all(|path| !path.starts_with("src/")),
        "collapsed files stay out: {selected:?}"
    );

    view.update_in(cx, |view, _, cx| view.toggle_dir("src".to_owned(), cx));
    click(&view, cx, "top.txt", Modifiers::default());
    let toggle = cx
        .debug_bounds("toggle-file-filter")
        .expect("file filter button");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    let input = cx
        .debug_bounds("file-filter-input")
        .expect("file filter input");
    cx.simulate_click(input.center(), Modifiers::default());
    cx.simulate_keystrokes("secondary-a");
    assert_eq!(
        selection(&view, cx),
        ["top.txt"],
        "the filter field keeps its own select all"
    );
}

#[gpui::test]
fn a_folder_menu_toggles_the_review_marks_of_the_files_under_it(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    fs::create_dir_all(fixture.path.join("src/nested")).unwrap();
    for path in ["src/a.txt", "src/nested/b.txt", "top.txt"] {
        fs::write(fixture.path.join(path), "new file\n").unwrap();
    }
    run_jj_in(&fixture.path, &["st"]);
    install_test_globals(cx);
    cx.update(|cx| jayjay_gpui::app::config::update(cx, |c| c.diff.tree_file_list = true));
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    let run_folder_menu = |cx: &mut VisualTestContext, label: &str| {
        let items = view.read_with(cx, |view, cx| view.build_folder_context_menu("src", cx));
        assert_eq!(menu_labels(&items), [label]);
        let action = items[0].action.clone();
        view.update_in(cx, |view, _, cx| view.dispatch_context_action(action, cx));
        settle_visual(cx);
    };

    run_folder_menu(cx, "Mark 2 Files as Reviewed");
    assert!(reviewed(&view, cx, "src/a.txt"));
    assert!(reviewed(&view, cx, "src/nested/b.txt"));
    assert!(!reviewed(&view, cx, "top.txt"));

    mark_reviewed(&view, cx, "src/a.txt");
    run_folder_menu(cx, "Mark 2 Files as Reviewed");
    assert!(
        reviewed(&view, cx, "src/a.txt"),
        "a partly reviewed folder marks the rest"
    );

    run_folder_menu(cx, "Mark 2 Files as Unreviewed");
    assert!(!reviewed(&view, cx, "src/a.txt"));
    assert!(!reviewed(&view, cx, "src/nested/b.txt"));
}

#[gpui::test]
fn filtering_to_a_surviving_multi_selected_file_scrolls_it_into_view(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    fixture.add_tracked_working_copy_edits();
    for n in 0..28 {
        std::fs::write(
            fixture.path.join(format!("file{n:02}.txt")),
            format!("new {n}\n"),
        )
        .expect("write wide file");
    }
    std::fs::write(fixture.path.join("zzz.txt"), "zzz\n").expect("write zzz.txt");
    jj_test::run_jj_in(&fixture.path, &["st"]);

    let (view, cx) = crate::harness::open_fixture(&fixture, cx);
    cx.simulate_resize(size(px(1000.), px(520.)));
    settle_visual(cx);

    click(&view, cx, "file20.txt", Modifiers::default());
    click(&view, cx, "zzz.txt", shift());
    assert_eq!(primary_path(&view, cx).as_deref(), Some("zzz.txt"));

    let toggle = cx
        .debug_bounds("toggle-file-filter")
        .expect("file filter button");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    let input = cx
        .debug_bounds("file-filter-input")
        .expect("file filter input");
    cx.simulate_click(input.center(), Modifiers::default());
    cx.simulate_input("file");
    settle_visual(cx);

    assert_eq!(primary_path(&view, cx).as_deref(), Some("file20.txt"));
    let visible = view.read_with(cx, |view, cx| view.visible_file_paths(cx));
    assert_eq!(
        visible.iter().position(|path| path == "file20.txt"),
        Some(20),
        "filtered list: {visible:?}"
    );
    assert!(cx.debug_bounds("file-row-20").is_some());
}
