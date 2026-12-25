mod side_label;

use jayjay_i18n::{diff, merge};
pub use side_label::ConflictSideLabel;

use crate::syntax::SyntaxToken;
use crate::types::{
    ConflictBlock, ConflictBlockSection, ConflictLineKind, DiffDisplayItem, DiffLine, DiffSpan,
    DiffSpanStyle,
};

/// Marks the conflicts in the new version; markers the change removed stay ordinary removed lines.
pub fn annotate_conflict_lines(lines: &mut [DiffLine]) {
    let mut open_start: Option<usize> = None;

    for (index, line) in lines.iter_mut().enumerate() {
        let text = line.text();
        let in_new_version = line.style != DiffSpanStyle::Removed;
        if in_new_version && is_marker(&text, '<') {
            line.conflict_kind = ConflictLineKind::Start;
            open_start = Some(open_start.unwrap_or(index));
            continue;
        }

        if in_new_version && open_start.is_some() && is_marker(&text, '>') {
            line.conflict_kind = ConflictLineKind::End;
            open_start = None;
            continue;
        }

        if open_start.is_none() {
            line.conflict_kind = ConflictLineKind::None;
            continue;
        }

        line.conflict_kind = if is_section_marker(&text) {
            ConflictLineKind::Section
        } else if text.starts_with('-') {
            ConflictLineKind::Removed
        } else if text.starts_with('+') {
            ConflictLineKind::Added
        } else {
            ConflictLineKind::Content
        };
    }

    // A block that never closes is quoted marker text, not a conflict; annotating it would conflict-style and pin the file's whole tail.
    if let Some(start) = open_start {
        for line in &mut lines[start..] {
            line.conflict_kind = ConflictLineKind::None;
        }
    }
}

pub fn conflict_display_text(kind: ConflictLineKind, raw: &str) -> Option<String> {
    match kind {
        ConflictLineKind::None
        | ConflictLineKind::Content
        | ConflictLineKind::Removed
        | ConflictLineKind::Added => None,
        ConflictLineKind::Start | ConflictLineKind::End | ConflictLineKind::Section => {
            let label = marker_payload(raw)?;
            Some(normalize_label(label))
        }
    }
}

pub fn build_diff_display_items(lines: &[DiffLine]) -> Vec<DiffDisplayItem> {
    let mut items = Vec::new();
    let mut index = 0usize;

    while index < lines.len() {
        if is_raw_conflict_start(lines, index) {
            let block = conflict_block(lines, index);
            index = block.line_end as usize;
            items.push(DiffDisplayItem::ConflictBlock { block });
            continue;
        }

        let start = index;
        while index < lines.len() && !is_raw_conflict_start(lines, index) {
            index += 1;
        }
        if start < index {
            items.push(DiffDisplayItem::Lines {
                line_start: start as u32,
                line_end: index as u32,
            });
        }
    }

    items
}

pub fn build_diff_display_lines(lines: &[DiffLine]) -> Vec<DiffLine> {
    let mut display_lines = Vec::new();
    for item in build_diff_display_items(lines) {
        match item {
            DiffDisplayItem::Lines {
                line_start,
                line_end,
            } => {
                let start = display_lines.len();
                display_lines.extend_from_slice(&lines[line_start as usize..line_end as usize]);
                // Keep raw ordering for word pairs and persisted review fingerprints; group only display rows.
                for group in display_lines[start..].chunk_by_mut(|left, right| {
                    left.is_changed()
                        && right.is_changed()
                        && left.conflict_kind == ConflictLineKind::None
                        && right.conflict_kind == ConflictLineKind::None
                }) {
                    group.sort_by_key(|line| line.style == DiffSpanStyle::Added);
                }
            }
            DiffDisplayItem::ConflictBlock { block } => {
                for section in &block.sections {
                    if section.kind != ConflictLineKind::End {
                        display_lines.push(conflict_label_line(section));
                    }
                    display_lines.extend_from_slice(
                        &lines[section.content_start as usize..section.line_end as usize],
                    );
                }
            }
        }
    }
    display_lines
}

/// Carries no line number, so review notes never anchor to text that depends on the display language.
fn conflict_label_line(section: &ConflictBlockSection) -> DiffLine {
    DiffLine {
        old_line_no: None,
        new_line_no: None,
        style: DiffSpanStyle::Context,
        spans: vec![DiffSpan {
            text: section.label.clone(),
            style: DiffSpanStyle::Unchanged,
            token: SyntaxToken::Plain,
            tooltip: None,
        }],
        conflict_kind: section.kind,
        no_eof_newline: false,
        context_region: None,
        moved: None,
        reflowed: false,
    }
}

fn conflict_block(lines: &[DiffLine], start: usize) -> ConflictBlock {
    let mut end = start + 1;
    while end < lines.len() {
        if lines[end].conflict_kind == ConflictLineKind::End {
            end += 1;
            break;
        }
        end += 1;
    }

    let mut sections = Vec::new();
    let mut marker = start;
    while marker < end {
        let kind = lines[marker].conflict_kind;
        if !is_block_marker(kind) {
            marker += 1;
            continue;
        }

        let mut next_marker = marker + 1;
        while next_marker < end && !is_block_marker(lines[next_marker].conflict_kind) {
            next_marker += 1;
        }

        let raw = lines[marker].text();
        sections.push(ConflictBlockSection {
            label: conflict_display_text(kind, &raw).unwrap_or_else(|| default_section_label(kind)),
            marker_line: marker as u32,
            content_start: (marker + 1) as u32,
            line_end: next_marker as u32,
            kind,
        });
        marker = next_marker;
    }

    ConflictBlock {
        line_start: start as u32,
        line_end: end as u32,
        sections,
    }
}

fn is_raw_conflict_start(lines: &[DiffLine], index: usize) -> bool {
    lines[index].conflict_kind == ConflictLineKind::Start && is_marker(&lines[index].text(), '<')
}

fn is_block_marker(kind: ConflictLineKind) -> bool {
    matches!(
        kind,
        ConflictLineKind::Start | ConflictLineKind::Section | ConflictLineKind::End
    )
}

fn default_section_label(kind: ConflictLineKind) -> String {
    match kind {
        ConflictLineKind::Start => "Conflict".to_owned(),
        ConflictLineKind::End => "Conflict ends".to_owned(),
        ConflictLineKind::Section => "Conflict section".to_owned(),
        _ => "Conflict content".to_owned(),
    }
}

fn is_section_marker(text: &str) -> bool {
    ['%', '\\', '+']
        .iter()
        .any(|marker| is_marker(text, *marker))
}

fn is_marker(text: &str, marker: char) -> bool {
    text.chars().take_while(|ch| *ch == marker).count() >= 7
}

fn marker_payload(raw: &str) -> Option<&str> {
    let marker = raw.chars().next()?;
    let mut count = 0;
    for ch in raw.chars() {
        if ch == marker {
            count += ch.len_utf8();
        } else {
            break;
        }
    }
    if count < 7 {
        return None;
    }
    let label = raw[count..].trim();
    if label.is_empty() { None } else { Some(label) }
}

fn normalize_label(label: &str) -> String {
    let label = label.trim();
    if let Some(base) = label.strip_prefix("diff from:") {
        return format!("- {}", side_text(base.trim(), true));
    }
    if let Some(side) = label.strip_prefix("to:") {
        return format!("+ {}", side_text(side.trim(), false));
    }
    if let Some(conflict) = label.strip_suffix(" ends") {
        return format!("End {}", capitalize_label(conflict));
    }
    conflict_position(label).unwrap_or_else(|| side_text(label, false))
}

fn conflict_position(label: &str) -> Option<String> {
    let (number, total) = label.strip_prefix("conflict ")?.split_once(" of ")?;
    Some(diff::conflict_position(
        number.parse::<u32>().ok()?,
        total.parse::<u32>().ok()?,
    ))
}

fn side_text(label: &str, base: bool) -> String {
    let side = ConflictSideLabel::parse(label);
    let is_change = side.change_id().is_some();
    let title = side.title();
    match side
        .role
        .or_else(|| (base && is_change).then(merge::common_ancestor))
    {
        Some(role) => format!("{role} · {title}"),
        None if is_change => title,
        None => capitalize_label(&title),
    }
}

fn capitalize_label(label: &str) -> String {
    let mut chars = label.chars();
    let Some(first) = chars.next() else {
        return label.to_owned();
    };
    first.to_uppercase().collect::<String>() + chars.as_str()
}

#[cfg(test)]
mod tests;
