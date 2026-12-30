use std::sync::Arc;

use gpui::{AppContext as _, Context, ScrollStrategy, px};
use jayjay_core::diff::{
    ConflictLineKind, DiffLine, DiffSpanStyle, WrappedDiffLine, highlight_file,
    visual_index_for_line, wrap_diff_lines,
};

use crate::app::fonts;
use crate::app::theme::theme;
use crate::repo::window::RepoWindow;

use super::panel::PANEL_WIDTH;
use super::state::PreviewState;

#[derive(Clone)]
pub(super) struct SymbolPreview {
    pub(super) lines: Arc<Vec<WrappedDiffLine>>,
    pub(super) largest_line_number: u32,
}

impl SymbolPreview {
    fn new(path: &str, content: &str, cols: u32) -> Self {
        let lines: Vec<DiffLine> = highlight_file(path, content)
            .into_iter()
            .zip(1..)
            .map(|(spans, number)| DiffLine {
                old_line_no: None,
                new_line_no: Some(number),
                style: DiffSpanStyle::Context,
                spans,
                conflict_kind: ConflictLineKind::None,
                no_eof_newline: false,
                context_region: None,
                moved: None,
                reflowed: false,
            })
            .collect();
        Self {
            largest_line_number: lines.len() as u32,
            lines: Arc::new(wrap_diff_lines(&lines, cols, 0)),
        }
    }
}

impl RepoWindow {
    /// Shows the selected location's file, reading it from the reviewed revision the first time.
    pub(super) fn load_symbol_preview(&mut self, cx: &mut Context<Self>) {
        let t = theme(cx);
        let advance = f32::from(fonts::mono_advance(cx, px(t.code_font_size())));
        // Room for the line numbers, whose width depends on the file.
        let cols = ((t.scaled_font_size(PANEL_WIDTH) / advance) as u32)
            .saturating_sub(12)
            .max(20);
        let repo = self.vm.read(cx).repo.clone();
        let (Some(repo), Some(panel)) = (repo, self.symbol_panel_mut()) else {
            return;
        };
        let rev = panel.click.revision.clone();
        let Some((path, line)) = panel
            .location(panel.selected)
            .map(|location| (location.path.clone(), location.line))
        else {
            return;
        };
        if let Some(preview) = panel.previews.get(&path) {
            if let PreviewState::Loaded(preview) = preview {
                let row = visual_index_for_line(&preview.lines, line - 1) as usize;
                panel
                    .preview_scroll
                    .scroll_to_item_strict(row, ScrollStrategy::Center);
            }
            return;
        }
        let load = cx.background_spawn({
            let path = path.clone();
            async move {
                let content = repo.file_content(&rev, &path)?;
                Ok::<_, jayjay_core::JayError>(SymbolPreview::new(&path, &content, cols))
            }
        });
        let task_path = path.clone();
        let task = cx.spawn(async move |this, cx| {
            let preview = match load.await {
                Ok(preview) => PreviewState::Loaded(preview),
                Err(error) => PreviewState::Failed(error.to_string().into()),
            };
            let _ = this.update(cx, |view, cx| {
                let Some(panel) = view.symbol_panel_mut() else {
                    return;
                };
                panel.previews.insert(task_path, preview);
                view.load_symbol_preview(cx);
                cx.notify();
            });
        });
        if let Some(panel) = self.symbol_panel_mut() {
            panel.previews.insert(path, PreviewState::Loading(task));
        }
    }
}
