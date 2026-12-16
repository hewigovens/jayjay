use std::fs;

use gpui::{Modifiers, TestAppContext, px, size};
use jayjay_gpui::app::config;
use jayjay_gpui::repo::RepoWindow;
use jj_test::{LinearFixture, run_jj_in};

use crate::harness::{
    install_test_globals, load_selected_change_files, open_fixture, select_file, settle_visual,
};

/// A working copy that moves a long function above a short one in `moved.rs`.
fn moved_function() -> LinearFixture {
    let fixture = LinearFixture::build();
    let small = "fn small() {\n    x(1);\n}\n";
    let body: String = (0..80)
        .map(|i| format!("    let v{i} = compute({i});\n"))
        .collect();
    let big = format!("fn big() {{\n{body}}}\n");
    fs::write(fixture.path.join("moved.rs"), format!("{small}{big}")).unwrap();
    run_jj_in(&fixture.path, &["commit", "-m", "baseline"]);
    fs::write(fixture.path.join("moved.rs"), format!("{big}{small}")).unwrap();
    fs::write(fixture.path.join("a_first.txt"), "first\n").unwrap();
    run_jj_in(&fixture.path, &["st"]);
    fixture
}

#[gpui::test]
fn moved_block_labels_jump_to_the_other_copy(cx: &mut TestAppContext) {
    let fixture = moved_function();
    let (view, cx) = open_fixture(&fixture, cx);
    cx.simulate_resize(size(px(1600.), px(320.)));
    select_file(&view, "moved.rs", cx);
    settle_visual(cx);

    let label = cx
        .debug_bounds("moved-unified-0")
        .expect("jump label on the removed copy");
    let before = view.read_with(cx, |view, _| view.diff_scroll_offset_y());
    cx.simulate_click(label.center(), Modifiers::default());
    settle_visual(cx);
    let after = view.read_with(cx, |view, _| view.diff_scroll_offset_y());
    assert!(
        after < before,
        "diff did not scroll toward the added copy: {before:?} -> {after:?}"
    );
    assert!(cx.debug_bounds("moved-unified-0").is_none());
}

#[gpui::test]
fn a_label_in_a_stacked_file_scrolls_the_stack_to_the_other_copy(cx: &mut TestAppContext) {
    let fixture = moved_function();
    install_test_globals(cx);
    cx.update(|cx| config::update(cx, |config| config.diff.show_all_file_diffs = true));
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    cx.simulate_resize(size(px(1600.), px(320.)));
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(vm.selected_hunk().unwrap().path, "a_first.txt");
    });

    let label = cx
        .debug_bounds("moved-unified-0")
        .expect("jump label on the removed copy");
    cx.simulate_click(label.center(), Modifiers::default());
    settle_visual(cx);

    assert!(
        cx.debug_bounds("moved-unified-0").is_none(),
        "the stack did not scroll to the added copy"
    );
}

#[gpui::test]
fn the_syntax_aware_setting_updates_an_open_diff(cx: &mut TestAppContext) {
    let fixture = moved_function();
    let (view, cx) = open_fixture(&fixture, cx);
    select_file(&view, "moved.rs", cx);
    settle_visual(cx);
    for enabled in [true, false] {
        cx.update(|_, cx| config::update(cx, |config| config.diff.syntax_aware = enabled));
        settle_visual(cx);
        view.read_with(cx, |view, cx| {
            let diff = view.view_model().read(cx).shown.diff().cloned().unwrap();
            assert_eq!(diff.lines.iter().any(|line| line.reflowed), enabled);
        });
    }
}
