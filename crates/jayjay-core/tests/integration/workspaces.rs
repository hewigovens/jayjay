use jayjay_core::{Repo, WorkspaceInfo, workspace_root};
use jj_lib::ref_name::WorkspaceName;
use jj_lib::simple_workspace_store::SimpleWorkspaceStore;
use jj_lib::workspace_store::WorkspaceStore as _;
use jj_test::{git_stdout, init_jj_repo, run_git, run_jj_in};

fn workspace_names(repo: &Repo) -> Vec<String> {
    repo.workspace_list()
        .expect("workspace list")
        .into_iter()
        .map(|ws| ws.name)
        .collect()
}

fn workspace_row(repo: &Repo, name: &str) -> WorkspaceInfo {
    repo.workspace_list()
        .expect("workspace list")
        .into_iter()
        .find(|ws| ws.name == name)
        .unwrap_or_else(|| panic!("{name} row"))
}

fn canonical(path: &std::path::Path) -> std::path::PathBuf {
    dunce::canonicalize(path).expect("canonical path")
}

fn recreate_elsewhere(repo_path: &std::path::Path, name: &str, dest: &std::path::Path) {
    run_jj_in(repo_path, &["workspace", "forget", name]);
    run_jj_in(
        repo_path,
        &[
            "workspace",
            "add",
            "--name",
            name,
            dest.to_str().expect("utf8 dest"),
        ],
    );
}

fn current_op_id_ignoring_working_copy(repo_path: &std::path::Path) -> String {
    let output = run_jj_in(
        repo_path,
        &[
            "--ignore-working-copy",
            "op",
            "log",
            "--no-graph",
            "--limit",
            "1",
        ],
    );
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .expect("current operation id")
        .to_owned()
}

#[test]
fn workspace_root_from_a_subdirectory_is_the_nearest_workspace() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let nested = repo_path.join("vendor/nested");
    std::fs::create_dir_all(repo_path.join("vendor")).expect("create vendor");
    repo.workspace_add(nested.to_str().expect("utf8 dest"), "nested", "")
        .expect("workspace add");

    std::fs::create_dir_all(nested.join("src")).expect("create subdirectory");

    assert_eq!(
        workspace_root(&nested.join("src")),
        Some(canonical(&nested))
    );
}

#[test]
fn workspace_add_on_a_revision_follows_a_working_copy_rewritten_by_the_snapshot() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let parent = repo.show("@").expect("show working copy").info;
    std::fs::write(repo_path.join("work.txt"), "fresh edit\n").expect("write unsnapshotted edit");
    let dest = temp_dir.path().join("repo-feature");

    repo.workspace_add(
        dest.to_str().expect("utf8 dest"),
        "feature",
        &parent.commit_id.id,
    )
    .expect("workspace add on the stale working-copy commit id");

    let versions = repo
        .log("all()")
        .expect("log after workspace add")
        .into_iter()
        .filter(|change| change.change_id.id == parent.change_id.id)
        .count();
    assert_eq!(
        versions, 1,
        "the new workspace must not revive the pre-snapshot commit"
    );
    assert!(dest.join("work.txt").exists());
}

#[test]
fn workspace_forget_rejects_the_current_workspace() {
    let temp_dir = init_jj_repo();
    let repo = Repo::open(&temp_dir.path().join("repo")).expect("open repo");

    let error = repo
        .workspace_forget("default", None)
        .expect_err("the current workspace cannot be forgotten");
    assert!(error.to_string().contains("current workspace"), "{error}");
}

#[test]
fn workspace_forget_supports_legacy_repositories_without_saved_roots() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let dest = temp_dir.path().join("repo-feature");
    repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
        .expect("workspace add");
    SimpleWorkspaceStore::load(&repo_path.join(".jj/repo/workspace_store"))
        .expect("workspace store")
        .forget(&[WorkspaceName::new("feature")])
        .expect("remove saved root to simulate a legacy repository");

    let row = workspace_row(&repo, "feature");
    assert!(!row.is_path_resolved, "a legacy row has no root to act on");
    assert!(row.path.is_empty());
    assert!(row.pinnable_path.is_none());

    repo.workspace_forget("feature", Some(dest.to_str().expect("utf8 dest")))
        .expect("the live checkout still proves ownership");
    assert_eq!(workspace_names(&repo), ["default"]);
}

#[test]
fn workspace_list_does_not_snapshot_the_working_copy() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    run_jj_in(
        &repo_path,
        &["config", "set", "--repo", "snapshot.max-new-file-size", "1"],
    );
    let op_before = current_op_id_ignoring_working_copy(&repo_path);
    std::fs::write(repo_path.join("too-large-to-snapshot"), "xx").expect("write untracked file");

    let workspaces = repo
        .workspace_list()
        .expect("read-only workspace enumeration must not snapshot");
    let current = workspaces.iter().find(|ws| ws.is_current).expect("current");
    assert_eq!(
        canonical(std::path::Path::new(&current.path)),
        canonical(&repo_path)
    );
    assert_eq!(
        current_op_id_ignoring_working_copy(&repo_path),
        op_before,
        "workspace enumeration must not create a snapshot operation"
    );
}

#[test]
fn workspace_list_sees_a_workspace_added_by_another_process() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let dest = temp_dir.path().join("feature-ws");
    run_jj_in(
        &repo_path,
        &[
            "workspace",
            "add",
            "--name",
            "feature",
            dest.to_str().expect("utf8 dest"),
        ],
    );

    assert_eq!(workspace_names(&repo), ["default", "feature"]);
}

#[test]
fn workspace_list_orders_current_first_then_by_last_update_and_name() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    for (name, year) in [
        ("alpha", 2040),
        ("Tied-b", 2041),
        ("tied-a", 2041),
        ("zeta", 2042),
    ] {
        run_jj_in(
            &repo_path,
            &[
                "--config",
                &format!("debug.commit-timestamp='{year}-01-01T00:00:00Z'"),
                "workspace",
                "add",
                "--name",
                name,
                temp_dir.path().join(name).to_str().expect("utf8 dest"),
            ],
        );
    }

    let repo = Repo::open(&repo_path).expect("open repo");
    assert_eq!(
        workspace_names(&repo),
        ["default", "zeta", "tied-a", "Tied-b", "alpha"]
    );
}

#[test]
fn workspace_list_reports_sibling_working_copy_status() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let dest = temp_dir.path().join("feature-ws");
    repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
        .expect("add workspace");

    std::fs::write(dest.join("new-file"), "content\n").expect("write file in sibling");
    run_jj_in(&dest, &["describe", "-m", "sibling work\n\nbody"]);
    repo.refresh_working_copy()
        .expect("reload after sibling activity");

    let feature = workspace_row(&repo, "feature");
    assert!(!feature.is_current);
    assert!(feature.is_path_resolved);
    assert_eq!(
        feature.pinnable_path.as_deref(),
        dunce::canonicalize(&dest).unwrap().to_str()
    );
    assert_eq!(feature.description, "sibling work");
    assert_eq!(feature.files_changed, 1);
    assert!(!feature.has_conflict);
    assert!(feature.timestamp > 0);
    assert!(feature.change_id.short_len > 0);
    assert_eq!(std::path::PathBuf::from(&feature.path), canonical(&dest));
}

#[cfg(target_os = "linux")]
#[test]
fn workspace_list_does_not_offer_lossy_paths_for_pinning() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let dest = temp_dir.path().join("feature-ws");
    repo.workspace_add(dest.to_str().unwrap(), "feature", "")
        .expect("add workspace");
    let invalid = temp_dir
        .path()
        .join(OsString::from_vec(b"feature-\xff".to_vec()));
    std::fs::rename(&dest, &invalid).expect("move to non-UTF-8 root");
    let store = SimpleWorkspaceStore::load(&repo_path.join(".jj/repo/workspace_store")).unwrap();
    store.add(WorkspaceName::new("feature"), &invalid).unwrap();

    let row = workspace_row(&repo, "feature");
    assert!(row.is_path_resolved);
    assert!(row.path.contains('\u{fffd}'));
    assert!(row.pinnable_path.is_none());
}

#[test]
fn workspace_list_keeps_valid_rows_when_a_root_is_missing() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let dest = temp_dir.path().join("feature-ws");
    repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
        .expect("add workspace");
    std::fs::remove_dir_all(&dest).expect("remove workspace directory");

    let workspaces = repo.workspace_list().expect("list with a missing sibling");
    let current = workspaces
        .iter()
        .find(|ws| ws.is_current)
        .expect("current row");
    let feature = workspaces
        .iter()
        .find(|ws| ws.name == "feature")
        .expect("unresolved feature row");
    assert!(current.is_path_resolved);
    assert!(!feature.is_path_resolved);
    assert!(feature.pinnable_path.is_none());
    assert_eq!(
        std::path::PathBuf::from(&feature.path),
        canonical(temp_dir.path()).join("feature-ws")
    );

    let error = repo
        .workspace_forget("feature", Some(&feature.path))
        .expect_err("a missing root cannot be verified for deletion");
    assert!(error.to_string().contains("not a directory"), "{error}");
    repo.workspace_forget("feature", None)
        .expect("forget by name");
    assert_eq!(workspace_names(&repo), ["default"]);
}

#[test]
fn workspace_forget_with_root_rejects_a_checkout_that_is_not_that_workspace() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let first = temp_dir.path().join("feature-first");
    repo.workspace_add(first.to_str().expect("utf8 dest"), "feature", "")
        .expect("add workspace");
    let first_root = first.to_str().expect("utf8 root");

    let aside = temp_dir.path().join("feature-aside");
    std::fs::rename(&first, &aside).expect("move the checkout aside");
    std::fs::create_dir(&first).expect("unrelated directory at the root");
    let error = repo
        .workspace_forget("feature", Some(first_root))
        .expect_err("an unrelated directory is not the workspace");
    assert!(error.to_string().contains("not a jj workspace"), "{error}");

    std::fs::remove_dir(&first).expect("remove the impostor");
    std::fs::rename(&aside, &first).expect("restore the checkout");
    recreate_elsewhere(
        &repo_path,
        "feature",
        &temp_dir.path().join("feature-second"),
    );
    let error = repo
        .workspace_forget("feature", Some(first_root))
        .expect_err("the old checkout still calls itself feature");
    assert!(error.to_string().contains("moved"), "{error}");

    repo.refresh_working_copy().expect("reload");
    assert!(workspace_names(&repo).contains(&"feature".to_owned()));
}

#[test]
fn workspace_delete_refuses_another_repositorys_workspace_of_the_same_name() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let dest = temp_dir.path().join("feature-ws");
    repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
        .expect("add workspace");

    let other_dir = init_jj_repo();
    let other = Repo::open(&other_dir.path().join("repo")).expect("open other repo");
    let impostor = other_dir.path().join("feature-ws");
    other
        .workspace_add(impostor.to_str().expect("utf8 dest"), "feature", "")
        .expect("add other workspace");
    // Workspaces record their repo relatively; pin it so the moved checkout still belongs to the other repository.
    let other_store = canonical(&other_dir.path().join("repo/.jj/repo"));
    std::fs::write(
        impostor.join(".jj/repo"),
        other_store.to_str().expect("utf8 store"),
    )
    .expect("pin the other repo");
    std::fs::rename(&dest, temp_dir.path().join("feature-aside")).expect("move ours aside");
    std::fs::rename(&impostor, &dest).expect("put theirs in its place");

    let error = repo
        .workspace_forget_and_delete("feature", dest.to_str().expect("utf8 dest"))
        .expect_err("another repository's checkout is not ours to delete");
    assert!(error.to_string().contains("no longer belongs"), "{error}");
    assert!(dest.exists());
}

#[test]
fn workspace_forget_and_delete_preserves_unsnapshotted_edits() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let dest = temp_dir.path().join("feature-ws");
    repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
        .expect("add workspace");

    let change = workspace_row(&repo, "feature").change_id.id;
    std::fs::write(dest.join("pending.txt"), "pending edit").unwrap();

    let warning = repo
        .workspace_forget_and_delete("feature", dest.to_str().expect("utf8 dest"))
        .expect("forget and delete workspace");

    assert!(
        warning.is_none(),
        "unexpected deletion warning: {warning:?}"
    );
    assert!(!dest.exists(), "the verified checkout should be deleted");
    assert_eq!(
        repo.file_content(&change, "pending.txt").unwrap(),
        "pending edit"
    );
    assert_eq!(workspace_names(&repo), ["default"]);
}

#[test]
fn workspace_forget_and_delete_preserves_both_sides_of_a_stack() {
    for sibling_is_parent in [true, false] {
        let temp_dir = init_jj_repo();
        let repo_path = temp_dir.path().join("repo");
        let dest = temp_dir.path().join("feature-ws");
        let root = dest.to_str().unwrap();
        let repo = Repo::open(&repo_path).unwrap();
        repo.workspace_add(root, "feature", "@").unwrap();
        if sibling_is_parent {
            run_jj_in(&repo_path, &["new", "feature@"]);
        }
        let change = workspace_row(&repo, "feature").change_id.id;
        std::fs::write(dest.join("feature.txt"), "feature edit").unwrap();
        std::fs::write(repo_path.join("local.txt"), "local edit").unwrap();

        repo.workspace_forget_and_delete("feature", root).unwrap();
        repo.refresh_working_copy().unwrap();
        assert_eq!(
            repo.file_content(&change, "feature.txt").unwrap(),
            "feature edit"
        );
        assert_eq!(repo.file_content("@", "local.txt").unwrap(), "local edit");
        assert!(repo.log("divergent()").unwrap().is_empty());
        if sibling_is_parent {
            assert_eq!(
                std::fs::read_to_string(repo_path.join("feature.txt")).unwrap(),
                "feature edit"
            );
        } else {
            assert_eq!(
                repo.file_content(&change, "local.txt").unwrap(),
                "local edit"
            );
        }
    }
}

#[test]
fn workspace_forget_and_delete_keeps_files_skipped_by_snapshot() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).unwrap();
    let dest = temp_dir.path().join("feature-ws");
    let root = dest.to_str().unwrap();
    repo.workspace_add(root, "feature", "").unwrap();
    let config = run_jj_in(&dest, &["config", "path", "--workspace"]);
    std::fs::write(
        String::from_utf8(config.stdout).unwrap().trim(),
        format!(
            "[[--scope]]\n--when.workspaces = ['{}']\nsnapshot.max-new-file-size = 1\n",
            canonical(&dest).display()
        ),
    )
    .unwrap();
    let pending = dest.join("pending.txt");
    std::fs::write(&pending, "too large").unwrap();

    let error = repo
        .workspace_forget_and_delete("feature", root)
        .unwrap_err();
    assert!(error.to_string().contains("pending.txt"), "{error}");
    assert_eq!(std::fs::read_to_string(pending).unwrap(), "too large");
    assert!(workspace_row(&repo, "feature").is_path_resolved);
}

#[test]
fn sibling_workspace_working_copies_carry_their_name() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");

    let dest = temp_dir.path().join("feature-ws");
    repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
        .expect("add workspace");

    let entries = repo.log("all()").expect("log");
    let named: Vec<&jayjay_core::ChangeInfo> = entries
        .iter()
        .filter(|c| c.workspaces == ["feature"])
        .collect();
    assert_eq!(
        named.len(),
        1,
        "exactly one commit carries the sibling name"
    );
    assert!(
        !named[0].is_working_copy,
        "the sibling working copy is not this workspace's @"
    );
    assert!(
        entries
            .iter()
            .all(|c| !c.is_working_copy || c.workspaces.is_empty()),
        "this workspace's @ must not repeat its own name"
    );
}

#[test]
fn workspace_list_recounts_files_when_a_working_copy_moves() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = Repo::open(&repo_path).expect("open repo");
    let before = workspace_row(&repo, "default").files_changed;

    std::fs::write(repo_path.join("scratch.txt"), "scratch\n").expect("write scratch.txt");
    repo.refresh_working_copy().expect("snapshot working copy");

    assert_eq!(workspace_row(&repo, "default").files_changed, before + 1);
}

fn add_git_backed_workspace(repo_path: &std::path::Path, dest: &std::path::Path) {
    let dest_str = dest.to_str().expect("utf8 destination");
    run_jj_in(
        repo_path,
        &["workspace", "add", "--name", "feature", dest_str],
    );
    // jj before 0.46 leaves new workspaces uncolocated; attach the same Git bookkeeping explicitly.
    if !dest.join(".git").exists() {
        let staging = tempfile::tempdir_in(dest).expect("worktree staging directory");
        let output = run_jj_in(
            repo_path,
            &["log", "--no-graph", "-r", "@", "-T", "commit_id"],
        );
        let commit = String::from_utf8(output.stdout).expect("commit id");
        run_git(
            repo_path,
            &[
                "worktree",
                "add",
                "--detach",
                "--no-checkout",
                "--",
                staging.path().to_str().expect("utf8 staging path"),
                commit.trim(),
            ],
        );
        std::fs::rename(staging.path().join(".git"), dest.join(".git"))
            .expect("move Git link into checkout");
        run_git(repo_path, &["worktree", "repair", "--", dest_str]);
    }
}

#[test]
fn forgetting_git_backed_workspaces_releases_registration_and_preserves_requested_files() {
    const CHILD_REPO: &str = "JAYJAY_FORGET_TEST_REPO";
    const CHILD_DEST: &str = "JAYJAY_FORGET_TEST_DEST";
    const CHILD_DELETE: &str = "JAYJAY_FORGET_TEST_DELETE";
    if let Some(repo_path) = std::env::var_os(CHILD_REPO) {
        let repo = Repo::open(std::path::Path::new(&repo_path)).expect("open repo");
        let dest = std::env::var(CHILD_DEST).expect("workspace destination");
        if std::env::var_os(CHILD_DELETE).is_some() {
            let warning = repo
                .workspace_forget_and_delete("feature", &dest)
                .expect("forget and delete");
            assert!(warning.is_none(), "unexpected warning: {warning:?}");
        } else {
            repo.workspace_forget("feature", None)
                .expect("forget workspace");
        }
        return;
    }
    for delete in [false, true] {
        let temp_dir = init_jj_repo();
        let repo_path = temp_dir.path().join("repo");
        // The empty PATH isolates Git discovery and cannot run a developer's external signer.
        run_jj_in(
            &repo_path,
            &["config", "set", "--repo", "signing.behavior", "drop"],
        );
        let dest = temp_dir.path().join("feature-ws");
        add_git_backed_workspace(&repo_path, &dest);
        assert!(dest.join(".git").is_file(), "fixture should be Git-backed");
        let marker = dest.join("untracked.txt");
        std::fs::write(&marker, "keep me").expect("write untracked file");
        // Run with a Dock-like PATH in a child process so parallel tests keep their environment.
        let mut child = std::process::Command::new(std::env::current_exe().expect("test binary"));
        child
            .args([
                "--exact",
                "workspaces::forgetting_git_backed_workspaces_releases_registration_and_preserves_requested_files",
                "--nocapture",
            ])
            .env(CHILD_REPO, &repo_path)
            .env(CHILD_DEST, &dest)
            .env_remove(CHILD_DELETE);
        #[cfg(unix)]
        child.env("PATH", temp_dir.path().join("empty-path"));
        if delete {
            child.env(CHILD_DELETE, "1");
        }
        let output = child.output().expect("run isolated forget");
        assert!(
            output.status.success(),
            "isolated forget failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );

        assert_eq!(
            git_stdout(&repo_path, &["worktree", "list", "--porcelain"])
                .lines()
                .filter(|line| line.starts_with("worktree "))
                .count(),
            1,
            "forget releases the sibling Git registration",
        );
        if delete {
            assert!(!dest.exists());
        } else {
            assert_eq!(std::fs::read_to_string(&marker).unwrap(), "keep me");
            assert!(dest.join(".jj").exists(), "forget preserves the checkout");
            assert!(
                !dest.join(".git").exists(),
                "forget disconnects the Git worktree"
            );
            std::fs::remove_dir_all(&dest).expect("remove forgotten checkout");
        }
        add_git_backed_workspace(&repo_path, &dest);
        assert!(
            dest.join(".git").is_file(),
            "the path can host a new Git-backed workspace"
        );
    }
}

#[test]
fn forgetting_a_workspace_preserves_an_unrelated_gitlink() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let dest = temp_dir.path().join("feature-ws");
    add_git_backed_workspace(&repo_path, &dest);
    let other_dir = init_jj_repo();
    let other_git = other_dir.path().join("repo/.git");
    let gitlink = format!("gitdir: {}\n", other_git.display());
    std::fs::write(dest.join(".git"), &gitlink).expect("replace Git link");
    let repo = Repo::open(&repo_path).expect("open repo");

    repo.workspace_forget("feature", None)
        .expect("forget workspace");

    assert_eq!(std::fs::read_to_string(dest.join(".git")).unwrap(), gitlink);
    assert!(other_git.is_dir());
}
