//! Anchors are built shell-side: the CLI add-note path hardcodes `ignore_whitespace = false`, which can record a wrong-mode anchor.

use std::sync::Arc;

use gpui::Context;
use jayjay_core::DiffHunk;
use jayjay_core::diff::{
    DiffLine, DiffSide, LinePosition, build_diff_display_lines, change_group_for_anchor,
};
use jayjay_review::{NoteSide, NoteStatus};

use super::RepoWindow;
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::ui::icons::glyph;

/// Fully resolved at menu-build time, so dispatch can't race a selection or file switch made after.
pub struct AddNoteRequest {
    pub(crate) change_id: String,
    pub(crate) path: String,
    pub(crate) identity: String,
    pub(crate) side: NoteSide,
    pub(crate) line: LinePosition,
    pub(crate) anchor_excerpt: String,
    pub(crate) anchor_context: Vec<String>,
    pub(crate) ignore_whitespace: bool,
}

impl RepoWindow {
    /// `display_line` is the exact right- or dot-clicked line, not necessarily the active selection's anchor.
    pub(super) fn note_menu_items(
        &self,
        hunk: &DiffHunk,
        display_line: LinePosition,
        cx: &Context<Self>,
    ) -> Vec<ContextMenuItem> {
        let Some(change_id) = self.review_notes_context(hunk, cx) else {
            return Vec::new();
        };
        let anchor = {
            let vm = self.vm.read(cx);
            let Some(fd) = vm.shown.diff() else {
                return Vec::new();
            };
            let display_lines = build_diff_display_lines(&fd.lines);
            let Some((side, line, anchor_excerpt)) = line_anchor(&display_lines, display_line)
            else {
                return Vec::new();
            };
            let diff_side = match side {
                NoteSide::New => DiffSide::New,
                NoteSide::Old => DiffSide::Old,
            };
            let anchor_context =
                change_group_for_anchor(&display_lines, diff_side, line, &anchor_excerpt)
                    .map(|group| group.anchor_context)
                    .unwrap_or_default();
            (
                side,
                line,
                anchor_excerpt,
                anchor_context,
                vm.ignore_whitespace,
            )
        };
        let (side, line, anchor_excerpt, anchor_context, ignore_whitespace) = anchor;

        let notes_at_line: Vec<_> = self
            .notes_for_selected_hunk(cx)
            .into_iter()
            .filter(|s| s.note.side == side && s.note.line == line)
            .collect();

        if let Some(note) = notes_at_line
            .iter()
            .find(|s| s.status == NoteStatus::Current)
        {
            return vec![
                ContextMenuItem::new(
                    jayjay_i18n::menu::edit_review_note(),
                    glyph::PENCIL,
                    ContextAction::OpenEditReviewNote(note.note.id.clone().into()),
                ),
                ContextMenuItem::new(
                    jayjay_i18n::menu::resolve_review_note(),
                    glyph::CHECK,
                    ContextAction::ResolveReviewNote(note.note.id.clone().into()),
                ),
                ContextMenuItem::new(
                    jayjay_i18n::menu::delete_review_note(),
                    glyph::X_CIRCLE,
                    ContextAction::DeleteReviewNote(note.note.id.clone().into()),
                ),
            ];
        }

        let request = Arc::new(AddNoteRequest {
            change_id,
            path: hunk.path.clone(),
            identity: hunk.review_identity.clone(),
            side,
            line,
            anchor_excerpt,
            anchor_context,
            ignore_whitespace,
        });
        let mut items = vec![ContextMenuItem::new(
            jayjay_i18n::menu::add_review_note(),
            glyph::PLUS,
            ContextAction::OpenAddReviewNote(request),
        )];
        // Delete is the sole way to remove a resolved note.
        for resolved in notes_at_line
            .iter()
            .filter(|s| s.status == NoteStatus::Resolved)
        {
            items.push(ContextMenuItem::new(
                jayjay_i18n::menu::delete_review_note(),
                glyph::X_CIRCLE,
                ContextAction::DeleteReviewNote(resolved.note.id.clone().into()),
            ));
        }
        items
    }
}

/// `None` on a context or separator line, which can't anchor a note.
fn line_anchor(
    display_lines: &[DiffLine],
    display_line: LinePosition,
) -> Option<(NoteSide, LinePosition, String)> {
    let line = display_lines.get(display_line.index() as usize)?;
    let (side, line_position) = line.anchor_side_and_position()?;
    let side = match side {
        DiffSide::New => NoteSide::New,
        DiffSide::Old => NoteSide::Old,
    };
    Some((side, line_position, line.text()))
}

pub(super) fn display_line_for(
    display_lines: &[DiffLine],
    side: NoteSide,
    line: LinePosition,
) -> Option<LinePosition> {
    let target = match side {
        NoteSide::New => DiffSide::New,
        NoteSide::Old => DiffSide::Old,
    };
    LinePosition::all()
        .zip(display_lines)
        .find(|(_, l)| l.anchor_side_and_position() == Some((target, line)))
        .map(|(position, _)| position)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jayjay_core::diff::{ConflictLineKind, DiffSpanStyle};

    fn line(
        style: DiffSpanStyle,
        old_line_position: Option<LinePosition>,
        new_line_position: Option<LinePosition>,
        text: &str,
    ) -> DiffLine {
        DiffLine {
            old_line_position,
            new_line_position,
            style,
            spans: vec![jayjay_core::diff::DiffSpan {
                text: text.to_owned(),
                style,
                token: jayjay_core::diff::syntax::SyntaxToken::Plain,
                tooltip: None,
            }],
            conflict_kind: ConflictLineKind::None,
            no_eof_newline: false,
            context_region: None,
            moved: None,
            reflowed: false,
        }
    }

    #[test]
    fn line_anchor_uses_new_side_for_added_lines() {
        let lines = vec![line(
            DiffSpanStyle::Added,
            None,
            LinePosition::from_number(3),
            "hello",
        )];
        let (side, ln, excerpt) =
            line_anchor(&lines, LinePosition::START).expect("anchor for added line");
        assert_eq!(side, NoteSide::New);
        assert_eq!(ln, LinePosition::from_index(2));
        assert_eq!(excerpt, "hello");
    }

    #[test]
    fn line_anchor_uses_old_side_for_removed_lines() {
        let lines = vec![line(
            DiffSpanStyle::Removed,
            LinePosition::from_number(4),
            None,
            "bye",
        )];
        let (side, ln, _) =
            line_anchor(&lines, LinePosition::START).expect("anchor for removed line");
        assert_eq!(side, NoteSide::Old);
        assert_eq!(ln, LinePosition::from_index(3));
    }

    #[test]
    fn line_anchor_is_none_for_context_lines() {
        let lines = vec![line(
            DiffSpanStyle::Context,
            LinePosition::from_number(1),
            LinePosition::from_number(1),
            "same",
        )];
        assert!(line_anchor(&lines, LinePosition::START).is_none());
    }

    #[test]
    fn display_line_for_finds_matching_added_line() {
        let lines = vec![
            line(
                DiffSpanStyle::Context,
                LinePosition::from_number(1),
                LinePosition::from_number(1),
                "a",
            ),
            line(
                DiffSpanStyle::Added,
                None,
                LinePosition::from_number(2),
                "b",
            ),
        ];
        assert_eq!(
            display_line_for(&lines, NoteSide::New, LinePosition::from_index(1)),
            Some(LinePosition::from_index(1))
        );
        assert_eq!(
            display_line_for(&lines, NoteSide::Old, LinePosition::from_index(1)),
            None
        );
    }
}
