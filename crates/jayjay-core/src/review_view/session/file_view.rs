use jayjay_primitives::DiffRenderKind;
use serde_json::{Value, json};

use super::ReviewSession;
use crate::projection::ProjectionView;
use crate::review_view::file_projection::{
    FileProjection, is_markdown_path, parse_view, render_markdown_diff_html, view_str,
};

pub(crate) struct FileView<'a> {
    pub view: ProjectionView,
    pub path: &'a str,
    pub before: &'a str,
    pub after: &'a str,
    markdown: bool,
    projection: Option<&'a FileProjection>,
}

impl ReviewSession {
    pub(crate) fn file_view(&self, index: usize, requested: &str) -> Result<FileView<'_>, String> {
        let file = self.bundle.files.get(index).ok_or("Unknown review file")?;
        let (before, after) = file.content().ok_or("Review file is not loaded")?;
        let requested = parse_view(requested);
        let markdown = file.projected.is_none() && is_markdown_path(&file.path);
        let mut result = FileView {
            view: ProjectionView::Source,
            path: &file.path,
            before,
            after,
            markdown,
            projection: file.projected.as_ref(),
        };
        if let Some(projected) = &file.projected {
            result.view = projected.select_view(requested);
            if result.view != ProjectionView::Source {
                result.path = &projected.projection.virtual_path;
                (result.before, result.after) = projected.effective_content();
            }
        } else if markdown && requested == Some(ProjectionView::Rendered) {
            result.view = ProjectionView::Rendered;
        }
        Ok(result)
    }
}

impl FileProjection {
    fn select_view(&self, requested: Option<ProjectionView>) -> ProjectionView {
        if !self.has_processed_content() {
            return ProjectionView::Source;
        }
        let view = requested.unwrap_or(self.default_view);
        if view != ProjectionView::Rendered {
            return view;
        }
        let (before, after) = self.effective_content();
        match self.projection.render_kind {
            DiffRenderKind::Text => ProjectionView::Diff,
            DiffRenderKind::Markdown
                if requested.is_none() && before.trim().is_empty() && after.trim().is_empty() =>
            {
                ProjectionView::Source
            }
            _ => view,
        }
    }
}

impl FileView<'_> {
    pub(crate) fn describe(&self, include_source: bool) -> Value {
        let rendered = self.view == ProjectionView::Rendered;
        let text = include_source && !rendered;
        json!({
            "view": view_str(self.view),
            "path": include_source.then_some(self.path),
            "before": text.then_some(self.before),
            "after": text.then_some(self.after),
            "html": rendered.then(|| render_markdown_diff_html(self.before,self.after)),
            "isMarkdown": self.markdown,
            "hasAfterContent": if rendered { !self.after.trim().is_empty() } else { !self.after.is_empty() },
            "projection": self.projection.map(|p| p.to_json(self.view)),
        })
    }
}
