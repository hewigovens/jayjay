use std::fs;
use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use jayjay_core::{ReviewOutputFormat, review_notes_output, review_status_output, serve_review};
use jj_test::{add_two_group_edit, init_jj_repo, review_store_env, run_git, run_jj_in};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Client {
    requests: std::io::PipeWriter,
    responses: std::io::Lines<BufReader<std::io::PipeReader>>,
}

impl Client {
    fn start(root: &Path) -> Self {
        let (reader, requests) = std::io::pipe().unwrap();
        let (responses, writer) = std::io::pipe().unwrap();
        let root = root.to_owned();
        thread::spawn(move || serve_review(&root, BufReader::new(reader), writer).unwrap());
        Self {
            requests,
            responses: BufReader::new(responses).lines(),
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
        writeln!(self.requests, "{request}").unwrap();
        let line = self.responses.next().unwrap().unwrap();
        let mut response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], 7);
        match response["error"]["message"].as_str() {
            Some(message) => Err(message.to_owned()),
            None => Ok(response["result"].take()),
        }
    }

    fn mutate(&mut self, opened: &Value, action: Value) -> Result<Value, String> {
        self.call(
            "mutate",
            json!({"selection": selection(opened, 0), "action": action}),
        )
    }
}

fn selection(opened: &Value, file: usize) -> Value {
    json!({"session": opened["session"], "file": file})
}

fn repo() -> (TempDir, PathBuf, &'static str) {
    let temp = init_jj_repo();
    let root = temp.path().join("repo");
    let path = add_two_group_edit(&root);
    (temp, root, path)
}

#[test]
fn marks_and_notes_from_the_server_reach_the_shared_store() {
    let (temp, root, path) = repo();
    let _env = review_store_env(&temp.path().join("review_store.json"));
    let mut client = Client::start(&root);

    let opened = client.call("open", json!({})).unwrap();
    assert_eq!(opened["overview"]["files"][0]["path"], path);
    assert_eq!(opened["overview"]["files"][0]["added"], 2);
    assert_eq!(opened["groupStates"], json!(["unreviewed", "unreviewed"]));

    let rendered = client
        .call("render", json!({"selection": selection(&opened, 0)}))
        .unwrap();
    assert_eq!(rendered["diff"], opened["diff"]);
    assert!(rendered.get("overview").is_none());

    let group = json!({"kind": "setGroup", "file": 0, "group": 1, "reviewed": true, "ignoreWhitespace": false});
    let marked = client.mutate(&opened, group).unwrap();
    assert_eq!(marked["groupStates"], json!(["unreviewed", "reviewed"]));
    assert_eq!(marked["overview"]["files"][0]["review"], "partial");
    assert_eq!(client.call("outdated", Value::Null).unwrap(), false);

    let line = anchor_line(&opened);
    let note = json!({"kind": "addNote", "file": 0, "side": "new", "line": line, "body": "Why?", "ignoreWhitespace": false});
    let noted = client.mutate(&opened, note).unwrap();
    let id = noted["overview"]["notes"][0]["note"]["id"].clone();
    assert_eq!(noted["overview"]["notes"][0]["status"], "current");
    let edited = client
        .mutate(
            &opened,
            json!({"kind": "updateNote", "id": id, "body": "Because"}),
        )
        .unwrap();
    assert_eq!(edited["overview"]["notes"][0]["note"]["body"], "Because");
    assert!(
        client
            .mutate(
                &opened,
                json!({"kind": "updateNote", "id": "other", "body": "x"})
            )
            .is_err()
    );
    client
        .mutate(
            &opened,
            json!({"kind": "setFiles", "files": [0], "reviewed": true}),
        )
        .unwrap();

    let status = review_status_output(&root, "@", ReviewOutputFormat::Json).unwrap();
    let status: Value = serde_json::from_str(&status).unwrap();
    assert_eq!(status["files"][0]["status"], "reviewed");
    assert_eq!(status["files"][0]["source"], "user");
}

#[test]
fn a_rewritten_working_copy_is_reported_and_refuses_marks_until_reopened() {
    let (temp, root, path) = repo();
    let _env = review_store_env(&temp.path().join("review_store.json"));
    let mut client = Client::start(&root);
    let opened = client.call("open", json!({})).unwrap();
    let mark = json!({"kind": "setFiles", "files": [0], "reviewed": true});
    client.mutate(&opened, mark.clone()).unwrap();

    run_jj_in(&root, &["bookmark", "create", "unrelated", "-r", "@-"]);
    assert_eq!(client.call("outdated", Value::Null).unwrap(), false);

    fs::write(root.join("a-first.txt"), "new\n").unwrap();
    fs::write(root.join(path), "rewritten\n").unwrap();
    assert_eq!(client.call("outdated", Value::Null).unwrap(), false);
    assert_eq!(
        client.call("outdated", json!({"snapshot": true})).unwrap(),
        true
    );
    let error = client.mutate(&opened, mark.clone()).unwrap_err();
    assert!(error.contains("changed since inspection"), "{error}");

    let reopened = client
        .call("open", json!({"file": path, "snapshot": false}))
        .unwrap();
    let file = reopened["file"].as_u64().unwrap() as usize;
    assert_eq!(reopened["overview"]["files"][file]["path"], path);
    assert_eq!(
        reopened["overview"]["files"][file]["review"],
        "changed_since_review"
    );
    let error = client.mutate(&opened, mark).unwrap_err();
    assert!(error.contains("reload"), "{error}");
}

#[test]
fn source_note_on_csv_survives_reopening_and_marking() {
    let temp = init_jj_repo();
    let root = temp.path().join("repo");
    let _env = review_store_env(&temp.path().join("review_store.json"));
    run_jj_in(&root, &["new"]);
    fs::write(root.join("table.csv"), "name,count\none,1\n").unwrap();
    let mut client = Client::start(&root);
    let opened = client.call("open", json!({})).unwrap();
    assert_eq!(opened["preview"]["view"], "source");
    let action = json!({
        "kind": "addNote", "file": 0, "side": "new", "line": 2,
        "body": "Check count", "ignoreWhitespace": false
    });
    let noted = client.mutate(&opened, action).unwrap();
    let note = &noted["overview"]["notes"][0];
    assert_eq!(note["note"]["anchor_excerpt"], "one,1");
    assert_eq!(note["status"], "current");
    client
        .mutate(
            &opened,
            json!({"kind": "setFiles", "files": [0], "reviewed": true}),
        )
        .unwrap();
    let reopened = client.call("open", json!({})).unwrap();
    assert_eq!(reopened["overview"]["notes"][0]["status"], "current");
    assert_eq!(reopened["overview"]["files"][0]["review"], "reviewed");
    let notes = review_notes_output(&root, "@", ReviewOutputFormat::Json, false).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&notes).unwrap()["notes"][0]["status"],
        "current"
    );
}

#[test]
fn failed_projection_keeps_source_and_diagnostics() {
    let (temp, root, _) = repo();
    let _env = review_store_env(&temp.path().join("review_store.json"));
    fs::write(root.join("broken.sarif"), "{invalid\n").unwrap();
    let mut client = Client::start(&root);
    let opened = client
        .call("open", json!({"file": "broken.sarif"}))
        .unwrap();
    assert_eq!(opened["preview"]["view"], "source");
    assert!(
        !opened["preview"]["projection"]["diagnostics"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(!opened["diff"]["rows"].as_array().unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn executable_change_has_a_notice_without_text_edits() {
    let temp = init_jj_repo();
    let root = temp.path().join("repo");
    let _env = review_store_env(&temp.path().join("review_store.json"));
    run_jj_in(&root, &["new"]);
    fs::set_permissions(root.join("hello.txt"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut client = Client::start(&root);
    let opened = client.call("open", json!({})).unwrap();
    let file = &opened["overview"]["files"][0];
    assert_eq!(file["path"], "hello.txt");
    assert_eq!(
        file["notice"],
        jayjay_i18n::web::mode_changed("100644", "100755")
    );
}

#[test]
fn svg_image_returns_only_the_present_side() {
    let (temp, root, _) = repo();
    let _env = review_store_env(&temp.path().join("review_store.json"));
    let svg = "<svg><circle r='1'/></svg>\n";
    fs::write(root.join("icon.svg"), svg).unwrap();
    let mut client = Client::start(&root);
    let opened = client.call("open", json!({"file": "icon.svg"})).unwrap();
    let selected = selection(&opened, opened["file"].as_u64().unwrap() as usize);
    let mut image = |side: &str| {
        client
            .call("image", json!({"selection": selected, "side": side}))
            .unwrap()
    };
    assert_eq!(image("old"), Value::Null);
    assert_eq!(image("new"), BASE64_STANDARD.encode(svg));
}

#[test]
fn projected_and_binary_files_open_beside_text() {
    let (temp, root, _) = repo();
    let _env = review_store_env(&temp.path().join("review_store.json"));
    fs::write(root.join("blob.bin"), [0, 159, 146, 150]).unwrap();
    fs::write(root.join("table.csv"), "name,count\none,1\n").unwrap();
    let mut client = Client::start(&root);
    let opened = client.call("open", json!({})).unwrap();
    let files = opened["overview"]["files"].as_array().unwrap();
    assert_eq!(files.len(), 3);
    for (index, file) in files.iter().enumerate() {
        let rendered = client
            .call("render", json!({"selection": selection(&opened, index)}))
            .unwrap();
        let projected = !rendered["preview"]["projection"].is_null();
        assert_eq!(projected, file["path"] == "table.csv");
        assert!(projected || !rendered["diff"]["rows"].as_array().unwrap().is_empty());
        client
            .mutate(
                &opened,
                json!({"kind": "setFiles", "files": [index], "reviewed": true}),
            )
            .unwrap();
    }
    let last = client.call("open", json!({})).unwrap();
    for file in last["overview"]["files"].as_array().unwrap() {
        assert_eq!(file["review"], "reviewed", "{}", file["path"]);
    }
}

#[test]
fn another_change_in_the_stack_is_reviewed_under_its_own_id() {
    let (temp, root, path) = repo();
    let _env = review_store_env(&temp.path().join("review_store.json"));
    run_jj_in(&root, &["describe", "-m", "below"]);
    run_jj_in(&root, &["new", "-m", "on top"]);
    fs::write(root.join(path), "later\n").unwrap();
    let mut client = Client::start(&root);
    let top = client.call("open", json!({})).unwrap();
    assert_eq!(
        client.call("source", json!({"path": path})).unwrap(),
        Value::Null
    );

    let changes = client.call("changes", Value::Null).unwrap();
    let titles: Vec<_> = changes
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            (
                change["title"].as_str().unwrap(),
                change["workingCopy"].as_bool().unwrap(),
            )
        })
        .take(2)
        .collect();
    assert_eq!(titles, [("on top", true), ("below", false)]);
    let below = &changes[1]["changeId"];

    let opened = client.call("open", json!({"change": below})).unwrap();
    assert_eq!(opened["overview"]["changeId"], *below);
    let source = client.call("source", json!({"path": path})).unwrap();
    assert!(source.as_str().unwrap().lines().count() > 1);
    client
        .mutate(
            &opened,
            json!({"kind": "setFiles", "files": [0], "reviewed": true}),
        )
        .unwrap();
    let status = |revision| {
        let status = review_status_output(&root, revision, ReviewOutputFormat::Json).unwrap();
        serde_json::from_str::<Value>(&status).unwrap()["files"][0]["status"].clone()
    };
    assert_eq!(status("@-"), "reviewed");
    assert_eq!(status("@"), "unreviewed");

    run_jj_in(&root, &["describe", "-m", "still on top"]);
    assert_eq!(client.call("outdated", Value::Null).unwrap(), false);
    run_jj_in(&root, &["describe", "-r", "@-", "-m", "reworded"]);
    assert_eq!(client.call("outdated", Value::Null).unwrap(), true);
    let reopened = client.call("open", json!({"change": below})).unwrap();
    assert_eq!(reopened["overview"]["title"], "reworded");
    assert_eq!(reopened["overview"]["files"][0]["review"], "reviewed");
    assert_ne!(top["overview"]["changeId"], *below);
}

#[test]
fn a_polled_list_answers_only_after_an_operation() {
    let (_temp, root, _) = repo();
    let mut client = Client::start(&root);
    let mut poll = || client.call("changes", json!({"ifMoved": true})).unwrap();
    assert!(poll().is_array());
    assert_eq!(poll(), Value::Null);
    run_jj_in(&root, &["describe", "-m", "renamed"]);
    assert_eq!(poll()[0]["title"], "renamed");
    assert_eq!(poll(), Value::Null);
}

#[test]
fn a_change_that_is_gone_is_reported_once_and_again_after_an_undo() {
    let (temp, root, _) = repo();
    let _env = review_store_env(&temp.path().join("review_store.json"));
    run_jj_in(&root, &["new", "-m", "on top"]);
    let mut client = Client::start(&root);
    let below = client.call("changes", Value::Null).unwrap()[1]["changeId"].clone();
    client.call("open", json!({"change": below})).unwrap();

    run_jj_in(&root, &["abandon", "@-"]);
    assert_eq!(client.call("outdated", Value::Null).unwrap(), true);
    let error = client.call("open", json!({"change": below})).unwrap_err();
    assert!(error.contains("no longer exists"), "{error}");
    assert_eq!(client.call("outdated", Value::Null).unwrap(), false);

    run_jj_in(&root, &["undo"]);
    assert_eq!(client.call("outdated", Value::Null).unwrap(), true);
    client.call("open", json!({"change": below})).unwrap();
    assert_eq!(client.call("outdated", Value::Null).unwrap(), false);

    let duplicate = ["describe", "-r", "@-", "-m", "one side", "--at-op", "@-"];
    run_jj_in(&root, &["describe", "-r", "@-", "-m", "other side"]);
    run_jj_in(&root, &duplicate);
    run_jj_in(&root, &["log"]);
    let error = client.call("open", json!({"change": below})).unwrap_err();
    assert!(error.contains("divergent"), "{error}");
}

#[test]
fn a_git_only_folder_says_how_to_add_jj() {
    let temp = tempfile::tempdir().unwrap();
    run_git(temp.path(), &["init"]);
    let folder = temp.path().join("nested");
    fs::create_dir(&folder).unwrap();
    let mut client = Client::start(&folder);
    for method in ["open", "changes"] {
        let error = client.call(method, json!({})).unwrap_err();
        assert!(error.contains("jj git init --colocate"), "{error}");
    }
}

fn anchor_line(result: &Value) -> Value {
    result["diff"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row["cells"].as_array().unwrap())
        .find(|cell| cell["anchor"]["side"] == "new")
        .unwrap()["anchor"]["line"]
        .clone()
}
