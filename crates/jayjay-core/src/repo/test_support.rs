use jj_test::init_jj_repo;
use tempfile::TempDir;

use super::Repo;

pub(super) fn open_test_repo() -> (TempDir, Repo) {
    let temp = init_jj_repo();
    let repo = Repo::open(&temp.path().join("repo")).expect("open test repo");
    (temp, repo)
}

#[track_caller]
pub(super) fn assert_current_change(repo: &Repo, description: &str) {
    let current = repo.log("@").expect("log @");
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].description.trim(), description);
    assert!(repo.log("divergent()").expect("log divergent").is_empty());
}
