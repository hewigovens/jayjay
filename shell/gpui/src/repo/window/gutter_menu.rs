use std::sync::Arc;

use gpui::{Context, Pixels, Point};
use jayjay_core::diff::{ConflictLineKind, LinePosition, build_diff_display_lines};
use jayjay_core::placeholder::is_editable_text;
use jayjay_core::{DiffEditFileSelection, DiffHunk, HunkType, JayError};

use super::RepoWindow;
use crate::app::tools;
use crate::diff::{
    GutterLineSelection, display_span_to_diff_edit_spans, selection_covers_whole_change_group,
};
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::ui::icons::glyph;

/// Fully resolved when the menu was built, so dispatch can't race a selection or file change made after the click.
pub struct AbandonSelectedLinesRequest {
    rev: String,
    selection: DiffEditFileSelection,
    ignore_whitespace: bool,
    /// Completion clears `diff.gutter_selection` only if it still matches this, so a selection started during the async gap survives.
    source_selection: GutterLineSelection,
}

impl RepoWindow {
    pub fn open_gutter_context_menu(
        &mut self,
        path: String,
        display_line: LinePosition,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let covered = self
            .diff
            .gutter_selection
            .as_ref()
            .is_some_and(|sel| sel.covers(&path, display_line));
        if !covered {
            self.start_gutter_selection(path, display_line, cx);
        }
        let hunk = self.vm.read(cx).selected_hunk().cloned();
        let items = hunk
            .map(|hunk| self.build_diff_gutter_menu(&hunk, display_line, cx))
            .unwrap_or_default();
        self.open_context_menu(anchor, items, cx);
    }

    /// `display_line` is the exact clicked line (gutter row or note dot), not necessarily the active selection's anchor.
    pub fn build_diff_gutter_menu(
        &self,
        hunk: &DiffHunk,
        display_line: LinePosition,
        cx: &Context<Self>,
    ) -> Vec<ContextMenuItem> {
        let mut items = self.note_menu_items(hunk, display_line, cx);
        if let Some(line) = self.editable_new_line(display_line, cx) {
            items.push(ContextMenuItem::new(
                jayjay_i18n::menu::edit_file_at_line(&line.to_string()),
                glyph::PENCIL,
                ContextAction::EditFileAtLine(line),
            ));
            if tools::editor_opens_at_line(cx) {
                items.push(ContextMenuItem::new(
                    jayjay_i18n::menu::action_at_line(
                        &tools::open_in_editor_label(cx),
                        &line.to_string(),
                    ),
                    glyph::EXTERNAL_LINK,
                    ContextAction::OpenInEditor {
                        path: hunk.path.clone().into(),
                        line: Some(line),
                    },
                ));
            }
        }
        if self.can_enter_diff_edit(cx) {
            items.push(ContextMenuItem::new(
                jayjay_i18n::menu::open_diff_edit_mode(),
                glyph::PENCIL,
                ContextAction::OpenDiffEdit,
            ));
        }
        if let Some(item) = self.abandon_selected_lines_menu_item(hunk, cx) {
            items.push(item);
        }
        items
    }

    fn editable_new_line(
        &self,
        display_line: LinePosition,
        cx: &Context<Self>,
    ) -> Option<LinePosition> {
        if !self.can_edit_selected_working_copy_file(cx) {
            return None;
        }
        let raw_lines = &self.vm.read(cx).shown.diff()?.lines;
        build_diff_display_lines(raw_lines)
            .get(display_line.index() as usize)?
            .new_line_position
    }

    /// A conflict's materialized marker text passes `is_editable_text`, so conflicts need their own rejection.
    fn abandon_selected_lines_menu_item(
        &self,
        hunk: &DiffHunk,
        cx: &Context<Self>,
    ) -> Option<ContextMenuItem> {
        let selection = self.diff.gutter_selection.as_ref()?;
        if selection.path != hunk.path {
            return None;
        }
        if !self.review_file_context(cx).0 {
            return None;
        }
        if hunk.projection.is_some() || hunk.hunk_type.has_source() {
            return None;
        }

        let vm = self.vm.read(cx);
        let old_content = vm.shown.old_content.as_deref()?;
        let new_content = vm.shown.new_content.as_deref()?;
        if !is_editable_text(old_content) || !is_editable_text(new_content) {
            return None;
        }
        let raw_lines = &vm.shown.diff()?.lines;
        if raw_lines
            .iter()
            .any(|line| line.conflict_kind != ConflictLineKind::None)
        {
            return None;
        }
        // Indexes the display basis (post conflict-block collapse), never raw `FileDiff.lines`.
        let display_lines = build_diff_display_lines(raw_lines);
        let rev = vm.selected_revision()?;
        let line_span = selection.line_span();

        let edit_spans = display_span_to_diff_edit_spans(
            &hunk.path,
            &display_lines,
            old_content,
            new_content,
            vm.ignore_whitespace,
            line_span,
        );
        if edit_spans.is_empty() {
            return None;
        }
        let is_whole_group = selection_covers_whole_change_group(&display_lines, line_span);

        let request = Arc::new(AbandonSelectedLinesRequest {
            rev,
            selection: DiffEditFileSelection {
                path: hunk.path.clone(),
                old_path: None,
                // An absent side must be None, not Some(""), so the staleness guard matches for added and deleted files.
                old_content: (hunk.hunk_type != HunkType::Added).then(|| old_content.to_owned()),
                new_content: (hunk.hunk_type != HunkType::Removed).then(|| new_content.to_owned()),
                hunk_type: hunk.hunk_type,
                line_spans: edit_spans,
            },
            ignore_whitespace: vm.ignore_whitespace,
            source_selection: selection.clone(),
        });
        let title = if is_whole_group {
            jayjay_i18n::menu::abandon_change_group()
        } else {
            jayjay_i18n::menu::abandon_selected_lines()
        };
        Some(ContextMenuItem::new(
            title,
            glyph::X_CIRCLE,
            ContextAction::AbandonSelectedLines(request),
        ))
    }

    /// Success is silent: the refreshed diff is confirmation enough.
    pub(super) fn abandon_selected_diff_lines(
        &mut self,
        request: Arc<AbandonSelectedLinesRequest>,
        cx: &mut Context<Self>,
    ) {
        let rev = request.rev.clone();
        let ignore_whitespace = request.ignore_whitespace;
        let selection = request.selection.clone();
        let source_selection = request.source_selection.clone();
        let task = self.vm.update(cx, |vm, cx| {
            vm.abandon_selected_diff_lines(rev, selection, ignore_whitespace, cx)
        });
        cx.spawn(async move |this, cx| {
            match task.await {
                Ok(()) => {
                    let _ = this.update(cx, move |view, _cx| {
                        if view.diff.gutter_selection.as_ref() == Some(&source_selection) {
                            view.diff.gutter_selection = None;
                        }
                    });
                }
                // This refresh also clears `present_error`'s banner, but the refreshed diff itself shows why the action didn't apply.
                Err(JayError::DiffSelectionStale { .. }) => {
                    let _ = this.update(cx, |view, cx| {
                        view.vm.update(cx, |vm, cx| vm.refresh(false, cx));
                    });
                }
                Err(_) => {}
            }
        })
        .detach();
    }
}
