use crate::harness::*;
use gpui::TestAppContext;
use jayjay_core::Repo;
use jayjay_gpui::app::actions::NewBookmark;
use jayjay_gpui::repo::window::context_menu::ContextAction;
use jj_test::{LinearFixture, current_op_id, repo_with_remote, run_jj_in};

const MENU_LABEL: &str = "Resolve Divergent Change…";

fn letter_of(fixture: &LinearFixture, change_id: &str, subject: &str) -> char {
    let plan = Repo::open(&fixture.path)
        .unwrap()
        .converge_preview(change_id)
        .unwrap();
    let index = plan
        .versions
        .iter()
        .position(|version| version.description.trim() == subject)
        .unwrap();
    char::from(b'A' + index as u8)
}

#[gpui::test]
fn resolving_a_divergent_change_reloads_a_stale_plan_then_converges(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let base_op = current_op_id(&fixture.path);
    run_jj_in(&fixture.path, &["describe", "-m", "left"]);
    run_jj_in(
        &fixture.path,
        &["--at-op", &base_op, "describe", "-m", "right"],
    );
    run_jj_in(&fixture.path, &["status"]);
    let (view, cx) = open_focused(&fixture, cx);

    let left = change_with_subject(&view, cx, "left");
    assert!(left.is_divergent());
    let change_id = left.change_id.id.clone();
    let action = view.read_with(cx, |view, cx| {
        view.build_change_menu(&left, cx)
            .into_iter()
            .find(|item| item.label == MENU_LABEL)
            .expect("divergent rows offer the resolve entry")
            .action
    });
    view.update_in(cx, |view, _, cx| view.dispatch_context_action(action, cx));
    settle_visual(cx);
    assert!(cx.debug_bounds("converge-unresolved").is_some());
    assert!(cx.debug_bounds("converge-same-author").is_some());

    keys(cx, "alt-right");
    assert!(cx.debug_bounds("converge-ready").is_some());

    run_jj_in(
        &fixture.path,
        &["describe", "-r", &left.commit_id.id, "-m", "left again"],
    );
    click(cx, "converge-apply");
    assert!(cx.debug_bounds("converge-stale").is_some());
    assert!(cx.debug_bounds("converge-unresolved").is_some());

    let right = letter_of(&fixture, &change_id, "right");
    click(cx, selector(format!("converge-use-description-{right}")));
    click(cx, "converge-edit-description");
    cx.simulate_input("edited");
    settle_visual(cx);
    click(cx, "converge-card-contents");
    cx.simulate_input("ignored");
    settle_visual(cx);
    click(cx, "converge-apply");

    assert!(cx.debug_bounds("converge-sheet").is_none());
    let repo = Repo::open(&fixture.path).unwrap();
    let versions = repo.log(&format!("change_id({change_id})")).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].description.trim(), "right\nedited");
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert!(vm.error.is_none(), "{:?}", vm.error);
        assert_eq!(
            vm.selected_change().unwrap().commit_id.id,
            versions[0].commit_id.id
        );
    });
}

#[gpui::test]
fn converging_conflicting_contents_opens_the_merge_editor(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let path = &fixture.path;
    std::fs::write(path.join("settings.txt"), "base\n").unwrap();
    run_jj_in(path, &["describe", "-m", "Settings base"]);
    run_jj_in(path, &["new", "-m", "Tune settings"]);
    run_jj_in(path, &["new", "@-", "-m", "Remote settings"]);
    std::fs::write(path.join("settings.txt"), "remote\n").unwrap();
    run_jj_in(path, &["edit", "subject(\"Tune settings\")"]);
    let base_op = current_op_id(path);
    std::fs::write(path.join("settings.txt"), "local\n").unwrap();
    run_jj_in(path, &["status"]);
    run_jj_in(
        path,
        &[
            "--at-op",
            &base_op,
            "restore",
            "--from",
            "subject(\"Remote settings\")",
            "--into",
            "subject(\"Tune settings\")",
        ],
    );
    run_jj_in(path, &["status"]);
    let (view, cx) = open_focused(&fixture, cx);
    view.update_in(cx, |view, _, cx| {
        view.view_model()
            .update(cx, |vm, cx| vm.apply_revset("divergent()", cx))
    });
    settle_visual(cx);
    let tune = change_with_subject(&view, cx, "Tune settings");
    assert!(tune.is_divergent());
    let ix = view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        vm.graph
            .changes
            .iter()
            .position(|change| change.commit_id.id == tune.commit_id.id)
            .unwrap()
    });
    view.update_in(cx, |view, _, cx| view.select_change(ix, cx));
    settle_visual(cx);

    click(cx, "divergent-resolve");
    click(cx, "converge-apply-and-resolve");

    assert!(cx.debug_bounds("converge-sheet").is_none());
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert!(vm.error.is_none(), "{:?}", vm.error);
        assert_ne!(vm.revset(), "divergent()");
        assert!(!vm.selected_change().unwrap().is_divergent());
        assert_eq!(vm.selected_hunk().unwrap().path, "settings.txt");
        assert!(view.conflict_editor_active());
    });
}

#[gpui::test]
fn a_shortcut_cannot_replace_an_open_converge_sheet(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let base_op = current_op_id(&fixture.path);
    run_jj_in(&fixture.path, &["describe", "-m", "left"]);
    run_jj_in(
        &fixture.path,
        &["--at-op", &base_op, "describe", "-m", "right"],
    );
    run_jj_in(&fixture.path, &["status"]);
    let (view, cx) = open_focused(&fixture, cx);
    click(cx, "divergent-resolve");

    cx.dispatch_action(NewBookmark);
    settle_visual(cx);

    assert!(cx.debug_bounds("converge-sheet").is_some());
    view.read_with(cx, |view, _| assert!(!view.has_text_modal()));
}

#[gpui::test]
fn hidden_remote_predecessor_is_excluded_from_convergence_and_divergent_compare(
    cx: &mut TestAppContext,
) {
    let (_dir, path, _bare) = repo_with_remote("origin");
    run_jj_in(&path, &["describe", "-m", "pushed"]);
    run_jj_in(&path, &["bookmark", "create", "feature", "-r", "@"]);
    run_jj_in(&path, &["git", "push", "-b", "feature"]);
    let base_op = current_op_id(&path);
    run_jj_in(&path, &["describe", "-m", "left"]);
    run_jj_in(&path, &["--at-op", &base_op, "describe", "-m", "right"]);
    run_jj_in(&path, &["status"]);

    let (view, cx) = open_repo(path, cx);
    view.update(cx, |view, cx| {
        view.view_model().update(cx, |vm, cx| {
            vm.apply_revset("divergent() | feature@origin", cx)
        });
    });
    settle_visual(cx);

    let left = change_with_subject(&view, cx, "left");
    let right = change_with_subject(&view, cx, "right");
    let hidden = change_with_subject(&view, cx, "pushed");
    let (left_ix, hidden_ix) = view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        let pos = |commit_id: &str| {
            vm.graph
                .changes
                .iter()
                .position(|change| change.commit_id.id == commit_id)
                .unwrap()
        };
        (pos(&left.commit_id.id), pos(&hidden.commit_id.id))
    });

    view.update_in(cx, |view, _, cx| view.select_change(hidden_ix, cx));
    settle_visual(cx);
    assert!(cx.debug_bounds("divergent-bar").is_none());
    assert!(cx.debug_bounds("divergent-resolve").is_none());

    view.read_with(cx, |view, cx| {
        let menu = view.build_change_menu(&left, cx);
        assert!(menu.iter().any(|item| item.label == MENU_LABEL));
        let divergent_compare = menu
            .iter()
            .find(|item| item.label.as_ref() == "Compare Divergent Version")
            .expect("visible divergent row compares with its visible sibling");
        match &divergent_compare.action {
            ContextAction::ShowCompare(compare) => {
                assert_eq!(compare.from_rev, right.commit_id.id);
                assert_eq!(compare.to_rev, left.commit_id.id);
            }
            _ => panic!("expected ShowCompare for divergent sibling"),
        }
    });

    view.update_in(cx, |view, _, cx| view.select_change(left_ix, cx));
    settle_visual(cx);
    assert!(cx.debug_bounds("divergent-bar").is_some());
    assert!(cx.debug_bounds("divergent-resolve").is_some());

    let compare_action = view.read_with(cx, |view, cx| {
        let menu = view.build_change_menu(&hidden, cx);
        assert!(!menu.iter().any(|item| item.label == MENU_LABEL));
        assert!(!menu.iter().any(|item| {
            matches!(
                item.label.as_ref(),
                "Compare Divergent Version" | "Compare Divergent Versions"
            )
        }));
        let selected_compare = menu
            .iter()
            .find(|item| item.label.as_ref() == "Compare with Selected")
            .expect("hidden row preserves ordinary compare with selected");
        selected_compare.action.clone()
    });
    view.update_in(cx, |view, _, cx| {
        view.dispatch_context_action(compare_action, cx)
    });
    settle_visual(cx);
    view.read_with(cx, |view, cx| {
        let compare = view
            .view_model()
            .read(cx)
            .compare
            .as_ref()
            .expect("compare");
        assert_eq!(compare.from_rev, left.commit_id.id);
        assert_eq!(compare.to_rev, hidden.commit_id.id);
    });
}
