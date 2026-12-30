use std::fs;
use std::path::Path;

use jayjay_core::{Repo, run_app_cli_command};
use jj_test::{init_jj_repo, run_jj_in};

fn symbol(root: &Path, name: &str) -> String {
    let arguments = [
        "symbol",
        name,
        "-r",
        "@-",
        "--from",
        "src/main.rs",
        "--repo",
        root.to_str().expect("utf8 repo path"),
    ];
    let outcome = run_app_cli_command(&arguments.map(str::to_owned), "0.0.0").expect("handled");
    assert!(!outcome.is_error(), "{}", outcome.message);
    outcome.message
}

#[test]
fn a_call_added_by_a_change_finds_its_definition_at_that_revision() {
    let temp_dir = init_jj_repo();
    let root = temp_dir.path().join("repo");
    let write = |path: &str, text: &str| {
        fs::create_dir_all(root.join(path).parent().expect("parent")).expect("create folder");
        fs::write(root.join(path), text).expect("write source");
    };
    run_jj_in(&root, &["new"]);
    write(
        "src/a.rs",
        "struct Cache;\nimpl Cache {\n    fn load() {}\n}\n",
    );
    write("src/main.rs", "fn main() {}\n");
    write("app/Load.swift", "func load() {}\n");
    run_jj_in(&root, &["new", "-m", "add call"]);
    write(
        "src/store.rs",
        "struct Store;\nimpl Store {\n    fn load() {}\n}\n",
    );
    write("src/main.rs", "fn main() {\n    Store::load();\n}\n");
    run_jj_in(&root, &["new"]);
    // Moves both lines, so an answer read from disk would be wrong for the reviewed change.
    write("src/store.rs", "\n\n\nstruct Store;\n");
    write("src/main.rs", "\n\nfn main() {}\n");

    assert_eq!(
        symbol(&root, "load"),
        "Definitions (2)\n\
         + src/store.rs:3: [function in Store] fn load() {}\n  \
         src/a.rs:3: [function in Cache] fn load() {}\n\
         References (1)\n\
         + src/main.rs:2: Store::load();\n"
    );
    assert!(
        symbol(&root, "Cache::load")
            .starts_with("Definitions (1)\n  src/a.rs:3: [function in Cache] fn load() {}\n")
    );

    let repo = Repo::open(&root).expect("open repo");
    let found = repo.find_symbol("@-", "load", None).expect("find symbol");
    let same_on_disk = |path: &str| {
        let found = found.definitions.iter().find(|found| found.path == path);
        found.expect("definition").is_in_working_copy
    };
    assert!(same_on_disk("src/a.rs"));
    assert!(!same_on_disk("src/store.rs"));
}
