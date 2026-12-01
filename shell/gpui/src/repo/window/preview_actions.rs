use gpui::{App, Context};
use jayjay_core::DiffHunk;

use super::{DiffRichPreviewKind, DiffRichPreviewSelection, RepoWindow};
use crate::diff::projection::{self, ProjectionView};

impl RepoWindow {
    pub fn toggle_view_mode(&mut self, cx: &mut Context<Self>) {
        crate::app::config::update(cx, |c| c.diff.side_by_side ^= true);
    }

    pub fn toggle_projection_rich_preview(&mut self, cx: &mut Context<Self>) {
        let Some((rev, hunk)) = self.selected_projected_hunk(cx) else {
            return;
        };
        let rendered = self.diff.projection_view(&hunk) == Some(ProjectionView::Rendered);
        let opens_rendered = hunk.projection.as_ref().is_some_and(|projection| {
            ProjectionView::default_for(projection) == ProjectionView::Rendered
        });
        self.toggle_default_preview(
            DiffRichPreviewKind::Projection,
            &hunk.path,
            rendered,
            opens_rendered,
        );
        self.reload_projection(rev, hunk, cx);
    }

    pub(crate) fn toggle_projection_source(&mut self, cx: &mut Context<Self>) {
        let Some((rev, hunk)) = self.selected_projected_hunk(cx) else {
            return;
        };
        self.toggle_rich_preview(DiffRichPreviewKind::Source, hunk.path.as_str());
        self.reload_projection(rev, hunk, cx);
    }

    fn selected_projected_hunk(&self, cx: &App) -> Option<(String, DiffHunk)> {
        let vm = self.vm.read(cx);
        let hunk = vm
            .selected_hunk()
            .filter(|hunk| hunk.projection.is_some())?;
        Some((vm.selected_revision()?, hunk.clone()))
    }

    fn reload_projection(&mut self, rev: String, hunk: DiffHunk, cx: &mut Context<Self>) {
        let mode = self
            .diff
            .projection_view(&hunk)
            .map(ProjectionView::request_mode);
        let vm = self.vm.clone();
        vm.update(cx, |vm, cx| {
            vm.projection_mode_override = mode.map(|mode| (hunk.path.clone(), mode));
            vm.load_diff_async(rev, hunk, cx)
        });
        cx.notify();
    }

    pub(crate) fn toggle_svg_rich_preview(&mut self, cx: &mut Context<Self>) {
        let hunk = self.vm.read(cx).selected_hunk().cloned();
        let Some(hunk) = hunk else {
            return;
        };
        if !projection::can_render_svg_preview(&hunk) {
            return;
        }
        let previewing = self.svg_preview_is_active(&hunk, cx);
        let opens_preview = self.svg_opens_preview(&hunk, cx);
        self.toggle_default_preview(
            DiffRichPreviewKind::Svg,
            &hunk.path,
            previewing,
            opens_preview,
        );
        cx.notify();
    }

    pub(crate) fn svg_preview_is_active(&self, hunk: &DiffHunk, cx: &App) -> bool {
        match self.diff.rich_preview_kind(&hunk.path) {
            Some(DiffRichPreviewKind::Svg) => true,
            Some(DiffRichPreviewKind::Source) => false,
            _ => self.svg_opens_preview(hunk, cx),
        }
    }

    /// Notes anchor to source lines, so a noted file stays on its source.
    fn svg_opens_preview(&self, hunk: &DiffHunk, cx: &App) -> bool {
        let shown = &self.vm.read(cx).shown;
        projection::can_render_svg_preview(hunk)
            && shown
                .svg_preview
                .as_ref()
                .is_some_and(|svg| svg.opens_preview)
            && self.notes_for_selected_hunk(cx).is_empty()
    }

    pub fn toggle_markdown_rich_preview(&mut self, cx: &mut Context<Self>) {
        let hunk = self.vm.read(cx).selected_hunk().cloned();
        let Some(hunk) = hunk else {
            return;
        };
        if !projection::can_render_markdown_file_preview(&hunk) {
            return;
        }
        self.toggle_rich_preview(DiffRichPreviewKind::Markdown, hunk.path.as_str());
        cx.notify();
    }

    fn toggle_rich_preview(&mut self, kind: DiffRichPreviewKind, path: &str) {
        let active = self
            .diff
            .rich_preview
            .as_ref()
            .is_some_and(|selection| selection.is_active(kind, path));
        self.set_rich_preview((!active).then_some(kind), path);
    }

    /// Turning off a default preview has to be remembered as choosing source.
    fn toggle_default_preview(
        &mut self,
        kind: DiffRichPreviewKind,
        path: &str,
        previewing: bool,
        opens_preview: bool,
    ) {
        let next = match (previewing, opens_preview) {
            (false, _) => Some(kind),
            (true, true) => Some(DiffRichPreviewKind::Source),
            (true, false) => None,
        };
        self.set_rich_preview(next, path);
    }

    fn set_rich_preview(&mut self, kind: Option<DiffRichPreviewKind>, path: &str) {
        self.diff.rich_preview = kind.map(|kind| DiffRichPreviewSelection {
            kind,
            path: path.to_owned(),
        });
    }
}
