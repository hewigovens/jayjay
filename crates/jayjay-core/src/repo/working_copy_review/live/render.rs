use super::{LiveReview, LiveReviewSelection};
use crate::projection::ProjectionView;
use crate::review_view::render_diff;
use jayjay_primitives::{JayError, JayResult};
use serde_json::{Value, json};

impl LiveReview {
    /// A `ReviewResult`, without `overview` when it is the one sent last: it lists every file, so large changes would resend it on each keystroke.
    pub fn render(&mut self, selection: &LiveReviewSelection) -> JayResult<Value> {
        self.ensure_session(selection.session)?;
        self.store.refresh_if_stale();
        let started = std::time::Instant::now();
        let mut result = json!({
            "file": selection.file,
            "options": selection.options,
            "session": self.session,
            "syntaxUnavailable": false,
            "diff": Value::Null,
            "groupStates": [],
        });
        if !self.review.files().is_empty() {
            self.render_file(selection, &mut result)?;
        }
        self.load_annotated();
        let overview = self.view.describe(&self.store).map_err(JayError::review)?;
        if overview != self.sent_overview {
            result["overview"] = overview.clone();
            self.sent_overview = overview;
        }
        result["elapsed"] = json!(started.elapsed().as_secs_f64() * 1000.0);
        Ok(result)
    }

    fn render_file(
        &mut self,
        selection: &LiveReviewSelection,
        result: &mut Value,
    ) -> JayResult<()> {
        self.load(selection.file)?;
        let options = selection.options;
        let preview = self
            .view
            .file_view(selection.file, selection.view.as_deref().unwrap_or("auto"))
            .map_err(JayError::review)?;
        if preview.view != ProjectionView::Rendered {
            result["diff"] = render_diff(
                preview.path,
                preview.before,
                preview.after,
                options.ignore_whitespace,
                options.show_all,
                options.split,
                options.syntax_aware,
            );
        }
        if preview.view == ProjectionView::Source {
            result["groupStates"] = json!(
                self.view
                    .group_states(selection.file, &self.store, options.ignore_whitespace)
                    .map_err(JayError::review)?
            );
        }
        result["preview"] = preview.describe(false);
        Ok(())
    }
}
