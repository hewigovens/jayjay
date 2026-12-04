use std::fs;
use std::path::Path;

use jayjay_core::Repo;
use jj_test::{find_change, init_jj_repo, run_jj_in};

fn rev(description: &str) -> String {
    format!("description(exact:\"{description}\n\")")
}

fn new_with_file(repo_path: &Path, parents: &[&str], description: &str) {
    let mut args = vec!["new", "-m", description];
    let parent_revs: Vec<String> = parents.iter().map(|parent| rev(parent)).collect();
    args.extend(parent_revs.iter().map(String::as_str));
    run_jj_in(repo_path, &args);
    fs::write(repo_path.join(format!("{description}.txt")), description).expect("write file");
}

/// `base` with branches `a`, `b`, `c`, a `megamerge` of `a` and `b` carrying its own file, and `wip` on top.
fn megamerge_repo() -> (tempfile::TempDir, Repo) {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    run_jj_in(&repo_path, &["describe", "-m", "base"]);
    for branch in ["a", "b", "c"] {
        new_with_file(&repo_path, &["base"], branch);
    }
    new_with_file(&repo_path, &["a", "b"], "megamerge");
    new_with_file(&repo_path, &[], "wip");
    let repo = Repo::open(&repo_path).expect("open repo");
    (temp_dir, repo)
}

fn parent_descriptions(repo: &Repo, description: &str) -> Vec<String> {
    find_change(repo, description)
        .parents
        .iter()
        .map(|parent| {
            repo.show(parent)
                .expect("show parent")
                .info
                .description
                .trim()
                .to_owned()
        })
        .collect()
}

#[test]
fn set_parents_adds_and_removes_megamerge_parents_and_carries_descendants() {
    let (_temp_dir, repo) = megamerge_repo();

    repo.set_parents(&rev("megamerge"), &[rev("a"), rev("b"), rev("c")])
        .expect("add c");
    assert_eq!(parent_descriptions(&repo, "megamerge"), ["a", "b", "c"]);
    assert_eq!(parent_descriptions(&repo, "wip"), ["megamerge"]);
    let merged = find_change(&repo, "megamerge").commit_id.id;
    assert_eq!(repo.file_content(&merged, "c.txt").expect("c.txt"), "c");
    assert_eq!(
        repo.file_content(&merged, "megamerge.txt")
            .expect("own file"),
        "megamerge"
    );

    let returned = repo
        .set_parents(&rev("megamerge"), &[rev("c"), rev("a")])
        .expect("drop b and reorder");
    let merge = find_change(&repo, "megamerge");
    assert_eq!(returned, merge.commit_id.id);
    assert_eq!(parent_descriptions(&repo, "megamerge"), ["c", "a"]);
    assert_eq!(
        repo.file_content(&returned, "b.txt").expect("b.txt"),
        "",
        "b's file left with b"
    );
    assert_eq!(parent_descriptions(&repo, "wip"), ["megamerge"]);
}

#[test]
fn set_parents_refuses_invalid_parents_without_recording_an_operation() {
    let (_temp_dir, repo) = megamerge_repo();
    let ops_before = repo.op_log().expect("op log").len();

    for (parents, refusal) in [
        (vec![], "at least one parent"),
        (vec![rev("a"), rev("a")], "distinct"),
        (vec![rev("a"), rev("wip")], "descendants"),
        (vec![rev("megamerge")], "descendants"),
    ] {
        let err = repo
            .set_parents(&rev("megamerge"), &parents)
            .expect_err(refusal);
        assert!(err.to_string().contains(refusal), "{err}");
    }
    let unchanged = find_change(&repo, "megamerge").commit_id.id;
    assert_eq!(
        repo.set_parents(&rev("megamerge"), &[rev("a"), rev("b")])
            .expect("same parents"),
        unchanged
    );
    assert_eq!(repo.op_log().expect("op log").len(), ops_before);
}
