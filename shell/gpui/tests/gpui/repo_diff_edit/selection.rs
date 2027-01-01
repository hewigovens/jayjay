use gpui::TestAppContext;
use jayjay_core::diff::{DiffSpanStyle, LinePosition, compute_file_diff};
use jayjay_core::diff_edit::DiffEditCheckbox;
use jayjay_gpui::repo::view_model::LoadedDiff;

use super::fixtures::*;
use super::harness::*;

#[gpui::test]
fn line_group_file_and_select_all_update_full_diff_selection(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_changed_repo(cx);
    let (path, changed) = view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        let (changed, _) = LinePosition::all()
            .zip(&vm.shown.diff().unwrap().lines)
            .find(|(_, line)| line.is_changed())
            .unwrap();
        (vm.selected_hunk().unwrap().path.clone(), changed)
    });
    enter_unselected(&view, cx);
    view.update_in(cx, |view, _, cx| {
        view.toggle_diff_edit_line(&path, changed, cx);
        assert_eq!(view.diff_edit_selected(&path).len(), 1);
        view.toggle_diff_edit_line(&path, changed, cx);
        assert!(view.diff_edit_selected(&path).is_empty());
        view.select_diff_edit_group(&path, changed, cx);
        assert!(!view.diff_edit_selected(&path).is_empty());
        view.toggle_diff_edit_line(&path, changed, cx);
        assert_eq!(view.diff_edit_file_state(&path), DiffEditCheckbox::Some);
        view.toggle_diff_edit_file(&path, cx);
        assert_eq!(view.diff_edit_file_state(&path), DiffEditCheckbox::All);
        view.toggle_diff_edit_file(&path, cx);
        assert_eq!(view.diff_edit_file_state(&path), DiffEditCheckbox::None);
        view.toggle_diff_edit_all(cx);
        assert_eq!(view.diff_edit_file_state(&path), DiffEditCheckbox::All);
    });
}

#[gpui::test]
fn collapsed_line_maps_to_full_diff_line(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_changed_repo(cx);
    let old = (1..=40)
        .map(|line| format!("line {line}\n"))
        .collect::<String>();
    let new = old.replace("line 20\n", "changed 20\n");
    let collapsed = std::sync::Arc::new(compute_file_diff("README.md", &old, &new, false));
    let (changed_line, _) = LinePosition::all()
        .zip(&collapsed.lines)
        .find(|(_, line)| line.style == DiffSpanStyle::Removed)
        .unwrap();
    view.update_in(cx, |view, _, cx| {
        view.view_model().update(cx, |vm, _| {
            let cache_key = vm
                .diff_cache
                .loaded
                .iter()
                .find(|(_, loaded)| loaded.diff.path == "README.md")
                .map(|(key, _)| key.clone())
                .expect("selected diff cache key");
            vm.shown.set_diff(Some(collapsed.clone()));
            vm.shown.old_content = Some(old.clone().into());
            vm.shown.new_content = Some(new.clone().into());
            vm.diff_cache.loaded.clear();
            vm.diff_cache.loaded.insert(
                cache_key,
                LoadedDiff {
                    diff: collapsed,
                    projection: None,
                    svg_preview: None,
                    markdown_preview: None,
                    old_content: Some(old.into()),
                    new_content: Some(new.into()),
                    supports_file_editor: true,
                    review: None,
                },
            );
        });
        view.enter_diff_edit(cx);
    });
    settle_visual(cx);
    view.update_in(cx, |view, _, cx| {
        view.toggle_diff_edit_line("README.md", changed_line, cx);
        let selected = view.diff_edit_selected("README.md");
        assert_eq!(selected.len(), 1);
        assert!(selected.first().copied().unwrap() > changed_line);
    });
}

#[gpui::test]
fn group_selection_is_idempotent(cx: &mut TestAppContext) {
    let fixture = separated_edits_fixture(false);
    let (view, cx) = open_fixture(&fixture, cx);
    select_file(&view, "edit.txt", cx);
    let collapsed_line = view.read_with(cx, |view, cx| {
        let diff = view.view_model().read(cx).shown.diff().unwrap();
        LinePosition::all()
            .zip(&diff.lines)
            .find(|(_, line)| line.style == DiffSpanStyle::Added && line.text() == "selected two")
            .map(|(position, _)| position)
            .unwrap()
    });
    view.update_in(cx, |view, _, cx| {
        view.enter_diff_edit(cx);
        view.select_diff_edit_group("edit.txt", collapsed_line, cx);
    });
    let first = view.read_with(cx, |view, _| view.diff_edit_selected("edit.txt"));
    view.update_in(cx, |view, _, cx| {
        view.select_diff_edit_group("edit.txt", collapsed_line, cx)
    });
    assert_eq!(
        view.read_with(cx, |view, _| view.diff_edit_selected("edit.txt")),
        first
    );
}
