use std::fmt::Write as _;
use std::fs;

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
    size,
};
use jayjay_gpui::app::actions::{GoToDefinition, NewWorkspace};
use jayjay_gpui::app::config;
use jayjay_gpui::app::fs_watcher::FsEvent;
use jayjay_gpui::diff::SbsSide;
use jayjay_gpui::repo::RepoWindow;
use jayjay_gpui::repo::window::context_menu::ContextAction;
use jj_test::{LinearFixture, run_jj_in};

use crate::harness::{
    click, install_test_globals, keys, load_selected_change_files, select_file, selector,
    settle_visual,
};

/// A working copy whose `main.rs` calls functions defined in the diff, outside it, and in files a stack of diffs cannot show.
fn calls() -> LinearFixture {
    let fixture = LinearFixture::build();
    let write = |path: &str, text: &str| fs::write(fixture.path.join(path), text).unwrap();
    let numbered = |label: &str, count: usize| {
        (0..count).fold(String::new(), |mut text, line| {
            let _ = writeln!(text, "// {label} {line}");
            text
        })
    };
    let stable = numbered("stable", 80);
    write(
        "shared.rs",
        "pub fn shared_total(count: u32) -> u32 {\n    count * 2\n}\n",
    );
    write("main.rs", "removed_call();\nfn main() {}\n");
    write(
        "helper.rs",
        &format!("pub fn folded_helper() {{}}\n{stable}"),
    );
    write("before.rs", "pub fn renamed_helper() {}\n");
    run_jj_in(&fixture.path, &["commit", "-m", "baseline"]);
    write(
        "main.rs",
        "added_helper();\nshared_total(3);\nfolded_helper();\nrenamed_helper();\nlarge_helper();\nfn main() {}\n",
    );
    write(
        "helper.rs",
        &format!(
            "pub fn folded_helper() {{}}\n{stable}pub fn added_helper() {{}}\npub fn removed_call() {{}}\n"
        ),
    );
    fs::rename(
        fixture.path.join("before.rs"),
        fixture.path.join("renamed.rs"),
    )
    .unwrap();
    write(
        "table.rs",
        &format!("{}pub fn large_helper() {{}}\n", numbered("table", 3100)),
    );
    run_jj_in(&fixture.path, &["st"]);
    fixture
}

fn open(
    cx: &mut TestAppContext,
    stacked: bool,
) -> (LinearFixture, Entity<RepoWindow>, &mut VisualTestContext) {
    let fixture = calls();
    install_test_globals(cx);
    cx.update(|cx| {
        config::update(cx, |config| config.diff.show_all_file_diffs = stacked);
    });
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    cx.simulate_resize(size(px(1600.), px(900.)));
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    if !stacked {
        select_file(&view, "main.rs", cx);
        settle_visual(cx);
    }
    (fixture, view, cx)
}

/// A few characters into a row of the selected file's unified diff.
fn word(cx: &mut VisualTestContext, row: usize) -> Point<Pixels> {
    let bounds = cx
        .debug_bounds(selector(format!("diff-content-row-{row}")))
        .expect("diff row");
    point(bounds.origin.x + px(36.), bounds.center().y)
}

fn secondary(cx: &mut VisualTestContext) -> Modifiers {
    cx.update(|_, cx| Modifiers::secondary_key(cx))
}

fn follow(cx: &mut VisualTestContext, row: usize) {
    let position = word(cx, row);
    let modifiers = secondary(cx);
    cx.simulate_click(position, modifiers);
    settle_visual(cx);
}

/// Puts the caret in `name` where the selected file's unified diff first shows it, then runs the command.
fn jump(view: &Entity<RepoWindow>, cx: &mut VisualTestContext, name: &str) {
    view.update_in(cx, |view, _, cx| {
        let diff = view.view_model().read(cx).shown.diff().cloned().unwrap();
        let (ix, col) = diff
            .lines
            .iter()
            .enumerate()
            .find_map(|(ix, line)| Some((ix, line.text().find(name)?)))
            .unwrap();
        view.start_diff_selection(ix, col + 1, SbsSide::Unified, cx);
        view.go_to_definition(cx);
    });
    settle_visual(cx);
}

fn selected(view: &Entity<RepoWindow>, cx: &VisualTestContext) -> (String, String) {
    view.read_with(cx, |view, cx| {
        let path = view
            .view_model()
            .read(cx)
            .selected_hunk()
            .unwrap()
            .path
            .clone();
        (path, view.selected_diff_text(cx).unwrap_or_default())
    })
}

fn expect_selected(view: &Entity<RepoWindow>, cx: &VisualTestContext, path: &str, text: &str) {
    assert_eq!(selected(view, cx), (path.to_owned(), text.to_owned()));
}

#[gpui::test]
fn a_modified_click_jumps_to_the_definition_and_back(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, false);
    let position = word(cx, 1);
    cx.simulate_mouse_move(position, None, Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("diff-symbol-link").is_none());
    let modifiers = secondary(cx);
    cx.simulate_mouse_move(position, None, modifiers);
    settle_visual(cx);
    assert!(cx.debug_bounds("diff-symbol-link").is_some());

    follow(cx, 1);
    expect_selected(&view, cx, "helper.rs", "added_helper");
    click(cx, "symbol-back");
    settle_visual(cx);
    expect_selected(&view, cx, "main.rs", "added_helper");
    assert!(cx.debug_bounds("symbol-back").is_none());

    follow(cx, 3);
    expect_selected(&view, cx, "helper.rs", "folded_helper");
    assert!(
        cx.debug_bounds("diff-content-row-0").is_some(),
        "the unfolded definition is out of view"
    );
}

#[gpui::test]
fn a_rewritten_change_forgets_where_a_jump_started(cx: &mut TestAppContext) {
    let (fixture, view, cx) = open(cx, false);
    follow(cx, 1);
    assert!(cx.debug_bounds("symbol-back").is_some());

    fs::write(
        fixture.path.join("main.rs"),
        "fn main() {}\n\n\nadded_helper();\n",
    )
    .unwrap();
    view.update_in(cx, |view, _, cx| {
        view.handle_fs_event(FsEvent::WorkingCopy, cx)
    });
    settle_visual(cx);
    assert_eq!(selected(&view, cx).0, "helper.rs");
    assert!(cx.debug_bounds("symbol-back").is_none());
}

#[gpui::test]
fn a_definition_outside_the_diff_opens_the_panel(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, false);
    follow(cx, 2);
    assert!(cx.debug_bounds("symbol-row-shared.rs:1").is_some());
    assert!(cx.debug_bounds("symbol-preview-target").is_some());
    assert!(cx.debug_bounds("symbol-show-in-diff").is_none());

    keys(cx, "down");
    settle_visual(cx);
    assert!(cx.debug_bounds("symbol-show-in-diff").is_some());
    keys(cx, "enter");
    settle_visual(cx);
    assert!(cx.debug_bounds("symbol-panel").is_none());
    expect_selected(&view, cx, "main.rs", "shared_total");

    follow(cx, 2);
    keys(cx, "escape");
    settle_visual(cx);
    assert!(cx.debug_bounds("symbol-panel").is_none());
}

#[gpui::test]
fn an_older_change_opens_only_files_the_working_copy_left_alone_in_the_editor(
    cx: &mut TestAppContext,
) {
    let (_fixture, view, cx) = open(cx, false);
    let baseline = view.read_with(cx, |view, cx| {
        let changes = &view.view_model().read(cx).graph.changes;
        changes
            .iter()
            .position(|change| change.description.trim() == "baseline")
            .unwrap()
    });
    view.update_in(cx, |view, _, cx| view.select_change(baseline, cx));
    settle_visual(cx);

    for (path, name, opens) in [
        ("shared.rs", "shared_total", true),
        ("helper.rs", "folded_helper", false),
    ] {
        select_file(&view, path, cx);
        jump(&view, cx, name);
        assert!(cx.debug_bounds("symbol-preview-target").is_some());
        assert_eq!(cx.debug_bounds("symbol-open-in-editor").is_some(), opens);
        keys(cx, "escape");
        settle_visual(cx);
    }
}

#[gpui::test]
fn going_back_returns_to_a_removed_line(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, false);
    for side_by_side in [false, true] {
        cx.update(|_, cx| config::update(cx, |config| config.diff.side_by_side = side_by_side));
        settle_visual(cx);
        if side_by_side {
            view.update_in(cx, |view, _, cx| {
                view.start_diff_selection(0, 1, SbsSide::Old, cx);
                view.go_to_definition(cx);
            });
            settle_visual(cx);
        } else {
            jump(&view, cx, "removed_call");
        }
        expect_selected(&view, cx, "helper.rs", "removed_call");
        view.update_in(cx, |view, _, cx| assert!(view.go_back_from_definition(cx)));
        settle_visual(cx);
        expect_selected(&view, cx, "main.rs", "removed_call");
    }
}

#[gpui::test]
fn a_jump_in_the_stack_opens_what_it_cannot_show(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, true);
    let caller = cx.debug_bounds("stack-file-main.rs").unwrap();
    cx.simulate_click(caller.center(), Modifiers::default());
    settle_visual(cx);

    jump(&view, cx, "added_helper");
    expect_selected(&view, cx, "helper.rs", "added_helper");
    assert!(cx.debug_bounds("diff-stack").is_some());
    click(cx, "symbol-back");
    settle_visual(cx);
    expect_selected(&view, cx, "main.rs", "added_helper");

    jump(&view, cx, "large_helper");
    expect_selected(&view, cx, "table.rs", "large_helper");
    assert!(cx.debug_bounds("diff-stack").is_none());
    assert!(
        cx.debug_bounds("diff-content-row-3100").is_some(),
        "the definition is out of view"
    );
    click(cx, "symbol-back");
    settle_visual(cx);
    expect_selected(&view, cx, "main.rs", "large_helper");
    assert!(cx.debug_bounds("diff-stack").is_some());

    jump(&view, cx, "renamed_helper");
    assert!(cx.debug_bounds("symbol-row-renamed.rs:1").is_some());
    assert!(cx.debug_bounds("symbol-show-in-diff").is_none());
}

#[gpui::test]
fn the_context_menu_goes_to_the_definition_or_finds_the_word(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, false);
    let position = word(cx, 1);
    let right_click = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_down(position, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(position, MouseButton::Right, Modifiers::default());
        settle_visual(cx);
    };
    right_click(cx);
    click(cx, "context-menu-Find…");
    settle_visual(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.find_query_text(), Some("added_helper"));
        assert_eq!(view.find_match_count(), 1);
    });
    keys(cx, "escape");

    right_click(cx);
    click(cx, "context-menu-Go to Definition");
    settle_visual(cx);
    expect_selected(&view, cx, "helper.rs", "added_helper");
}

#[gpui::test]
fn the_command_needs_a_clicked_name(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, false);
    crate::harness::focus_view(&view, cx);
    cx.dispatch_action(GoToDefinition);
    settle_visual(cx);
    view.read_with(cx, |view, _| assert!(view.toast().is_some()));

    let position = word(cx, 1);
    cx.simulate_click(position, Modifiers::default());
    cx.dispatch_action(GoToDefinition);
    settle_visual(cx);
    expect_selected(&view, cx, "helper.rs", "added_helper");
}

#[gpui::test]
fn an_open_file_editor_keeps_its_text(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, false);
    let edit = |view: &Entity<RepoWindow>, cx: &mut VisualTestContext| {
        view.update_in(cx, |view, _, cx| {
            view.dispatch_context_action(ContextAction::EditFileAtLine(1), cx);
        });
    };
    let is_open = |view: &Entity<RepoWindow>, cx: &VisualTestContext| {
        view.read_with(cx, |view, _| view.file_editor_active())
    };

    let position = word(cx, 1);
    cx.simulate_click(position, Modifiers::default());
    edit(&view, cx);
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| view.go_to_definition(cx));
    settle_visual(cx);
    assert!(is_open(&view, cx), "a lookup closed the editor");
    keys(cx, "escape");
    settle_visual(cx);
    assert!(!is_open(&view, cx));

    follow(cx, 1);
    expect_selected(&view, cx, "helper.rs", "added_helper");
    edit(&view, cx);
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| assert!(!view.go_back_from_definition(cx)));
    settle_visual(cx);
    assert!(is_open(&view, cx), "going back closed the editor");
    keys(cx, "escape");
    click(cx, "symbol-back");
    settle_visual(cx);

    view.update_in(cx, |view, _, cx| view.go_to_definition(cx));
    edit(&view, cx);
    settle_visual(cx);
    assert!(is_open(&view, cx), "a finished lookup closed the editor");
    assert_eq!(selected(&view, cx).0, "main.rs");
}

#[gpui::test]
fn a_name_picked_before_the_layout_changed_is_the_one_looked_up(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, false);
    view.update_in(cx, |view, _, cx| {
        view.start_diff_selection(0, 1, SbsSide::Unified, cx);
    });
    cx.update(|_, cx| config::update(cx, |config| config.diff.side_by_side = true));
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| view.go_to_definition(cx));
    settle_visual(cx);
    expect_selected(&view, cx, "helper.rs", "removed_call");
}

#[gpui::test]
fn the_blank_space_beside_a_wrapped_line_names_nothing(cx: &mut TestAppContext) {
    let (fixture, view, cx) = open(cx, false);
    fs::write(
        fixture.path.join("main.rs"),
        format!("added_helper({});\nfn main() {{}}\n", "1 + ".repeat(200)),
    )
    .unwrap();
    cx.update(|_, cx| config::update(cx, |config| config.diff.side_by_side = true));
    view.update_in(cx, |view, _, cx| {
        view.handle_fs_event(FsEvent::WorkingCopy, cx)
    });
    settle_visual(cx);
    let first = cx.debug_bounds("sbs-old-content-0").expect("removed line");
    let modifiers = secondary(cx);
    let name = point(first.origin.x + px(36.), first.center().y);
    cx.simulate_mouse_move(name, None, modifiers);
    settle_visual(cx);
    assert!(cx.debug_bounds("diff-symbol-link").is_some());

    let below = point(name.x, name.y + first.size.height);
    cx.simulate_mouse_move(below, None, modifiers);
    settle_visual(cx);
    assert!(cx.debug_bounds("diff-symbol-link").is_none());
    cx.simulate_click(below, modifiers);
    settle_visual(cx);
    assert_eq!(selected(&view, cx).0, "main.rs");
}

#[gpui::test]
fn a_dialog_opened_during_the_lookup_cancels_the_jump(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open(cx, false);
    crate::harness::focus_view(&view, cx);
    let position = word(cx, 1);
    cx.simulate_click(position, Modifiers::default());
    view.update_in(cx, |view, window, cx| {
        view.go_to_definition(cx);
        window.dispatch_action(Box::new(NewWorkspace), cx);
    });
    settle_visual(cx);
    assert!(view.read_with(cx, |view, _| view.has_text_modal()));
    assert_eq!(selected(&view, cx).0, "main.rs");
}
