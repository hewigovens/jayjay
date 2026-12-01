use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

use super::*;
use crate::store::key;

#[test]
fn refresh_from_disk_keeps_state_when_file_deleted() {
    // An externally deleted store file must not turn the next mutation into a save of only that mutation; the in-memory state is the best recovery.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");
    let mut store = ReviewStore::load_from(path.clone());
    store.mark_reviewed("c1", "a.txt", "id-v1");
    std::fs::remove_file(&path).unwrap();

    store.refresh_from_disk();
    store.mark_reviewed("c1", "b.txt", "id-v1");

    let reloaded = ReviewStore::load_from(path);
    assert!(reloaded.is_reviewed("c1", "a.txt", "id-v1"));
    assert!(reloaded.is_reviewed("c1", "b.txt", "id-v1"));
}

#[test]
fn refresh_from_disk_prevents_clobbering_external_writes() {
    // A long-lived store (GPUI holds one for the process lifetime) must not rewrite the file from its stale snapshot after another process (CLI, SwiftUI shell) added a note or mark.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");

    let mut long_lived = ReviewStore::load_from(path.clone());
    long_lived.mark_reviewed("c1", "a.txt", "id-v1");

    let mut other_process = ReviewStore::load_from(path.clone());
    other_process.add_note(anchor(), "written by the CLI");

    long_lived.refresh_from_disk();
    long_lived.mark_reviewed("c1", "b.txt", "id-v1");

    let reloaded = ReviewStore::load_from(path);
    assert_eq!(reloaded.list_notes("c1", true).len(), 1);
    assert!(reloaded.is_reviewed("c1", "a.txt", "id-v1"));
    assert!(reloaded.is_reviewed("c1", "b.txt", "id-v1"));
}

#[test]
fn refresh_if_stale_picks_up_external_writes_and_skips_when_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");

    let mut long_lived = ReviewStore::load_from(path.clone());
    long_lived.mark_reviewed("c1", "a.txt", "id-v1");

    long_lived.refresh_if_stale();
    assert!(long_lived.is_reviewed("c1", "a.txt", "id-v1"));

    let mut other_process = ReviewStore::load_from(path.clone());
    other_process.mark_reviewed("c1", "b.txt", "id-v1");

    long_lived.refresh_if_stale();
    assert!(long_lived.is_reviewed("c1", "b.txt", "id-v1"));
    assert!(long_lived.is_reviewed("c1", "a.txt", "id-v1"));
}

#[test]
fn refresh_if_stale_detects_same_length_rewrite_within_one_timestamp_tick() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");
    let mut writer = ReviewStore::load_from(path.clone());
    writer.mark_reviewed("c1", "a.txt", "id-v1");
    // A future mtime never settles, standing in for a stamp read in the same tick as the write.
    let tick = SystemTime::now() + Duration::from_secs(3600);
    let pin_mtime = || {
        let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(tick).unwrap();
    };
    pin_mtime();
    let mut reader = ReviewStore::load_from(path.clone());

    let rewritten = std::fs::read_to_string(&path)
        .unwrap()
        .replace("a.txt", "b.txt");
    std::fs::write(&path, rewritten).unwrap();
    pin_mtime();

    reader.refresh_if_stale();
    assert!(reader.is_reviewed("c1", "b.txt", "id-v1"));
    assert!(!reader.is_reviewed("c1", "a.txt", "id-v1"));
}

#[test]
fn write_to_persists_atomically_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("review_store.json");

    let mut store = make_store();
    store.mark_reviewed("c1", "a.txt", "id-v1");
    store.write_to(&path).unwrap();

    let stray_temp = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| entry.file_name().to_string_lossy().contains("tmp"));
    assert!(!stray_temp);

    let text = std::fs::read_to_string(&path).unwrap();
    let state: StoredReviews = serde_json::from_str(&text).unwrap();
    let reloaded = ReviewStore::from_state(state);
    assert!(reloaded.is_reviewed("c1", "a.txt", "id-v1"));
}

#[test]
fn write_to_replaces_existing_file_without_clobbering_notes_or_extra_keys() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");
    let json = r#"{"reviewed":{},"notes":[{"id":"n1","change_id":"c1","path":"a.txt","identity":"id","side":"new","line":1,"anchor_excerpt":"x","body":"check","created_at_ms":1,"updated_at_ms":1}],"future":true}"#;
    std::fs::write(&path, json).unwrap();

    let state = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut store = ReviewStore::from_state(state);
    store.mark_reviewed("c1", "b.txt", "id-v1");
    store.write_to(&path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let state: StoredReviews = serde_json::from_str(&text).unwrap();
    assert_eq!(state.reviewed.len(), 1);
    assert_eq!(state.notes.len(), 1);
    assert_eq!(state.extra["future"], true);
    assert!(state.reviewed.contains_key(&key("c1", "b.txt")));
}

#[test]
fn corrupt_file_is_preserved_not_silently_wiped_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");
    // Truncated JSON, the shape an interrupted write would leave behind.
    std::fs::write(&path, r#"{"reviewed":{"c|a.txt":{"identi"#).unwrap();

    let store = ReviewStore::try_load_from(path.clone()).unwrap();

    assert_eq!(store.summary().marks, 0);
    assert!(!path.exists());
    assert!(path.with_extension("json.corrupt").exists());
}

#[test]
fn missing_file_loads_empty_without_creating_corrupt_sibling() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");

    let store = ReviewStore::try_load_from(path.clone()).unwrap();

    assert_eq!(store.summary().marks, 0);
    assert!(!path.with_extension("json.corrupt").exists());
}

#[test]
fn failed_agent_writes_restore_in_memory_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("marks.json");
    let mut store = ReviewStore::load_from(path.clone());
    store
        .mark_reviewed_as("c1", "a.txt", "id", None, ReviewMarkSource::Agent)
        .unwrap();
    let saved = std::fs::read(&path).unwrap();
    let before = store.snapshot_json().unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(
        store
            .mark_reviewed_as("c1", "b.txt", "id", None, ReviewMarkSource::Agent)
            .is_err()
    );
    assert_eq!(store.snapshot_json().unwrap(), before);
    assert!(
        store
            .unmark_owned_by("c1", None, ReviewMarkSource::Agent)
            .is_err()
    );
    assert_eq!(store.snapshot_json().unwrap(), before);
    std::fs::remove_dir(&path).unwrap();
    std::fs::write(&path, saved).unwrap();
    store.mark_reviewed("c1", "human.txt", "id");
    let reloaded = ReviewStore::load_from(path);
    assert_eq!(
        reloaded.paths_owned_by("c1", ReviewMarkSource::Agent),
        ["a.txt"]
    );
    assert!(!reloaded.is_reviewed("c1", "b.txt", "id"));
}

#[test]
fn reads_do_not_wait_for_a_held_write_lock() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");
    let mut writer = ReviewStore::try_load_from(path.clone()).unwrap();
    writer.mark_reviewed("c1", "a.txt", "id");
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .open(path.with_extension("json.lock"))
        .unwrap();
    lock.lock().unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut store = ReviewStore::load_from(path.clone());
        store.refresh_if_stale();
        let reviewed = store.is_reviewed("c1", "a.txt", "id");
        sender.send(reviewed).unwrap();
    });
    assert_eq!(receiver.recv_timeout(Duration::from_secs(5)), Ok(true));
}

#[test]
fn concurrent_processes_preserve_marks_notes_and_unknown_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");
    std::fs::write(&path, r#"{"reviewed":{},"notes":[],"future":true}"#).unwrap();
    let mut children: Vec<_> = ["phone", "app"]
        .into_iter()
        .map(|writer| {
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "tests::storage::review_writer_process",
                    "--ignored",
                ])
                .env("JAYJAY_TEST_REVIEW_WRITER", writer)
                .env("JAYJAY_TEST_REVIEW_DIRECTORY", dir.path())
                .spawn()
                .unwrap()
        })
        .collect();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !["phone", "app"]
        .iter()
        .all(|name| dir.path().join(name).exists())
    {
        assert!(
            Instant::now() < deadline,
            "writers did not reach the barrier"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    std::fs::write(dir.path().join("start"), "").unwrap();
    for child in &mut children {
        assert!(child.wait().unwrap().success());
    }
    let store = ReviewStore::try_load_from(path).unwrap();
    for writer in ["phone", "app"] {
        for index in 0..20 {
            assert!(store.is_reviewed("c1", &format!("{writer}-{index}"), "identity"));
        }
    }
    assert_eq!(store.list_notes("c1", true).len(), 2);
    let json: serde_json::Value = serde_json::from_str(&store.snapshot_json().unwrap()).unwrap();
    assert_eq!(json["future"], true);
}

#[test]
#[ignore = "subprocess helper for concurrent_processes_preserve_marks_notes_and_unknown_fields"]
fn review_writer_process() {
    let writer = std::env::var("JAYJAY_TEST_REVIEW_WRITER").unwrap();
    let dir = std::path::PathBuf::from(std::env::var_os("JAYJAY_TEST_REVIEW_DIRECTORY").unwrap());
    let mut store = ReviewStore::try_load_from(dir.join("review_store.json")).unwrap();
    std::fs::write(dir.join(&writer), "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !dir.join("start").exists() {
        assert!(Instant::now() < deadline, "start barrier timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
    for index in 0..20 {
        store.mark_reviewed("c1", &format!("{writer}-{index}"), "identity");
        let mut anchor = anchor();
        anchor.path = writer.clone();
        store.add_note(anchor, &format!("{writer} note {index}"));
    }
}

#[test]
fn prune_drops_only_rejected_changes_and_persists() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review_store.json");
    let mut store = ReviewStore::load_from(path.clone());
    store.mark_reviewed("keep", "a.txt", "id");
    store.mark_reviewed("gone", "b.txt", "id");
    store.add_note(
        NoteAnchor {
            change_id: "keep".into(),
            ..anchor()
        },
        "stays",
    );
    store.add_note(
        NoteAnchor {
            change_id: "gone".into(),
            ..anchor()
        },
        "goes",
    );
    let keep = |change_id: &str| change_id == "keep";

    let expected = ReviewStoreSummary { marks: 1, notes: 1 };
    assert_eq!(store.prunable(keep), expected);
    assert_eq!(store.prune(keep).unwrap(), expected);

    let reloaded = ReviewStore::load_from(path);
    assert!(reloaded.is_reviewed("keep", "a.txt", "id"));
    assert!(!reloaded.is_reviewed("gone", "b.txt", "id"));
    assert_eq!(reloaded.list_notes("keep", true).len(), 1);
    assert!(reloaded.list_notes("gone", true).is_empty());
}
