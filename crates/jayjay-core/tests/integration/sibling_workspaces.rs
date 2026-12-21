use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use jayjay_core::{JayError, RebaseMode, Repo};
use jj_test::{find_change, init_colocated, init_jj_repo, run_jj_in};
use tempfile::TempDir;

// Both fix (default@) and agent@ descend directly from shared.
struct Siblings {
    _temp_dir: TempDir,
    main: PathBuf,
    agent: PathBuf,
}

impl Siblings {
    fn new() -> Self {
        let temp_dir = init_jj_repo();
        let main = temp_dir.path().join("repo");
        run_jj_in(&main, &["new", "-m", "shared"]);
        fs::write(main.join("shared.txt"), "shared\n").expect("write shared.txt");
        let agent = temp_dir.path().join("agent");
        run_jj_in(
            &main,
            &[
                "workspace",
                "add",
                "--name",
                "agent",
                "-r",
                "subject(shared)",
                agent.to_str().expect("utf8 path"),
            ],
        );
        run_jj_in(&main, &["new", "subject(shared)", "-m", "fix"]);
        fs::write(main.join("fix.txt"), "fix\n").expect("write fix.txt");
        fs::write(agent.join("agent.txt"), "unsnapshotted agent edit\n").expect("write agent.txt");
        Self {
            _temp_dir: temp_dir,
            main,
            agent,
        }
    }

    fn main_repo(&self) -> Repo {
        Repo::open(&self.main).expect("open default workspace")
    }

    fn agent_repo(&self) -> Repo {
        Repo::open(&self.agent).expect("open agent workspace")
    }

    fn agent_state(&self) -> (BTreeMap<PathBuf, Vec<u8>>, Vec<u8>) {
        let files = fs::read_dir(&self.agent)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| !path.ends_with(".jj") && !path.ends_with(".git"))
            .map(|path| {
                let contents = fs::read(&path).unwrap();
                (path, contents)
            })
            .collect();
        let checkout = fs::read(self.agent.join(".jj/working_copy/checkout")).unwrap();
        (files, checkout)
    }
}

fn stale_workspaces(repo: &Repo) -> Vec<String> {
    repo.workspace_list()
        .expect("list workspaces")
        .into_iter()
        .filter(|workspace| workspace.is_stale)
        .map(|workspace| workspace.name)
        .collect()
}

#[test]
fn squashing_into_a_siblings_base_leaves_its_unsnapshotted_files_and_marks_it_stale() {
    let siblings = Siblings::new();
    let main = siblings.main_repo();
    let before = siblings.agent_state();
    assert!(stale_workspaces(&main).is_empty());

    main.squash("@", Some("subject(shared)"))
        .expect("squash fix into shared");

    assert_eq!(
        siblings.agent_state(),
        before,
        "the agent's files and checkout must not change"
    );
    assert_eq!(stale_workspaces(&main), ["agent"]);
}

#[test]
fn rewrites_and_operation_history_in_one_workspace_never_touch_a_siblings_files() {
    let siblings = Siblings::new();
    let main = siblings.main_repo();
    let before = siblings.agent_state();
    let check = |action: &str, result: Result<(), JayError>| {
        result.unwrap_or_else(|error| panic!("{action}: {error:?}"));
        assert_eq!(
            siblings.agent_state(),
            before,
            "{action} touched the agent workspace"
        );
    };

    let shared = find_change(&main, "shared").change_id.id;
    let initial_op = main.undo_state().operation_id;
    check(
        "describe shared",
        main.describe(&shared, "shared, described"),
    );
    assert!(
        stale_workspaces(&main).is_empty(),
        "describe preserves the tree"
    );
    check(
        "rebase shared",
        main.rebase(&shared, "root()", RebaseMode::Source).map(drop),
    );
    check("edit shared", main.edit(&shared));
    check(
        "undo edit",
        main.undo(&main.undo_state().operation_id).map(drop),
    );
    check(
        "redo edit",
        main.redo(&main.undo_state().operation_id).map(drop),
    );
    check(
        "squash into shared",
        main.squash("subject(fix)", Some(&shared)),
    );
    check(
        "undo squash",
        main.undo(&main.undo_state().operation_id).map(drop),
    );
    check("op restore", main.op_restore(&initial_op));
}

#[test]
fn a_rewrite_succeeds_when_a_sibling_is_missing_or_already_stale() {
    let siblings = Siblings::new();
    let main = siblings.main_repo();
    let shared = find_change(&main, "shared").change_id.id;
    main.squash("@", Some(&shared))
        .expect("first squash makes the agent stale");
    let before = siblings.agent_state();

    main.describe(&shared, "shared again")
        .expect("rewrite with a stale sibling");
    assert_eq!(siblings.agent_state(), before);

    fs::rename(&siblings.agent, siblings.agent.with_extension("moved")).expect("hide agent dir");
    main.new_change(&shared, "more")
        .expect("rewrite with a missing sibling");
    fs::write(main.path().join("more.txt"), "more\n").expect("write more.txt");
    main.squash("@", Some(&shared))
        .expect("squash with a missing sibling");
}

#[test]
fn passive_refresh_never_snapshots_or_checks_out_a_stale_sibling() {
    let siblings = Siblings::new();
    let main = siblings.main_repo();
    main.squash("@", Some("subject(shared)"))
        .expect("squash makes the agent stale");
    let before = siblings.agent_state();
    let agent = siblings.agent_repo();

    main.refresh_working_copy().expect("refresh main");
    main.snapshot_operation().expect("poll main");
    main.workspace_list().expect("list workspaces");
    let snapshot = main.overview_snapshot().unwrap();
    let lane = snapshot
        .overview
        .lanes
        .iter()
        .find(|lane| lane.workspaces.iter().any(|ws| ws.name == "agent"))
        .unwrap();
    assert!(
        lane.attention
            .first()
            .is_some_and(|message| message.contains("agent"))
    );
    agent.snapshot_operation().expect("poll the stale agent");
    agent.log("all()").expect("log in the stale agent");

    assert!(matches!(
        agent.refresh_working_copy(),
        Err(JayError::WorkingCopyStale)
    ));
    assert_eq!(siblings.agent_state(), before);
}

#[test]
fn update_workspace_keeps_a_stale_siblings_edits_in_a_visible_divergent_version() {
    let siblings = Siblings::new();
    siblings
        .main_repo()
        .squash("@", Some("subject(shared)"))
        .expect("squash makes the agent stale");
    let agent = siblings.agent_repo();

    agent
        .update_stale_workspace()
        .expect("update the stale agent workspace");

    assert!(
        siblings.agent.join("fix.txt").exists(),
        "the rewrite is checked out"
    );
    assert!(stale_workspaces(&siblings.main_repo()).is_empty());
    assert!(agent.log("@").unwrap()[0].is_divergent());
    assert!(agent.log_graph("@").unwrap()[0].change.is_divergent());
    let revset = agent
        .workspace_list()
        .unwrap()
        .into_iter()
        .find(|ws| ws.is_current)
        .and_then(|ws| ws.divergent_versions_revset)
        .expect("Show Versions target");
    let versions = agent.log(&revset).expect("list recovered versions");
    assert_eq!(versions.len(), 2);
    assert!(versions.iter().all(|change| change.is_divergent()));
    let edited = versions
        .iter()
        .find(|change| !change.is_working_copy)
        .expect("other version");
    assert!(!siblings.agent.join("agent.txt").exists());
    agent
        .restore_files("@", Some(&edited.commit_id.id), &["agent.txt".to_owned()])
        .expect("recover the edit into @");
    assert_eq!(
        fs::read_to_string(siblings.agent.join("agent.txt")).unwrap(),
        "unsnapshotted agent edit\n"
    );
}

#[test]
fn listing_ignores_an_unrelated_checkout_at_a_recorded_path() {
    let siblings = Siblings::new();
    let main = siblings.main_repo();
    fs::rename(&siblings.agent, siblings.agent.with_extension("moved")).unwrap();
    init_colocated(&siblings.agent);
    assert!(stale_workspaces(&main).is_empty());
}
