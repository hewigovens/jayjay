use std::cell::RefCell;
use std::fs;
use std::rc::Rc;
use std::time::Duration;

use gpui::TestAppContext;
use jayjay_core::app_control::WindowState;
use jayjay_gpui::repo::RepoWindow;
use jj_test::{init_jj_repo, run_jj_in};

use crate::harness::{install_test_globals, settle};

fn navigate(
    cx: &mut TestAppContext,
    repo: Option<&str>,
    revset: Option<&str>,
    change: Option<&str>,
    file: Option<&str>,
) -> Result<WindowState, String> {
    let outcome = Rc::new(RefCell::new(None));
    let [repo, revset, change, file] =
        [repo, revset, change, file].map(|text| text.map(str::to_owned));
    cx.spawn({
        let outcome = outcome.clone();
        |mut cx| async move {
            let result = RepoWindow::navigate(repo, revset, change, file, &mut cx).await;
            *outcome.borrow_mut() = Some(result);
        }
    })
    .detach();
    for _ in 0..200 {
        settle(cx);
        if outcome.borrow().is_some() {
            break;
        }
        cx.executor().advance_clock(Duration::from_millis(20));
    }
    outcome.take().expect("the navigation finished")
}

fn shown_file(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        let view = RepoWindow::controlled(None, cx)?.upgrade()?;
        let vm = view.read(cx).view_model();
        let vm = vm.read(cx);
        let file = vm.files.as_ref()?.get(vm.selected_file_ix?)?;
        Some(file.path.clone())
    })
}

#[gpui::test]
fn navigation_opens_one_window_and_applies_the_revset_change_and_file(cx: &mut TestAppContext) {
    let temp = init_jj_repo();
    let repo = temp.path().join("repo");
    fs::write(repo.join("a.txt"), "one\n").unwrap();
    fs::write(repo.join("b.txt"), "two\n").unwrap();
    run_jj_in(&repo, &["describe", "-m", "two files"]);
    run_jj_in(&repo, &["new", "-m", "tip"]);
    let change_id = |revision: &str| {
        let log = run_jj_in(
            &repo,
            &["log", "-r", revision, "--no-graph", "-T", "change_id"],
        );
        String::from_utf8(log.stdout).unwrap()
    };
    let (parent, tip) = (change_id("@-"), change_id("@"));
    let path = repo.to_str().unwrap();
    install_test_globals(cx);

    let opened = navigate(cx, Some(path), Some("all()"), Some("@-"), Some("b.txt")).unwrap();
    assert_eq!(
        opened.path,
        dunce::canonicalize(&repo).unwrap().to_str().unwrap()
    );
    assert_eq!(opened.revset, "all()");
    assert_eq!(opened.selected_change_ids, [parent]);
    assert_eq!(shown_file(cx).as_deref(), Some("b.txt"));

    let front = navigate(cx, None, None, Some("@"), None).unwrap();
    let reopened = navigate(cx, Some(path), None, None, None).unwrap();
    assert_eq!(front.selected_change_ids, reopened.selected_change_ids);
    assert_eq!(reopened.selected_change_ids, [tip]);
    let windows = cx.update(|cx| cx.windows().len());
    assert_eq!(windows, 1);

    let missing_file = navigate(cx, None, None, Some("@-"), Some("missing.txt")).unwrap_err();
    assert!(
        missing_file.contains("missing.txt is not a file"),
        "{missing_file}"
    );
    let outside = navigate(cx, None, Some("@"), Some("@-"), None).unwrap_err();
    assert!(
        outside.contains("not shown by the current revset"),
        "{outside}"
    );
    navigate(cx, None, Some("(("), None, None).unwrap_err();
    let kept = navigate(cx, None, None, None, None).unwrap();
    assert_eq!(kept.revset, "@");
    let nowhere = navigate(cx, Some("/no/such/repository"), None, None, None).unwrap_err();
    assert!(nowhere.contains("Cannot open repository"), "{nowhere}");
}
