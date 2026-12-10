use serde_json::{Value, json};

use crate::session::ReviewSession;

fn session(identity: &str, after: &str) -> ReviewSession {
    ReviewSession::parse(&json!({
        "schemaVersion": 1, "repositoryId": "repo", "changeId": "change", "title": "Review",
        "files": [{"path": "a.txt", "reviewIdentity": identity, "before": "foo\nbar\n", "after": after}]
    }).to_string()).unwrap()
}

#[test]
fn note_actions_preserve_display_mode_native_schema_and_scope() {
    let session = session("v1", "foo \nfoo\nbar\n");
    let initial = json!({"reviewed": {}, "notes": [], "future": {"preserve": true}}).to_string();
    let state = session.mutate(&json!({"kind": "addNote", "file": 0, "side": "new", "line": 2, "body": "Inspect duplicate", "ignoreWhitespace": true}).to_string(), &initial).unwrap();
    let stored: Value = serde_json::from_str(&state).unwrap();
    let id = stored["notes"][0]["id"].as_str().unwrap();
    let edited = session
        .mutate(
            &json!({"kind": "updateNote", "id": id, "body": "Edited note"}).to_string(),
            &state,
        )
        .unwrap();
    let edited: Value = serde_json::from_str(&edited).unwrap();
    assert_eq!(edited["notes"][0]["body"], "Edited note");
    for field in [
        "id",
        "path",
        "line",
        "side",
        "anchor_excerpt",
        "ignore_whitespace",
        "created_at_ms",
        "resolved",
    ] {
        assert_eq!(edited["notes"][0][field], stored["notes"][0][field]);
    }
    for action in [
        json!({"kind": "updateNote", "id": id, "body": "  "}),
        json!({"kind": "updateNote", "id": "outside-change", "body": "Edited"}),
    ] {
        assert!(session.mutate(&action.to_string(), &state).is_err());
    }
    assert_eq!(stored["future"]["preserve"], true);
    assert_eq!(stored["notes"][0]["ignore_whitespace"], true);
    assert_eq!(
        session.describe(&state).unwrap()["notes"][0]["status"],
        "current"
    );
    assert!(
        session
            .mutate(r#"{"kind":"resolveNote","id":"outside-change"}"#, &state)
            .is_err()
    );
    assert!(session.mutate(&json!({"kind": "addNote", "file": 0, "side": "new", "line": 2, "body": "wrong mode", "ignoreWhitespace": false}).to_string(), &initial).is_err());
}

#[test]
fn revised_content_invalidates_marks_and_notes_across_serialized_sessions() {
    let first = session("v1", "different\n");
    let marked = first
        .mutate(
            r#"{"kind":"setFiles","files":[0],"reviewed":true}"#,
            r#"{"reviewed":{},"notes":[]}"#,
        )
        .unwrap();
    assert_eq!(
        first
            .mutate(
                r#"{"kind":"setFiles","files":[0],"reviewed":true}"#,
                &marked
            )
            .unwrap(),
        marked
    );
    let noted = first.mutate(r#"{"kind":"addNote","file":0,"side":"new","line":1,"body":"Check","ignoreWhitespace":false}"#, &marked).unwrap();
    assert_eq!(
        first.describe(&noted).unwrap()["files"][0]["review"],
        "reviewed"
    );
    let revised = session("v2", "other\n").describe(&noted).unwrap();
    assert_eq!(revised["files"][0]["review"], "changed_since_review");
    assert_eq!(revised["notes"][0]["status"], "stale");
}

#[test]
fn overview_carries_the_author_avatar_source() {
    let bundle = |email: &str| {
        ReviewSession::parse(&json!({
            "schemaVersion": 1, "repositoryId": "repo", "changeId": "change", "title": "Review", "authorEmail": email,
            "files": [{"path": "a.txt", "reviewIdentity": "v1", "before": "a\n", "after": "b\n"}]
        }).to_string()).unwrap()
    };
    let overview = |email: &str| {
        bundle(email)
            .describe(r#"{"reviewed":{},"notes":[]}"#)
            .unwrap()["authorAvatar"]
            .clone()
    };
    assert_eq!(
        overview("49699333+dependabot[bot]@users.noreply.github.com"),
        json!({"kind": "gitHubBot", "value": "49699333"})
    );
    assert_eq!(overview(""), Value::Null);
}

#[test]
fn counts_use_the_catalog_plural_for_each_number() {
    let session = session("v1", "foo\nbaz\n");
    let empty = r#"{"reviewed":{},"notes":[]}"#;
    let counts = &session.describe(empty).unwrap()["counts"];
    assert_eq!(counts["files"], "1 file");
    assert_eq!(counts["filtered"], json!(["0 of 1 files", "1 of 1 files"]));
    let marked = session
        .mutate(r#"{"kind":"setFiles","files":[0],"reviewed":true}"#, empty)
        .unwrap();
    assert_eq!(
        session.describe(&marked).unwrap()["counts"]["reviewed"],
        "1/1 reviewed"
    );
}

#[test]
fn describes_each_file_with_its_seti_icon() {
    let described = session("v1", "x\n")
        .describe(r#"{"reviewed":{},"notes":[]}"#)
        .unwrap();
    let glyph = jayjay_primitives::seti::SetiGlyph::for_path("a.txt").0;
    assert_eq!(described["files"][0]["icon"]["glyph"], glyph.to_string());
}

#[test]
fn files_load_on_demand_and_keep_their_review_state() {
    let empty = r#"{"reviewed":{},"notes":[]}"#;
    let first = session("v1", "foo\nbaz\n");
    let state = first
        .mutate(r#"{"kind":"setFiles","files":[0],"reviewed":true}"#, empty)
        .unwrap();
    let state = first.mutate(r#"{"kind":"addNote","file":0,"side":"new","line":2,"body":"Check","ignoreWhitespace":false}"#, &state).unwrap();

    let lazy = |identity: &str| {
        ReviewSession::parse(&json!({
            "schemaVersion": 1, "repositoryId": "repo", "changeId": "change", "title": "Review",
            "files": [{"path": "a.txt", "reviewIdentity": identity, "kind": "removed", "added": 0, "removed": 2}]
        }).to_string()).unwrap()
    };
    let mut session = lazy("v1");
    let overview = session.describe(&state).unwrap();
    assert_eq!(overview["files"][0]["kind"], "removed");
    assert_eq!(overview["files"][0]["removed"], 2);
    assert_eq!(overview["files"][0]["review"], "reviewed");
    assert_eq!(overview["notes"][0]["status"], "current");
    assert_eq!(
        lazy("v2").describe(&state).unwrap()["notes"][0]["status"],
        "stale"
    );
    assert!(session.file_state(0, &state, false).is_err());
    assert!(
        session
            .mutate(
                r#"{"kind":"setFiles","files":[0],"reviewed":false}"#,
                &state
            )
            .is_err()
    );

    session.load(0, "foo\nbar\n", "foo\nbaz\n").unwrap();
    assert_eq!(
        session.describe(&state).unwrap()["notes"][0]["group_index"],
        0
    );
    assert!(session.file_state(0, &state, false).is_ok());
    assert!(session.load(0, "\0", "").is_err());
}

#[test]
fn notices_name_what_the_text_diff_leaves_out() {
    let session = ReviewSession::parse(
        &json!({
            "schemaVersion": 1, "repositoryId": "repo", "changeId": "change", "title": "Review",
            "files": [
                {"path": "logo.bin", "reviewIdentity": "1", "binary": true},
                {"path": "run.sh", "reviewIdentity": "2", "oldMode": "100644", "newMode": "100755"},
                {"path": "a.txt", "reviewIdentity": "3"},
                {"path": "new.txt", "oldPath": "old.txt", "reviewIdentity": "4", "before": "same\n", "after": "same\n"},
                {"path": "edited.txt", "oldPath": "was.txt", "reviewIdentity": "5", "before": "old\n", "after": "new\n"},
                {"path": "latin1.c", "oldPath": "old.c", "reviewIdentity": "6", "before": "", "after": "", "added": 5, "removed": 3},
                {"path": "bin/run", "oldPath": "run.sh", "reviewIdentity": "7", "before": "same\n", "after": "same\n", "oldMode": "100644", "newMode": "100755"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let files = &session.describe(r#"{"reviewed":{},"notes":[]}"#).unwrap()["files"];
    assert_eq!(files[0]["notice"], "Binary file not shown.");
    assert_eq!(
        files[1]["notice"],
        "File mode changed from 100644 to 100755."
    );
    assert_eq!(files[2]["notice"], Value::Null);
    assert_eq!(
        files[3]["notice"],
        "This file was renamed; its contents are identical."
    );
    assert_eq!(files[3]["sameContent"], true);
    assert_eq!(files[4]["notice"], Value::Null);
    assert_eq!(files[4]["sameContent"], false);
    assert_eq!(files[5]["notice"], Value::Null);
    assert_eq!(files[5]["sameContent"], false);
    assert_eq!(
        files[6]["notice"],
        "File mode changed from 100644 to 100755."
    );
    assert_eq!(files[6]["sameContent"], false);
}

#[test]
fn one_action_marks_several_files() {
    let file = |path: &str| json!({"path": path, "reviewIdentity": "v1", "before": "foo\n", "after": "bar\n"});
    let session = ReviewSession::parse(
        &json!({
            "schemaVersion": 1, "repositoryId": "repo", "changeId": "change", "title": "Review",
            "files": [file("src/a.txt"), file("src/b.txt"), file("top.txt")]
        })
        .to_string(),
    )
    .unwrap();
    let state = session
        .mutate(
            r#"{"kind":"setFiles","files":[0,1],"reviewed":true}"#,
            r#"{"reviewed":{},"notes":[]}"#,
        )
        .unwrap();
    let files = session.describe(&state).unwrap()["files"].clone();
    assert_eq!(files[0]["review"], "reviewed");
    assert_eq!(files[1]["review"], "reviewed");
    assert_eq!(files[2]["review"], "unreviewed");
}

#[test]
fn file_views_project_markdown_notebooks_tables_sarif_and_binary_plists() {
    let notebook = r##"{"metadata":{"language_info":{"name":"python"}},"cells":[{"cell_type":"markdown","source":["# Hi"]},{"cell_type":"code","source":["print(1)"]}]}"##;
    let sarif = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Scanner"}},"results":[{"ruleId":"R1","message":{"text":"Watch out"}}]}]}"#;
    let mut session = ReviewSession::parse(
        &json!({
            "schemaVersion": 1, "repositoryId": "repo", "changeId": "change", "title": "Review",
            "files": [
                {"path": "README.md", "reviewIdentity": "md", "before": "# Old\n", "after": "# New\n\nHello **world**\n"},
                {"path": "demo.ipynb", "reviewIdentity": "nb", "before": "", "after": notebook},
                {"path": "data.csv", "reviewIdentity": "csv", "before": "a,b\n1,2\n", "after": "a,b\n1,3\n"},
                {"path": "scan.sarif", "reviewIdentity": "sarif", "before": "", "after": sarif},
                {"path": "broken.ipynb", "reviewIdentity": "bad", "before": "{", "after": "{"},
                {"path": "Info.plist", "reviewIdentity": "plist", "binary": true, "kind": "added", "added": 0, "removed": 0}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let md_default = session.describe_file_view(0, "auto").unwrap();
    assert_eq!(md_default["view"], "source");
    assert_eq!(md_default["isMarkdown"], true);
    let md_rendered = session.describe_file_view(0, "rendered").unwrap();
    assert_eq!(md_rendered["view"], "rendered");
    assert!(
        md_rendered["html"]
            .as_str()
            .unwrap()
            .contains("<strong>world</strong>")
    );

    let nb_default = session.describe_file_view(1, "auto").unwrap();
    assert_eq!(nb_default["view"], "diff");
    assert_eq!(nb_default["path"], "demo.ipynb.md");
    assert!(nb_default["after"].as_str().unwrap().contains("```python"));
    assert_eq!(nb_default["projection"]["showsSourceToggle"], true);
    let nb_rendered = session.describe_file_view(1, "rendered").unwrap();
    assert_eq!(nb_rendered["view"], "rendered");
    let nb_html = nb_rendered["html"].as_str().unwrap();
    assert!(nb_html.contains("<h1") && nb_html.contains("Hi"), "{nb_html}");
    let nb_source = session.describe_file_view(1, "source").unwrap();
    assert_eq!(nb_source["view"], "source");
    assert_eq!(nb_source["path"], "demo.ipynb");

    let csv_default = session.describe_file_view(2, "auto").unwrap();
    assert_eq!(csv_default["view"], "source");
    let csv_rendered = session.describe_file_view(2, "rendered").unwrap();
    assert_eq!(csv_rendered["view"], "rendered");
    assert!(csv_rendered["html"].as_str().unwrap().contains("<table>"));

    let sarif_default = session.describe_file_view(3, "auto").unwrap();
    assert_eq!(sarif_default["view"], "rendered");
    assert!(sarif_default["html"].as_str().unwrap().contains("Scanner"));

    let broken = session.describe_file_view(4, "auto").unwrap();
    assert_eq!(broken["view"], "source");
    assert!(!broken["projection"]["diagnostics"].as_array().unwrap().is_empty());

    let mut bplist = Vec::new();
    let mut dict = plist::Dictionary::new();
    dict.insert("Name".into(), plist::Value::String("JayJay".into()));
    plist::to_writer_binary(&mut bplist, &plist::Value::Dictionary(dict)).unwrap();
    session.load_bytes(5, None, Some(&bplist)).unwrap();
    let plist_view = session.describe_file_view(5, "auto").unwrap();
    assert_eq!(plist_view["view"], "diff");
    assert_eq!(plist_view["path"], "Info.plist.xml");
    assert!(plist_view["after"].as_str().unwrap().contains("<string>JayJay</string>"));
    assert_eq!(plist_view["projection"]["opensAutomatically"], true);
    let overview = session.describe(r#"{"reviewed":{},"notes":[]}"#).unwrap();
    assert_eq!(overview["files"][5]["notice"], Value::Null);
    assert!(overview["files"][5]["added"].as_u64().unwrap() > 0);
}

#[test]
fn markdown_and_csv_rendered_views_scope_to_changes_and_collapse_unchanged() {
    let before_md = "# Title\n\nOne.\n\nTwo.\n\nThree.\n\nOld text.\n";
    let after_md = "# Title\n\nOne.\n\nTwo.\n\nThree.\n\nNew text.\n";
    let session = ReviewSession::parse(
        &json!({
            "schemaVersion": 1, "repositoryId": "repo", "changeId": "change", "title": "Diff preview",
            "files": [
                {"path": "guide.md", "reviewIdentity": "md", "before": before_md, "after": after_md},
                {"path": "removed.md", "reviewIdentity": "del", "before": "# Gone\n\nBody.\n", "after": ""}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let md = session.describe_file_view(0, "rendered").unwrap();
    let html = md["html"].as_str().unwrap();
    assert!(html.contains("md-diff-collapsed"), "{html}");
    assert!(html.contains("md-diff-removed"), "{html}");
    assert!(html.contains("md-diff-added"), "{html}");

    let removed = session.describe_file_view(1, "rendered").unwrap();
    assert_eq!(removed["view"], "rendered");
    let removed_html = removed["html"].as_str().unwrap();
    assert!(removed_html.contains("md-diff-removed"), "{removed_html}");
    assert!(removed_html.contains("Gone"), "{removed_html}");
}
