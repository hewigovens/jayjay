use std::fs;
use std::io::Cursor;

use jayjay_core::serve_mcp;
use jj_test::{init_jj_repo, review_store_env, run_jj_in};
use serde_json::{Value, json};

fn call_mcp(requests: &[Value]) -> Vec<Value> {
    let mut input = String::new();
    for request in requests {
        input.push_str(&serde_json::to_string(request).expect("serialize request"));
        input.push('\n');
    }
    let mut output = Vec::new();
    serve_mcp(Cursor::new(input.as_bytes()), &mut output, "0.1.0").expect("serve mcp");
    String::from_utf8(output)
        .expect("utf8 output")
        .lines()
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect()
}

fn call_tool(name: &str, arguments: Value) -> (String, bool) {
    let responses = call_mcp(&[json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": name,
            "arguments": arguments,
        }
    })]);
    assert_eq!(responses.len(), 1);
    let result = &responses[0]["result"];
    let text = result["content"][0]["text"]
        .as_str()
        .expect("text content")
        .to_owned();
    let is_error = result["isError"].as_bool().expect("isError bool");
    (text, is_error)
}

#[test]
fn review_tools_round_trip_notes_and_marks_over_mcp() {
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

    let (status_text, is_error) = call_tool("review_status", json!({ "repo": repo }));
    assert!(!is_error, "{status_text}");
    let status: Value = serde_json::from_str(&status_text).expect("status json");
    let commit_id = status["commit_id"].as_str().expect("commit_id").to_owned();

    let (parent_text, is_error) =
        call_tool("review_status", json!({ "repo": repo, "revision": "@-" }));
    assert!(!is_error, "{parent_text}");
    let parent: Value = serde_json::from_str(&parent_text).expect("status json");
    assert_ne!(parent["change_id"], status["change_id"]);

    let (added_text, is_error) = call_tool(
        "review_add_note",
        json!({
            "repo": repo,
            "file": "hello.txt",
            "line": 2,
            "message": "check this edge",
        }),
    );
    assert!(!is_error, "{added_text}");

    let (notes_text, is_error) = call_tool("review_notes", json!({ "repo": repo }));
    assert!(!is_error, "{notes_text}");
    let notes: Value = serde_json::from_str(&notes_text).expect("notes json");
    assert_eq!(notes["notes"][0]["status"], "current");
    assert_eq!(notes["notes"][0]["note"]["body"], "check this edge");
    let note_id = notes["notes"][0]["note"]["id"]
        .as_str()
        .expect("note id")
        .to_owned();

    let (resolved_text, is_error) = call_tool(
        "review_resolve_note",
        json!({ "repo": repo, "id": note_id }),
    );
    assert!(!is_error, "{resolved_text}");

    let (stale_text, is_error) = call_tool(
        "review_mark",
        json!({
            "repo": repo,
            "file": "hello.txt",
            "expected_commit": "000000000000",
        }),
    );
    assert!(is_error, "expected stale commit error, got: {stale_text}");

    let (marked_text, is_error) = call_tool(
        "review_mark",
        json!({
            "repo": repo,
            "file": "hello.txt",
            "expected_commit": commit_id,
        }),
    );
    assert!(!is_error, "{marked_text}");

    let (unmarked_text, is_error) = call_tool(
        "review_unmark",
        json!({ "repo": repo, "file": "hello.txt" }),
    );
    assert!(!is_error, "{unmarked_text}");
}

#[test]
fn workspace_tools_list_add_and_prune_siblings_over_mcp() {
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
        let (text, is_error) = call_tool("workspace_add", json!({ "repo": repo, "name": name }));
        assert!(!is_error, "{text}");
    }

    let (list_text, is_error) = call_tool("workspace_list", json!({ "repo": repo }));
    assert!(!is_error, "{list_text}");
    let list: Value = serde_json::from_str(&list_text).expect("list json");
    let names: Vec<&str> = list["workspaces"]
        .as_array()
        .expect("workspaces array")
        .iter()
        .filter_map(|workspace| workspace["name"].as_str())
        .collect();
    assert!(names.contains(&"landed"));
    assert!(names.contains(&"pending"));

    fs::write(temp_dir.path().join("pending/work.txt"), "uncommitted").expect("write pending");
    fs::write(repo_path.join("local.txt"), "uncommitted").expect("write local");

    let operations = || {
        run_jj_in(
            &repo_path,
            &[
                "--ignore-working-copy",
                "op",
                "log",
                "-T",
                "id ++ \"\\n\"",
                "--no-graph",
            ],
        )
    };
    let before = operations();
    let (overview_text, is_error) = call_tool("overview", json!({ "repo": repo }));
    assert!(!is_error, "{overview_text}");
    let overview: Value = serde_json::from_str(&overview_text).expect("overview json");
    let lanes = overview["lanes"].as_array().expect("lanes array");
    let pending_lane = lanes
        .iter()
        .find(|lane| lane["workspaces"][0]["name"] == "pending")
        .expect("pending lane");
    assert_eq!(
        pending_lane["id"],
        pending_lane["changes"][0]["change_id"]["id"]
    );
    assert_eq!(pending_lane["base"]["kind"], "Trunk");
    assert_eq!(operations(), before, "overview must not snapshot");

    let (prune_text, is_error) = call_tool("workspace_prune", json!({ "repo": repo, "all": true }));
    assert!(!is_error, "{prune_text}");
    let prune: Value = serde_json::from_str(&prune_text).expect("prune json");
    let results = prune["results"].as_array().expect("results array");
    let landed = results
        .iter()
        .find(|entry| entry["name"] == "landed")
        .expect("landed result");
    let pending = results
        .iter()
        .find(|entry| entry["name"] == "pending")
        .expect("pending result");
    assert_eq!(landed["status"], "removed");
    assert_eq!(pending["status"], "kept_pending");
    assert!(!temp_dir.path().join("landed").exists());
    assert!(temp_dir.path().join("pending").exists());
}

#[test]
fn import_pull_request_reports_unsupported_urls_as_tool_errors() {
    let temp_dir = init_jj_repo();
    let repo_path = temp_dir.path().join("repo");
    let repo = repo_path.to_str().expect("utf8 repo path");

    let (text, is_error) = call_tool(
        "import_pull_request",
        json!({
            "repo": repo,
            "url": "https://github.com/o/r/issues/1",
        }),
    );
    assert!(is_error);
    assert!(
        text.starts_with("Not a supported pull request URL."),
        "{text}"
    );
}
