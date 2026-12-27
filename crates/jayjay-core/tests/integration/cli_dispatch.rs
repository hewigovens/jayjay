use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use filetime::{FileTime, set_file_mtime};
use jayjay_core::{CliCommandOutcome, run_app_cli_command, workspaces_written_since};
use jj_test::{init_jj_repo, review_store_env, run_jj_in};
use serde_json::Value;

fn run(arguments: &[&str]) -> CliCommandOutcome {
    let arguments: Vec<String> = arguments.iter().map(|value| value.to_string()).collect();
    run_app_cli_command(&arguments, "0.0.0").expect("handled")
}

#[test]
fn review_diff_reads_the_recorded_file_in_both_layouts() {
    let temp = init_jj_repo();
    let root = temp.path().join("repo");
    let file = root.join("a file.rs");
    fs::write(&file, "fn old() {}\n").unwrap();
    run_jj_in(&root, &["commit", "-m", "base"]);
    fs::write(&file, "fn new() {}\n").unwrap();
    fs::write(root.join("b.csv"), "name,count\none,1\n").unwrap();
    run_jj_in(&root, &["status"]);
    fs::write(&file, "unsnapshotted\n").unwrap();
    let command = ["review", "diff", "--repo", root.to_str().unwrap()];
    let render = |args: &[&str]| {
        let outcome = run(&[command.as_slice(), args].concat());
        assert!(!outcome.is_error(), "{}", outcome.message);
        serde_json::from_str::<Value>(&outcome.message).unwrap()
    };
    let unified = render(&[]);
    assert_eq!(unified["file"], "a file.rs");
    assert_eq!(unified["rows"][0]["cells"][0]["style"], "removed");
    assert_eq!(unified["rows"][1]["cells"][0]["style"], "added");
    let list = render(&["--files"]);
    assert_eq!(list["head"], unified["head"]);
    assert_eq!(list["files"][0]["path"], unified["file"]);
    assert_eq!(list["files"][0]["status"], "Modified");
    assert_eq!(list["files"][0]["removed"], 1);
    assert_eq!(list["files"][1]["added"], 2);
    let second = render(&["--revision", list["head"].as_str().unwrap(), "--index", "1"]);
    assert_eq!(second["file"], list["files"][1]["path"]);
    assert_eq!(second["rows"][1]["cells"][0]["spans"][0]["text"], "one,1");
    let split = render(&["--split", "--index", "2"]);
    assert_eq!(split["head"], unified["head"]);
    let cells = split["rows"][0]["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 2);
    for (cell, expected) in cells.iter().zip(["fn old() {}", "fn new() {}"]) {
        let text: String = cell["spans"]
            .as_array()
            .unwrap()
            .iter()
            .map(|span| span["text"].as_str().unwrap())
            .collect();
        assert_eq!(text, expected);
    }
}

#[test]
fn review_round_trip_formats_outcomes_shared_by_both_shells() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let store_path = temp_dir.path().join("review_store.json");
    let _env = review_store_env(&store_path);

    fs::write(
        repo_path.join("hello.txt"),
        "hello from jayjay\nplease check this\n",
    )
    .expect("edit file");
    let repo = repo_path.to_str().expect("utf8 repo path");

    let added = run(&[
        "review",
        "add-note",
        "--repo",
        repo,
        "--file",
        "hello.txt",
        "--line",
        "2",
        "-m",
        "- check this edge",
    ]);
    assert!(!added.is_error(), "{}", added.message);
    assert!(
        added.message.starts_with("Added review note "),
        "{}",
        added.message
    );

    let notes = run(&["review", "notes", "--repo", repo, "--format", "json"]);
    assert_eq!(notes.exit_code, 0);
    let json: serde_json::Value = serde_json::from_str(&notes.message).expect("valid json");
    assert_eq!(json["notes"][0]["status"], "current");
    assert_eq!(json["notes"][0]["note"]["body"], "- check this edge");
    let note_id = json["notes"][0]["note"]["id"]
        .as_str()
        .expect("note id")
        .to_owned();

    let resolved = run(&["review", "resolve-note", "--repo", repo, &note_id]);
    assert_eq!(resolved.exit_code, 0);
    assert_eq!(
        resolved.message,
        format!("Resolved review note {note_id}\n")
    );

    let rejected = run(&[
        "review",
        "add-note",
        "--repo",
        repo,
        "--file",
        "hello.txt",
        "--line",
        "99",
        "-m",
        "nope",
    ]);
    assert_eq!(rejected.exit_code, 1);
    assert!(rejected.is_error());
    assert!(
        rejected.message.starts_with("error: "),
        "{}",
        rejected.message
    );
}

#[test]
fn import_reports_unsupported_urls_without_touching_the_repo() {
    let temp_dir = init_jj_repo();
    let repo = temp_dir.path().join("repo");
    let outcome = run(&[
        "import",
        "https://github.com/o/r/issues/1",
        "--repo",
        repo.to_str().expect("utf8 repo path"),
    ]);
    assert!(outcome.is_error());
    assert!(
        outcome
            .message
            .starts_with("error: Not a supported pull request URL."),
        "{}",
        outcome.message
    );
}

#[test]
fn workspace_prune_removes_landed_siblings_and_keeps_unsnapshotted_work() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["bookmark", "create", "-r", "@", "main"]);
    run_jj_in(
        &repo_path,
        &[
            "config",
            "set",
            "--repo",
            "revset-aliases.'trunk()'",
            "main",
        ],
    );
    run_jj_in(&repo_path, &["new", "main"]);
    let repo = repo_path.to_str().expect("utf8 repo path");
    for name in ["landed", "pending"] {
        let added = run(&["workspace", "add", name, "--repo", repo]);
        assert!(!added.is_error(), "{}", added.message);
    }
    let (landed, pending) = (
        temp_dir.path().join("landed"),
        temp_dir.path().join("pending"),
    );
    fs::write(pending.join("draft.txt"), "not snapshotted yet\n").expect("edit pending workspace");

    let pruned = run(&["workspace", "prune", "--all", "--repo", repo]);
    assert!(!pruned.is_error(), "{}", pruned.message);
    assert!(
        pruned.message.contains("Removed landed: ")
            && pruned
                .message
                .contains("Kept pending: 1 change(s) not in trunk()"),
        "{}",
        pruned.message
    );
    assert!(!landed.exists());
    assert!(pending.join("draft.txt").exists());

    let pending = pending.to_str().expect("utf8 pending path");
    let from_sibling = run(&["workspace", "prune", "--all", "--repo", pending]);
    assert!(!from_sibling.is_error(), "{}", from_sibling.message);
    let primary = run(&["workspace", "prune", "default", "--repo", pending]);
    assert!(
        primary.is_error() && primary.message.contains("holds the repository store"),
        "{}",
        primary.message
    );
    assert!(repo_path.join(".jj").exists());
}

#[test]
fn workspace_changed_reports_workspaces_written_since_without_snapshotting() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    fs::write(repo_path.join(".gitignore"), "ignored/\nbuild/\n*.log\n").expect("write gitignore");
    for dir in ["dir", "build"] {
        fs::create_dir(repo_path.join(dir)).expect("create dir");
    }
    for file in ["dir/gone.txt", "dir/keep.txt", "build/keep"] {
        fs::write(repo_path.join(file), "tracked\n").expect("write tracked file");
    }
    run_jj_in(
        &repo_path,
        &["file", "track", "--include-ignored", "root:build/keep"],
    );
    run_jj_in(&repo_path, &["commit", "-m", "base"]);
    let repo = repo_path.to_str().expect("utf8 repo path");
    let added = run(&["workspace", "add", "sib", "--repo", repo, "-r", "@-"]);
    assert!(!added.is_error(), "{}", added.message);

    let listed = run_jj_in(
        &repo_path,
        &[
            "--ignore-working-copy",
            "workspace",
            "list",
            "-T",
            r#"root ++ "\n""#,
        ],
    );
    let jj_roots: Vec<String> = String::from_utf8(listed.stdout)
        .expect("utf8 jj output")
        .lines()
        .map(str::to_owned)
        .collect();
    let [_, sib_jj_root] = jj_roots.as_slice() else {
        panic!("expected default and sib roots: {jj_roots:?}");
    };
    let op_heads = || {
        let mut heads: Vec<_> = fs::read_dir(repo_path.join(".jj/repo/op_heads/heads"))
            .expect("read op heads")
            .map(|entry| entry.expect("op head").file_name())
            .collect();
        heads.sort();
        heads
    };
    let heads_before = op_heads();

    let since = SystemTime::now() + Duration::from_secs(3600);
    let since_ms = since
        .duration_since(UNIX_EPOCH)
        .expect("after epoch")
        .as_millis()
        .to_string();
    let touch = |path: &Path, time: SystemTime| {
        set_file_mtime(path, FileTime::from_system_time(time)).expect("set mtime");
    };
    let changed = |repo: &str| {
        let outcome = run(&["workspace", "changed", "--since", &since_ms, "--repo", repo]);
        assert!(!outcome.is_error(), "{}", outcome.message);
        outcome
            .message
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let after = since + Duration::from_secs(1);
    let before = since - Duration::from_secs(1);

    fs::create_dir(repo_path.join("ignored")).expect("create ignored dir");
    fs::create_dir_all(repo_path.join("vendor/lib/.git")).expect("create nested repository");
    for noise in [
        "ignored/big.bin",
        "build.log",
        "build/cache",
        "vendor/lib/file.txt",
    ] {
        fs::write(repo_path.join(noise), "noise\n").expect("write unsnapshotted file");
        touch(&repo_path.join(noise), after);
    }
    fs::write(repo_path.join("old.txt"), "old\n").expect("write old file");
    touch(&repo_path.join("old.txt"), before);
    touch(&repo_path, after);
    assert_eq!(changed(repo), Vec::<String>::new());

    let sib_root = temp_dir.path().join("sib");
    fs::write(sib_root.join("new.txt"), "new\n").expect("write new file");
    touch(&sib_root.join("new.txt"), after);
    assert_eq!(changed(repo), std::slice::from_ref(sib_jj_root));
    assert_eq!(
        workspaces_written_since(&sib_root, since).unwrap(),
        [Path::new(sib_jj_root)]
    );

    let activity = run(&["review", "activity", "--since", &since_ms, "--repo", repo]);
    assert_eq!(activity.message.trim_end(), sib_jj_root);

    touch(&repo_path.join("build/keep"), after);
    assert_eq!(changed(repo), jj_roots);
    touch(&repo_path.join("build/keep"), before);

    fs::remove_file(repo_path.join("dir/gone.txt")).expect("delete tracked file");
    touch(&repo_path.join("dir"), after);
    assert_eq!(
        changed(sib_root.to_str().expect("utf8 sibling path")),
        jj_roots
    );

    assert_eq!(op_heads(), heads_before);

    let base_op = heads_before[0].to_str().expect("utf8 op id");
    for description in ["writer one", "writer two"] {
        let args = [
            "--ignore-working-copy",
            "--at-op",
            base_op,
            "describe",
            "-m",
            description,
        ];
        run_jj_in(&repo_path, &args);
    }
    let divergent = op_heads();
    assert_eq!(divergent.len(), 2);
    let outcome = run(&["workspace", "changed", "--since", &since_ms, "--repo", repo]);
    assert!(outcome.is_error(), "{}", outcome.message);
    assert_eq!(op_heads(), divergent);
}
