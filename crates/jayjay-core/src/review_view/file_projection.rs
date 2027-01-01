use crate::projection::{self, ProjectionView, formats};
use jayjay_markdown::MarkdownImages;
use jayjay_primitives::{DiffProjection, DiffProjectionMode, DiffRenderKind};
use serde_json::{Value, json};

pub(crate) struct FileProjection {
    pub projection: DiffProjection,
    pub before: Option<String>,
    pub after: Option<String>,
    pub default_view: ProjectionView,
}

impl FileProjection {
    pub(crate) fn new(
        projection: DiffProjection,
        before: Option<String>,
        after: Option<String>,
    ) -> Self {
        let default_view = ProjectionView::default_for(&projection);
        Self {
            projection,
            before,
            after,
            default_view,
        }
    }

    pub(crate) fn fallback(projection: DiffProjection) -> Self {
        Self {
            projection,
            before: None,
            after: None,
            default_view: ProjectionView::Source,
        }
    }

    pub fn has_processed_content(&self) -> bool {
        self.before.is_some() || self.after.is_some()
    }

    pub fn effective_content(&self) -> (&str, &str) {
        (
            self.before.as_deref().unwrap_or(""),
            self.after.as_deref().unwrap_or(""),
        )
    }

    pub fn to_json(&self, view: ProjectionView) -> Value {
        let mode = view.request_mode();
        let active_projection = DiffProjection {
            mode: if self.has_processed_content() {
                mode
            } else {
                DiffProjectionMode::Raw
            },
            ..self.projection.clone()
        };
        json!({
            "pluginId": self.projection.plugin_id,
            "pluginLabel": self.projection.plugin_label,
            "renderKind": render_kind_str(self.projection.render_kind),
            "virtualPath": self.projection.virtual_path,
            "defaultView": view_str(self.default_view),
            "opensAutomatically": projection::opens_automatically(&self.projection),
            "showsSourceToggle": projection::shows_source_toggle(&self.projection),
            "diagnostics": self.projection.diagnostics,
            "showBanner": projection::shows_banner(&active_projection, view),
            "bannerTitle": projection::title(&active_projection),
            "help": projection::help(Some(&active_projection)),
            "activeHelp": projection::active_help(Some(&active_projection)),
        })
    }
}

pub(crate) fn project_bytes(
    path: &str,
    old: Option<&[u8]>,
    new: Option<&[u8]>,
) -> Option<FileProjection> {
    let input = formats::FormatInput { path, old, new };
    match formats::project_pair(input)? {
        Ok(pair) => Some(FileProjection::new(
            pair.projection,
            pair.old_content,
            pair.new_content,
        )),
        Err(error) => {
            let mut meta = formats::projection_for_input(input, DiffProjectionMode::Raw)?;
            meta.diagnostics.push(error.to_string());
            Some(FileProjection::fallback(meta))
        }
    }
}

pub(crate) fn is_markdown_path(path: &str) -> bool {
    path.rsplit('.')
        .next()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

pub(crate) fn parse_view(view: &str) -> Option<ProjectionView> {
    match view {
        "source" => Some(ProjectionView::Source),
        "diff" => Some(ProjectionView::Diff),
        "rendered" => Some(ProjectionView::Rendered),
        _ => None,
    }
}

pub(crate) fn view_str(view: ProjectionView) -> &'static str {
    match view {
        ProjectionView::Source => "source",
        ProjectionView::Diff => "diff",
        ProjectionView::Rendered => "rendered",
    }
}

fn render_kind_str(kind: DiffRenderKind) -> &'static str {
    match kind {
        DiffRenderKind::Text => "text",
        DiffRenderKind::Markdown => "markdown",
        DiffRenderKind::Table => "table",
    }
}

pub(crate) fn render_markdown_diff_html(before: &str, after: &str) -> String {
    jayjay_markdown::render_markdown_diff_fragment(before, after, MarkdownImages::Remote)
}
