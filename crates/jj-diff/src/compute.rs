use super::conflicts::annotate_conflict_lines;
use super::context::collapse_context;
use super::line_diff::{LineOp, line_diff};
use super::render_highlights::{SideHighlights, apply_side_highlights, plain_spans};
use super::types::{ConflictLineKind, DiffLine, DiffSpanStyle, FileDiff, LineIndex, LinePosition};
use crate::syntax;

pub fn compute_file_diff(path: &str, old: &str, new: &str, ignore_whitespace: bool) -> FileDiff {
    compute_file_diff_impl(path, old, new, ignore_whitespace, true, Highlight::Words)
}

pub fn compute_file_diff_syntax(
    path: &str,
    old: &str,
    new: &str,
    ignore_whitespace: bool,
) -> FileDiff {
    compute_file_diff_impl(path, old, new, ignore_whitespace, true, Highlight::Syntax)
}

/// The rows of `compute_file_diff` without syntax or word-diff spans, for callers that only need line structure.
pub fn compute_file_diff_plain(
    path: &str,
    old: &str,
    new: &str,
    ignore_whitespace: bool,
) -> FileDiff {
    compute_file_diff_impl(path, old, new, ignore_whitespace, true, Highlight::Plain)
}

pub fn compute_file_diff_full(
    path: &str,
    old: &str,
    new: &str,
    ignore_whitespace: bool,
) -> FileDiff {
    compute_file_diff_impl(path, old, new, ignore_whitespace, false, Highlight::Words)
}

pub fn compute_file_diff_full_syntax(
    path: &str,
    old: &str,
    new: &str,
    ignore_whitespace: bool,
) -> FileDiff {
    compute_file_diff_impl(path, old, new, ignore_whitespace, false, Highlight::Syntax)
}

enum Highlight {
    Plain,
    Words,
    Syntax,
}

/// Full diff without syntax highlighting, for callers that only need line structure (e.g. selection sets) — tree-sitter setup costs tens of milliseconds per file.
pub fn compute_file_diff_full_plain(
    path: &str,
    old: &str,
    new: &str,
    ignore_whitespace: bool,
) -> FileDiff {
    compute_file_diff_impl(path, old, new, ignore_whitespace, false, Highlight::Plain)
}

#[allow(clippy::too_many_lines)]
#[cfg_attr(feature = "hotpath", hotpath::measure)]
fn compute_file_diff_impl(
    path: &str,
    old: &str,
    new: &str,
    ignore_whitespace: bool,
    collapse: bool,
    highlight: Highlight,
) -> FileDiff {
    let language = syntax::language_for(path, if new.is_empty() { old } else { new });

    if old.is_empty() && new.is_empty() {
        return FileDiff {
            path: path.to_owned(),
            language: language.to_owned(),
            lines: vec![],
            whitespace_only_hidden: false,
        };
    }

    let old_line_index = LineIndex::from_text(old);
    let new_line_index = LineIndex::from_text(new);

    let line_ops = line_diff(old, new, ignore_whitespace);

    let mut result_lines = Vec::new();
    let mut old_lines = LinePosition::all();
    let mut new_lines = LinePosition::all();

    let mut op_pos = 0;
    while op_pos < line_ops.len() {
        match line_ops[op_pos] {
            LineOp::Equal => {
                let (Some(old_line), Some(new_line)) = (old_lines.next(), new_lines.next()) else {
                    break;
                };
                if let Some((_byte_start, text)) = new_line_index.get(new, new_line) {
                    result_lines.push(DiffLine {
                        old_line_position: Some(old_line),
                        new_line_position: Some(new_line),
                        style: DiffSpanStyle::Context,
                        spans: plain_spans(text, DiffSpanStyle::Context),
                        conflict_kind: ConflictLineKind::None,
                        no_eof_newline: false,
                        context_region: None,
                        moved: None,
                        reflowed: false,
                    });
                }
                op_pos += 1;
            }
            LineOp::Remove => {
                let mut removed_lines = Vec::new();
                while op_pos < line_ops.len() && line_ops[op_pos] == LineOp::Remove {
                    removed_lines.extend(old_lines.next());
                    op_pos += 1;
                }
                let mut added_lines = Vec::new();
                while op_pos < line_ops.len() && line_ops[op_pos] == LineOp::Add {
                    added_lines.extend(new_lines.next());
                    op_pos += 1;
                }

                let paired_count = removed_lines.len().min(added_lines.len());

                for i in 0..paired_count {
                    let old_line = removed_lines[i];
                    let new_line = added_lines[i];
                    if let (Some((old_byte, old_text)), Some((new_byte, new_text))) = (
                        old_line_index.get(old, old_line),
                        new_line_index.get(new, new_line),
                    ) {
                        // Rows that differ only in trailing whitespace keep it, so the word diff can mark what changed.
                        let (old_text, new_text) = if old_text == new_text {
                            (untrimmed_line(old, old_byte), untrimmed_line(new, new_byte))
                        } else {
                            (old_text, new_text)
                        };
                        result_lines.push(DiffLine {
                            old_line_position: Some(old_line),
                            new_line_position: None,
                            style: DiffSpanStyle::Removed,
                            spans: plain_spans(old_text, DiffSpanStyle::Removed),
                            conflict_kind: ConflictLineKind::None,
                            no_eof_newline: false,
                            context_region: None,
                            moved: None,
                            reflowed: false,
                        });
                        result_lines.push(DiffLine {
                            old_line_position: None,
                            new_line_position: Some(new_line),
                            style: DiffSpanStyle::Added,
                            spans: plain_spans(new_text, DiffSpanStyle::Added),
                            conflict_kind: ConflictLineKind::None,
                            no_eof_newline: false,
                            context_region: None,
                            moved: None,
                            reflowed: false,
                        });
                    }
                }

                for &old_line in &removed_lines[paired_count..] {
                    if let Some((_byte_start, text)) = old_line_index.get(old, old_line) {
                        result_lines.push(DiffLine {
                            old_line_position: Some(old_line),
                            new_line_position: None,
                            style: DiffSpanStyle::Removed,
                            spans: plain_spans(text, DiffSpanStyle::Unchanged),
                            conflict_kind: ConflictLineKind::None,
                            no_eof_newline: false,
                            context_region: None,
                            moved: None,
                            reflowed: false,
                        });
                    }
                }

                for &new_line in &added_lines[paired_count..] {
                    if let Some((_byte_start, text)) = new_line_index.get(new, new_line) {
                        result_lines.push(DiffLine {
                            old_line_position: None,
                            new_line_position: Some(new_line),
                            style: DiffSpanStyle::Added,
                            spans: plain_spans(text, DiffSpanStyle::Unchanged),
                            conflict_kind: ConflictLineKind::None,
                            no_eof_newline: false,
                            context_region: None,
                            moved: None,
                            reflowed: false,
                        });
                    }
                }
            }
            LineOp::Add => {
                let Some(new_line) = new_lines.next() else {
                    break;
                };
                if let Some((_byte_start, text)) = new_line_index.get(new, new_line) {
                    result_lines.push(DiffLine {
                        old_line_position: None,
                        new_line_position: Some(new_line),
                        style: DiffSpanStyle::Added,
                        spans: plain_spans(text, DiffSpanStyle::Unchanged),
                        conflict_kind: ConflictLineKind::None,
                        no_eof_newline: false,
                        context_region: None,
                        moved: None,
                        reflowed: false,
                    });
                }
                op_pos += 1;
            }
        }
    }

    // Rust's .lines() strips the trailing newline; reconcile bytes vs lines so EOF markers surface.
    let no_eof_old = !old.is_empty() && !old.ends_with('\n');
    let no_eof_new = !new.is_empty() && !new.ends_with('\n');
    let eof_differs = no_eof_old != no_eof_new;
    let any_change = result_lines
        .iter()
        .any(|l| matches!(l.style, DiffSpanStyle::Added | DiffSpanStyle::Removed));

    let mut whitespace_only_hidden = false;

    if eof_differs {
        apply_eof_markers(&mut result_lines, no_eof_old, no_eof_new);
    } else if !any_change && old != new && ignore_whitespace {
        whitespace_only_hidden = true;
    }

    annotate_conflict_lines(&mut result_lines);

    let lines = if collapse {
        collapse_context(result_lines)
    } else {
        result_lines
    };
    let mut diff = FileDiff {
        path: path.to_owned(),
        language: language.to_owned(),
        lines,
        whitespace_only_hidden,
    };
    match highlight {
        Highlight::Plain => {}
        Highlight::Words => {
            let before = SideHighlights::full(old, &old_line_index, language);
            let after = SideHighlights::full(new, &new_line_index, language);
            apply_side_highlights(&mut diff.lines, &before, &after);
        }
        Highlight::Syntax => diff.render_syntax(old, new, &old_line_index, &new_line_index),
    }
    diff
}

/// Mark each side's last line with `no_eof_newline`; `line_diff` never matches an unterminated last line, so the two sides' last lines are always distinct rows here.
fn apply_eof_markers(lines: &mut [DiffLine], no_eof_old: bool, no_eof_new: bool) {
    if no_eof_old && let Some(idx) = lines.iter().rposition(|l| l.old_line_position.is_some()) {
        lines[idx].no_eof_newline = true;
    }
    if no_eof_new && let Some(idx) = lines.iter().rposition(|l| l.new_line_position.is_some()) {
        lines[idx].no_eof_newline = true;
    }
}

/// The line starting at byte `start`, keeping its trailing whitespace but not its line ending.
fn untrimmed_line(text: &str, start: usize) -> &str {
    let line = text[start..].split('\n').next().unwrap_or_default();
    line.strip_suffix('\r').unwrap_or(line)
}
