use std::fs;
use std::path::PathBuf;

use jayjay_core::{Repo, workspace_root};

#[test]
#[ignore = "requires a live JJ Server fixture with greeting at least two commits above root"]
fn filtered_server_graph_links_visible_ancestor() {
    let path = PathBuf::from(std::env::var_os("JAYJAY_TEST_SERVER_WORKSPACE").unwrap());
    let repo = Repo::open(&path).unwrap();
    let graph = repo.log_graph("greeting | root()").unwrap();
    assert_eq!(graph.len(), 2);
    assert!(graph[1].change.is_root());
    assert!(
        graph[0]
            .edges
            .iter()
            .any(|e| e.edge_type == jayjay_core::EdgeType::Indirect
                && e.target == graph[1].change.commit_id.id)
    );
}

#[test]
fn unavailable_action_explains_read_only_workspace() {
    let fixture = jj_test::LinearFixture::build();
    let store = fixture.path.join(".jj/repo/store");
    fs::write(store.join("type"), "jj_server").unwrap();
    fs::write(
        store.join("config.toml"),
        "server_url = 'http://127.0.0.1:1'\nrepo_id = 'test'",
    )
    .unwrap();
    let repo = Repo::open(&fixture.path).unwrap();
    assert!(repo.is_read_only());
    assert!(repo.fix_unavailable_reason().is_some());
    let refusal = repo.describe("@", "rewrite").unwrap_err();
    assert!(
        refusal
            .to_string()
            .contains(&jayjay_i18n::repo::server_action_unavailable()),
        "{refusal}"
    );
}

#[test]
#[ignore = "requires a running JJ Server and a synthetic second workspace"]
fn browse_server_without_snapshotting() {
    let path = PathBuf::from(std::env::var_os("JAYJAY_TEST_SERVER_WORKSPACE").unwrap());
    assert!(workspace_root(&path).is_some());
    let repo = Repo::open(&path).unwrap();
    assert!(repo.is_read_only());
    let checkout = path.join(".jj/working_copy/checkout");
    let before = fs::read(&checkout).unwrap();
    let entries = repo.log_graph("all()").unwrap();
    let greeting = &entries
        .iter()
        .find(|e| e.change.description.contains("Greet the reader"))
        .unwrap()
        .change;
    assert!(greeting.bookmarks.iter().any(|name| name == "greeting"));
    assert!(entries.iter().any(|e| {
        e.edges
            .iter()
            .any(|edge| edge.target == greeting.commit_id.id)
    }));
    let rev = &greeting.commit_id.id;
    let detail = repo.show_summary(rev).unwrap();
    assert!(detail.diff.iter().any(|f| f.path == "greeting.txt"));
    let file = repo.show_file(rev, "greeting.txt").unwrap();
    assert_eq!(
        file.new.content.as_deref(),
        Some("Read-only browser fixture\n")
    );
    assert!(file.old.content.is_none());
    assert!(repo.run_jj_command("new").is_err());
    assert!(repo.describe(rev, "rewrite").is_err());
    assert!(repo.refresh_working_copy().is_err());
    assert_eq!(fs::read(checkout).unwrap(), before);
}

#[test]
#[ignore = "requires a JJ Server fixture with multiple operation heads"]
fn refuse_divergent_server_heads() {
    let path = PathBuf::from(std::env::var_os("JAYJAY_TEST_SERVER_WORKSPACE").unwrap());
    let error = Repo::open(&path).unwrap().log_graph("all()").unwrap_err();
    assert!(
        error.to_string().contains("divergent operation heads"),
        "{error}"
    );
}

#[test]
#[ignore = "requires the JJ Server fixture and JJ_CONFIG defining trunk() as greeting"]
fn server_trunk_uses_configured_bookmark() {
    let path = PathBuf::from(std::env::var_os("JAYJAY_TEST_SERVER_WORKSPACE").unwrap());
    let reader = Repo::open(&path).unwrap();
    let trunk = reader.log_graph("trunk()").unwrap();
    let bookmark = reader.log_graph("greeting").unwrap();
    assert_eq!(trunk.len(), 1);
    assert_eq!(
        trunk[0].change.commit_id.id,
        bookmark[0].change.commit_id.id
    );
    assert!(!trunk[0].change.is_root());
    assert!(reader.describe("@", "refused").is_err());
}
