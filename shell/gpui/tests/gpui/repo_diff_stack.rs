use crate::harness::{
    click, focus_view, install_test_globals, keys, load_selected_change_files, scroll_wheel,
    settle_visual,
};
use gpui::{Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, point, px};
use jayjay_core::diff::LineCount;
use jayjay_gpui::app::actions::ToggleIgnoreWhitespace;
use jayjay_gpui::app::{config, menus};
use jayjay_gpui::repo::RepoWindow;
use jj_test::LinearFixture;

/// Working copy with four files, every file's diff shown in one list.
fn open_stack(
    cx: &mut TestAppContext,
) -> (LinearFixture, Entity<RepoWindow>, &mut VisualTestContext) {
    open_stack_with(cx, |_| {})
}

fn open_stack_with(
    cx: &mut TestAppContext,
    edit: impl FnOnce(&LinearFixture),
) -> (LinearFixture, Entity<RepoWindow>, &mut VisualTestContext) {
    let fixture = LinearFixture::build();
    fixture.add_tracked_working_copy_edits();
    edit(&fixture);
    install_test_globals(cx);
    cx.update(|cx| config::update(cx, |config| config.diff.show_all_file_diffs = true));
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    (fixture, view, cx)
}

fn selected_path(view: &Entity<RepoWindow>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .selected_hunk()
            .map(|hunk| hunk.path.clone())
    })
}

#[cfg(feature = "jj-server")]
#[gpui::test]
#[ignore = "requires a live JJ Server workspace with a multi-file greeting change"]
fn server_fetches_other_diffs_when_the_stack_is_requested(cx: &mut TestAppContext) {
    let path = std::env::var_os("JAYJAY_TEST_SERVER_WORKSPACE").unwrap();
    install_test_globals(cx);
    cx.update(|cx| config::update(cx, |config| config.diff.show_all_file_diffs = false));
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(path.into(), cx));
    settle_visual(cx);
    let index = view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .position(|change| change.bookmarks.iter().any(|name| name == "greeting"))
            .unwrap()
    });
    view.update_in(cx, |view, _, cx| view.select_change(index, cx));
    settle_visual(cx);
    let count = view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        let count = vm.files.as_ref().unwrap().len();
        assert!(count > 1);
        assert_eq!(vm.diff_cache.loaded.len(), 1);
        count
    });
    click(cx, "show-all-files");
    settle_visual(cx);
    view.read_with(cx, |view, cx| {
        assert_eq!(view.view_model().read(cx).diff_cache.loaded.len(), count)
    });
}

#[gpui::test]
fn every_file_shows_until_one_is_picked_from_the_list(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack(cx);
    for path in ["README.md", "feature.txt", "wip1.txt", "wip2.txt"] {
        assert!(
            cx.debug_bounds(crate::harness::selector(format!("stack-file-{path}")))
                .is_some(),
            "{path} is missing from the stack"
        );
    }
    click(cx, "show-all-files");
    assert!(
        cx.debug_bounds("diff-stack").is_none(),
        "the toggle did not leave the stack"
    );
    click(cx, "show-all-files");
    assert!(cx.debug_bounds("diff-stack").is_some());

    click(cx, "file-row-1");
    assert!(
        cx.debug_bounds("diff-stack").is_none(),
        "picking a file did not show it alone"
    );

    click(cx, "show-all-files");
    assert!(cx.debug_bounds("diff-stack").is_some());

    click(cx, "file-row-1");
    focus_view(&view, cx);
    keys(cx, "escape");
    assert!(
        cx.debug_bounds("diff-stack").is_some(),
        "Escape did not return to every file"
    );
}

#[gpui::test]
fn a_click_in_a_stacked_file_selects_it_without_leaving_the_stack(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack(cx);
    assert_eq!(selected_path(&view, cx).as_deref(), Some("README.md"));

    let file = cx
        .debug_bounds("stack-file-wip1.txt")
        .expect("stacked file");
    cx.simulate_click(file.center(), Modifiers::default());
    settle_visual(cx);

    assert_eq!(selected_path(&view, cx).as_deref(), Some("wip1.txt"));
    assert!(cx.debug_bounds("diff-stack").is_some());
}

#[gpui::test]
fn stacked_files_fold_to_their_headers(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack(cx);
    let height = |cx: &mut VisualTestContext, path: &str| {
        cx.debug_bounds(crate::harness::selector(format!("stack-file-{path}")))
            .expect("stacked file")
            .size
            .height
    };
    let open = height(cx, "README.md");
    let other = height(cx, "feature.txt");

    let chevron = cx
        .debug_bounds("stack-file-chevron-README.md")
        .expect("chevron");
    let file = cx
        .debug_bounds(crate::harness::selector("stack-file-README.md".to_owned()))
        .expect("stacked file");
    assert_eq!(
        chevron.origin.x, file.origin.x,
        "the chevron's target stops short of the row's edge"
    );
    assert!(chevron.size.height >= px(24.));
    cx.simulate_click(
        chevron.origin + point(px(2.), chevron.size.height / 2.),
        Modifiers::default(),
    );
    settle_visual(cx);
    let folded = height(cx, "README.md");
    assert!(
        folded < open,
        "a click at the row's leading edge did not fold the file"
    );
    assert_eq!(height(cx, "feature.txt"), other);

    click(cx, "stack-expand-all");
    assert_eq!(height(cx, "README.md"), open);
    click(cx, "stack-collapse-all");
    for path in ["README.md", "feature.txt", "wip1.txt", "wip2.txt"] {
        assert_eq!(height(cx, path), folded, "{path} stayed open");
    }
    click(cx, "stack-expand-all");

    view.update_in(cx, |view, _, cx| {
        view.toggle_reviewed_for_selected_files(cx)
    });
    settle_visual(cx);
    assert_eq!(
        height(cx, "README.md"),
        folded,
        "a reviewed file stayed open"
    );
    click(cx, "stack-file-README.md");
    view.update_in(cx, |view, _, cx| {
        view.toggle_reviewed_for_selected_files(cx)
    });
    settle_visual(cx);
    assert_eq!(height(cx, "README.md"), open);
}

#[gpui::test]
fn scrolling_the_stack_builds_only_the_files_in_view(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) = open_stack_with(cx, |fixture| {
        let lines: String = (0..600).map(|line| format!("line {line}\n")).collect();
        std::fs::write(fixture.path.join("feature.txt"), lines).expect("write a long file");
    });
    assert!(cx.debug_bounds("stack-file-README.md").is_some());
    assert!(cx.debug_bounds("stack-file-wip2.txt").is_none());

    let stack = cx.debug_bounds("diff-stack").expect("stack");
    scroll_wheel(cx, stack.center(), px(-100_000.));
    settle_visual(cx);

    assert!(
        cx.debug_bounds("stack-file-README.md").is_none(),
        "a file scrolled far out of view was still built"
    );
    let last = cx.debug_bounds("stack-file-wip2.txt").expect("last file");
    assert!(last.bottom() <= stack.bottom() + px(1.));
}

#[gpui::test]
fn stacked_files_switch_to_side_by_side_together(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack_with(cx, |fixture| {
        std::fs::write(fixture.path.join("feature.txt"), "rewritten\n").expect("rewrite a file");
    });
    assert!(cx.debug_bounds("sbs-new-gutter-row-0").is_none());

    view.update(cx, |view, cx| view.toggle_view_mode(cx));
    settle_visual(cx);

    assert!(cx.debug_bounds("diff-stack").is_some());
    assert!(
        cx.debug_bounds("sbs-new-gutter-row-0").is_some(),
        "a stacked file with both sides did not turn side-by-side"
    );
}

#[gpui::test]
fn find_opens_its_bar_above_the_stack(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack(cx);

    view.update(cx, |view, cx| view.open_find(cx));
    settle_visual(cx);

    assert!(cx.debug_bounds("diff-stack").is_some());
    assert!(cx.debug_bounds("find-bar").is_some());
}

#[gpui::test]
fn a_diff_setting_change_reloads_every_stacked_file(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) = open_stack(cx);
    cx.update(|_, cx| menus::install(cx));
    assert!(cx.debug_bounds("stack-loading").is_none());

    cx.update(|_, cx| cx.dispatch_action(&ToggleIgnoreWhitespace));
    settle_visual(cx);

    assert!(
        cx.debug_bounds("stack-loading").is_none(),
        "a stacked file stayed on its loading placeholder"
    );
}

#[gpui::test]
fn a_reviewed_file_hidden_from_the_list_leaves_the_stack_showing(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack(cx);
    cx.update(|_, cx| config::update(cx, |config| config.diff.hide_reviewed_files = true));
    settle_visual(cx);

    view.update(cx, |view, cx| {
        let (change_id, path, identity) = {
            let vm = view.view_model().read(cx);
            let change = vm.selected_change().expect("selected working copy");
            let file = vm.selected_hunk().expect("selected file");
            (
                change.change_id.id.clone(),
                file.path.clone(),
                file.review_identity.clone(),
            )
        };
        view.toggle_reviewed(change_id, path, identity, cx);
    });
    settle_visual(cx);

    assert!(cx.debug_bounds("stack-file-README.md").is_none());
    assert!(
        cx.debug_bounds("diff-stack").is_some(),
        "hiding the reviewed file showed the next one alone"
    );
}

#[gpui::test]
fn marking_a_stacked_file_reviewed_moves_on_without_leaving_the_stack(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack(cx);

    view.update(cx, |view, cx| view.toggle_reviewed_for_selected_files(cx));
    settle_visual(cx);

    assert_ne!(selected_path(&view, cx).as_deref(), Some("README.md"));
    assert!(
        cx.debug_bounds("diff-stack").is_some(),
        "moving on to the next unreviewed file showed it alone"
    );
}

#[gpui::test]
fn taller_rows_keep_the_row_at_the_top_of_the_stack(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) = open_stack_with(cx, |fixture| {
        let lines: String = (0..600).map(|line| format!("line {line}\n")).collect();
        std::fs::write(fixture.path.join("feature.txt"), lines).expect("write a long file");
    });
    let stack = cx.debug_bounds("diff-stack").expect("stack");
    scroll_wheel(cx, stack.center(), px(-3000.));
    settle_visual(cx);
    let top_row = (0..600)
        .find(|row| {
            cx.debug_bounds(crate::harness::selector(format!("diff-content-row-{row}")))
                .is_some_and(|bounds| bounds.top() >= stack.top())
        })
        .expect("a row at the top of the stack");

    cx.update(|_, cx| config::update(cx, |config| config.code_line_spacing = 2.));
    settle_visual(cx);

    let row = cx
        .debug_bounds(crate::harness::selector(format!(
            "diff-content-row-{top_row}"
        )))
        .expect("the row that was at the top is still built");
    assert!((row.top() - stack.top()).abs() < px(60.));
}

#[gpui::test]
fn the_file_scrolled_into_keeps_its_header_at_the_top(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack_with(cx, |fixture| {
        let lines: String = (0..600).map(|line| format!("line {line}\n")).collect();
        std::fs::write(fixture.path.join("feature.txt"), lines).expect("write a long file");
    });
    assert!(cx.debug_bounds("stack-pinned-header").is_none());

    let stack = cx.debug_bounds("diff-stack").expect("stack");
    scroll_wheel(cx, stack.center(), px(-3000.));
    settle_visual(cx);

    let pinned = cx
        .debug_bounds("stack-pinned-header")
        .expect("pinned header");
    assert_eq!(pinned.top(), stack.top());
    cx.simulate_click(pinned.center(), Modifiers::default());
    settle_visual(cx);
    assert_eq!(selected_path(&view, cx).as_deref(), Some("feature.txt"));
}

#[gpui::test]
fn a_large_diff_folds_in_the_stack_and_opens_alone(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack_with(cx, |fixture| {
        let lines: String = (0..3200).map(|line| format!("line {line}\n")).collect();
        std::fs::write(fixture.path.join("feature.txt"), lines).expect("write a large file");
    });
    assert!(
        cx.debug_bounds("stack-file-wip2.txt").is_some(),
        "the folded file should leave room for the files after it"
    );

    click(cx, "stack-show-diff");
    assert!(cx.debug_bounds("diff-stack").is_none());
    assert_eq!(selected_path(&view, cx).as_deref(), Some("feature.txt"));
}

#[gpui::test]
fn find_in_a_folded_file_opens_it_alone(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack_with(cx, |fixture| {
        let lines: String = (0..3200).map(|line| format!("line {line}\n")).collect();
        std::fs::write(fixture.path.join("feature.txt"), lines).expect("write a large file");
    });
    click(cx, "stack-file-feature.txt");
    assert!(cx.debug_bounds("diff-stack").is_some());

    view.update_in(cx, |view, window, cx| {
        view.open_find(cx);
        view.focus_handle(cx).focus(window, cx);
    });
    cx.simulate_input("line 3000");
    settle_visual(cx);

    assert!(view.read_with(cx, |view, _| view.find_match_count()) > 0);
    assert!(
        cx.debug_bounds("diff-stack").is_none(),
        "a match in a folded file has no row to scroll to in the stack"
    );
}

#[gpui::test]
fn find_in_a_file_folded_by_hand_opens_it_alone(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack(cx);
    click(cx, "stack-file-chevron-README.md");

    view.update_in(cx, |view, window, cx| {
        view.open_find(cx);
        view.focus_handle(cx).focus(window, cx);
    });
    cx.simulate_input("e");
    settle_visual(cx);

    assert!(view.read_with(cx, |view, _| view.find_match_count()) > 0);
    assert!(cx.debug_bounds("diff-stack").is_none());
}

#[gpui::test]
fn folding_the_file_under_the_top_edge_keeps_its_header_there(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_stack_with(cx, |fixture| {
        let lines: String = (0..600).map(|line| format!("line {line}\n")).collect();
        for file in ["feature.txt", "wip1.txt"] {
            std::fs::write(fixture.path.join(file), &lines).expect("write a long file");
        }
    });
    let stack = cx.debug_bounds("diff-stack").expect("stack");
    scroll_wheel(cx, stack.center(), px(-3000.));
    settle_visual(cx);
    let pinned = cx
        .debug_bounds("stack-pinned-header")
        .expect("pinned header");
    cx.simulate_click(pinned.center(), Modifiers::default());
    settle_visual(cx);

    view.update_in(cx, |view, _, cx| {
        view.toggle_reviewed_for_selected_files(cx)
    });
    settle_visual(cx);

    let folded = cx
        .debug_bounds("stack-file-feature.txt")
        .expect("folded file");
    assert_eq!(folded.top(), stack.top());
}

#[gpui::test]
fn the_stack_scrolls_through_a_folded_file(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) = open_stack_with(cx, |fixture| {
        let lines: String = (0..600).map(|line| format!("line {line}\n")).collect();
        std::fs::write(fixture.path.join("feature.txt"), lines).expect("write a long file");
    });
    click(cx, "stack-file-chevron-README.md");
    let stack = cx.debug_bounds("diff-stack").expect("stack");

    scroll_wheel(cx, stack.center(), px(-20.));
    settle_visual(cx);

    let folded = cx
        .debug_bounds("stack-file-README.md")
        .expect("folded file");
    assert_eq!(folded.top(), stack.top() - px(20.));
}

#[gpui::test]
fn stacked_image_diff_keeps_its_preview_height(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) = open_stack_with(cx, |fixture| {
        let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/apple-touch-icon.png");
        std::fs::copy(icon, fixture.path.join("icon.png")).expect("copy image");
    });
    let pane = cx.debug_bounds("image-preview-pane").expect("image pane");
    let image = cx.debug_bounds("image-preview-image").expect("image");
    assert!(pane.size.height > px(180.), "{pane:?}");
    assert_eq!(
        image.size.height,
        px(180.),
        "the 180 pt icon should render at its natural size"
    );
}

#[gpui::test]
fn folding_the_file_at_the_end_brings_the_files_above_it_into_view(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) = open_stack_with(cx, |fixture| {
        let lines = |count: LineCount| -> String {
            (0..count.get())
                .map(|line| format!("line {line}\n"))
                .collect()
        };
        std::fs::write(fixture.path.join("feature.txt"), lines(LineCount::new(600)))
            .expect("write a long file");
        // Taller than what the stack builds past its edges, so the file above it is only built for where the view ends up.
        std::fs::write(fixture.path.join("wip1.txt"), lines(LineCount::new(24)))
            .expect("write a medium file");
        std::fs::write(fixture.path.join("wip2.txt"), lines(LineCount::new(600)))
            .expect("write a long file");
    });
    let stack = cx.debug_bounds("diff-stack").expect("stack");
    scroll_wheel(cx, stack.center(), px(-100_000.));
    settle_visual(cx);
    let pinned = cx
        .debug_bounds("stack-pinned-header")
        .expect("pinned header");
    assert_eq!(
        pinned.top(),
        stack.top(),
        "the last file lost its header at the end of the stack"
    );

    let chevron = cx
        .debug_bounds("stack-file-chevron-wip2.txt")
        .expect("chevron");
    cx.simulate_click(
        point(chevron.center().x, pinned.center().y),
        Modifiers::default(),
    );
    settle_visual(cx);

    let folded = cx.debug_bounds("stack-file-wip2.txt").expect("folded file");
    assert_eq!(folded.bottom(), stack.bottom());
    let above = cx
        .debug_bounds("stack-file-feature.txt")
        .expect("the file above the folded ones");
    assert!(
        above.top() <= stack.top() && above.bottom() > stack.top(),
        "folding at the end left a gap at the top of the stack"
    );
}
