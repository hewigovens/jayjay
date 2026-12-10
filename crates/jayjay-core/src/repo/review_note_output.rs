use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use jayjay_primitives::{ChangeInfo, NoteSide, ReviewNoteStatus};
use jayjay_review::ReviewStore;
use serde::Serialize;

use crate::types::{JayError, JayResult};

use super::Repo;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReviewOutputFormat {
    Text,
    Json,
}

#[derive(Serialize)]
struct NotesOutput {
    schema_version: u32,
    repo: String,
    change_id: String,
    notes: Vec<ReviewNoteStatus>,
}

pub fn add_review_note(
    repo: &Path,
    revision: &str,
    file: &str,
    line: u32,
    side: NoteSide,
    message: &str,
) -> JayResult<String> {
    let body = message.trim();
    if body.is_empty() {
        return Err(JayError::internal("note body is empty"));
    }
    let repo = open_repo(&canonicalize(repo))?;
    ensure_reviewable(&repo, &repo.show_summary(revision)?.info, revision)?;
    // The same anchor the GUI would record, so the note shows a marker and bubble there and reconciles Current here.
    let anchor = repo.review_note_anchor(revision, file, side, line)?;
    let mut store = ReviewStore::load();
    let note = store.add_note(anchor, body);
    Ok(format!(
        "Added review note {} at {}:{}\n",
        note.id, note.path, note.line
    ))
}

pub fn review_notes_output(
    repo: &Path,
    revision: &str,
    format: ReviewOutputFormat,
    include_resolved: bool,
) -> JayResult<String> {
    let repo = open_repo(&canonicalize(repo))?;
    // The same provider the GUI reconciles through, so rename detection, LFS normalization, and change-group indices agree across surfaces.
    let report = repo.review_notes_report(&ReviewStore::load(), revision, include_resolved)?;
    match format {
        ReviewOutputFormat::Text => Ok(notes_text(&report.notes)),
        ReviewOutputFormat::Json => {
            let output = NotesOutput {
                schema_version: 1,
                repo: repo.path().display().to_string(),
                change_id: report.change_id,
                notes: report.notes,
            };
            let mut text = serde_json::to_string_pretty(&output)
                .map_err(|error| JayError::internal(error.to_string()))?;
            text.push('\n');
            Ok(text)
        }
    }
}

pub fn resolve_review_note(repo: &Path, revision: &str, id: &str) -> JayResult<String> {
    validate_note_id(id)?;
    let repo = open_repo(&canonicalize(repo))?;
    // The store is shared across repos; only resolve notes that belong to the named change of this repo so a copy-pasted id can't silently resolve someone else's note.
    let change_id = repo.show_summary(revision)?.info.change_id.id;
    let mut store = ReviewStore::load();
    if store
        .list_notes(&change_id, true)
        .iter()
        .all(|note| note.id != id)
    {
        return Err(JayError::internal(format!(
            "review note not found on {revision}: {id}"
        )));
    }
    let _ = store.resolve_note(id);
    Ok(format!("Resolved review note {id}\n"))
}

pub(super) fn ensure_reviewable(repo: &Repo, info: &ChangeInfo, revision: &str) -> JayResult<()> {
    if !info.accepts_review_marks() {
        return Err(JayError::review(format!(
            "{revision} is immutable or divergent; review marks and notes need a mutable change with a unique change id"
        )));
    }
    // A hidden commit id still resolves, and its marks would land on the version of the change that replaced it.
    let is_current = info.is_working_copy
        || repo
            .log(&format!("change_id({})", info.change_id.id))?
            .iter()
            .any(|change| change.commit_id.id == info.commit_id.id);
    if is_current {
        return Ok(());
    }
    Err(JayError::review(format!(
        "{revision} is a hidden commit; name the change it belongs to"
    )))
}

pub(super) fn open_repo(path: &Path) -> JayResult<Repo> {
    let repo = Repo::open(path)?;
    repo.refresh_working_copy()?;
    Ok(repo)
}

pub(super) fn canonicalize(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_owned()
    } else {
        env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_owned())
    };
    dunce::canonicalize(&abs).unwrap_or(abs)
}

/// Complete enough for agents to act on without JSON parsing: full body and anchor line, one indented block per note.
fn notes_text(notes: &[ReviewNoteStatus]) -> String {
    if notes.is_empty() {
        return "No review notes.\n".to_string();
    }

    let mut output = String::new();
    for (index, item) in notes.iter().enumerate() {
        if index > 0 {
            output.push('\n');
        }
        let note = &item.note;
        let side = match note.side {
            NoteSide::New => "",
            NoteSide::Old => " (old side)",
        };
        writeln!(
            output,
            "{}:{}{} [{}] {}",
            note.path,
            note.line,
            side,
            item.status.as_str(),
            note.id
        )
        .expect("write to String");
        let excerpt = note.anchor_excerpt.trim();
        if !excerpt.is_empty() {
            writeln!(output, "  anchor: {excerpt}").expect("write to String");
        }
        for line in note.body.lines() {
            writeln!(output, "  {line}").expect("write to String");
        }
    }
    output
}

fn validate_note_id(id: &str) -> JayResult<()> {
    let valid = !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if valid {
        Ok(())
    } else {
        Err(JayError::internal("malformed review note id"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_bounded_uuid_like_note_ids() {
        assert!(validate_note_id("9df19c12-7e4f-47b8-a414-0df1a1e61240").is_ok());
        assert!(validate_note_id("note_1").is_ok());
    }

    #[test]
    fn rejects_malformed_note_ids() {
        assert!(validate_note_id("").is_err());
        assert!(validate_note_id("glob:foo").is_err());
        assert!(validate_note_id("../note").is_err());
        assert!(validate_note_id(&"a".repeat(81)).is_err());
    }
}
