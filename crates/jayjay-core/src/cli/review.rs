use std::path::Path;

use crate::{
    JayResult, LinePosition, NoteSide, ReviewOutputFormat, add_review_note, mark_review_file,
    resolve_review_note, review_notes_output, review_status_output, unmark_review_files,
};

#[derive(Debug, PartialEq)]
pub(super) enum ReviewCommand {
    Notes {
        repo: String,
        revision: String,
        format: ReviewOutputFormat,
        include_resolved: bool,
    },
    ResolveNote {
        id: String,
        repo: String,
        revision: String,
    },
    AddNote {
        repo: String,
        revision: String,
        file: String,
        line: LinePosition,
        side: NoteSide,
        message: String,
    },
    Status {
        repo: String,
        revision: String,
        format: ReviewOutputFormat,
    },
    Mark {
        repo: String,
        revision: String,
        file: String,
        line: Option<LinePosition>,
        side: NoteSide,
        expected_commit: String,
    },
    Unmark {
        repo: String,
        revision: String,
        file: Option<String>,
    },
}

impl ReviewCommand {
    pub(super) fn run(&self) -> JayResult<String> {
        match self {
            Self::Notes {
                repo,
                revision,
                format,
                include_resolved,
            } => review_notes_output(Path::new(repo), revision, *format, *include_resolved),
            Self::ResolveNote { id, repo, revision } => {
                resolve_review_note(Path::new(repo), revision, id)
            }
            Self::AddNote {
                repo,
                revision,
                file,
                line,
                side,
                message,
            } => add_review_note(Path::new(repo), revision, file, *line, *side, message),
            Self::Status {
                repo,
                revision,
                format,
            } => review_status_output(Path::new(repo), revision, *format),
            Self::Mark {
                repo,
                revision,
                file,
                line,
                side,
                expected_commit,
            } => mark_review_file(
                Path::new(repo),
                revision,
                file,
                *line,
                *side,
                expected_commit,
            ),
            Self::Unmark {
                repo,
                revision,
                file,
            } => unmark_review_files(Path::new(repo), revision, file.as_deref()),
        }
    }
}
