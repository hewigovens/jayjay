use gpui::{AppContext as _, Context};

use crate::merge_editor::scroll::MergeSynchronized as _;
use crate::ui::text_area::TextArea;

use super::ExternalToolInvocation;
use super::diff::ExternalDiffSession;
use super::merge::ExternalMergeSession;
use super::view::{ExternalToolState, ExternalToolWindow};

enum LoadedExternalTool {
    Diff(ExternalDiffSession),
    Merge(Box<ExternalMergeSession>),
}

impl ExternalToolWindow {
    pub(super) fn load(&mut self, cx: &mut Context<Self>) {
        let invocation = self.invocation.clone();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move { load_invocation(invocation) })
                .await;
            let _ = this.update(cx, move |view, cx| {
                if !matches!(view.state, ExternalToolState::Loading) {
                    return;
                }
                match loaded {
                    Ok(LoadedExternalTool::Diff(session)) => {
                        view.state = ExternalToolState::Diff(session);
                    }
                    Ok(LoadedExternalTool::Merge(session)) => {
                        view.state = merge_state(view, session, cx);
                    }
                    Err(error) => {
                        view.exit_state.fail();
                        view.state = ExternalToolState::Error;
                        view.error_message = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn load_invocation(invocation: ExternalToolInvocation) -> Result<LoadedExternalTool, String> {
    match invocation {
        ExternalToolInvocation::Diff {
            left,
            right,
            editable,
        } => ExternalDiffSession::load(left.into(), right.into(), editable)
            .map(LoadedExternalTool::Diff)
            .map_err(|error| error.to_string()),
        ExternalToolInvocation::Merge {
            left,
            base,
            right,
            output,
            path,
            marker_length,
        } => ExternalMergeSession::load(
            left.into(),
            base.into(),
            right.into(),
            output.into(),
            path,
            marker_length as usize,
        )
        .map(Box::new)
        .map(LoadedExternalTool::Merge)
        .map_err(|error| error.to_string()),
    }
}

fn merge_state(
    view: &mut ExternalToolWindow,
    session: Box<ExternalMergeSession>,
    cx: &mut Context<ExternalToolWindow>,
) -> ExternalToolState {
    let path = session.repo_path.clone();
    let sources = [
        (session.left.clone(), Some(session.base.clone())),
        (session.base.clone(), None),
        (session.right.clone(), Some(session.base.clone())),
    ]
    .map(|(content, base)| {
        let path = path.clone();
        cx.new(move |cx| {
            match base {
                Some(base) => TextArea::diff_highlighted_code_block(content, path, base, cx),
                None => TextArea::highlighted_code_block(content, path, cx),
            }
            .full_bleed_pane()
            .with_line_numbers()
        })
    });
    let result = cx.new(|cx| {
        TextArea::code_editor(
            session.initial_result.clone(),
            session.repo_path.clone(),
            jayjay_i18n::repo::merge_result(),
            360.,
            cx,
        )
        .full_bleed_pane()
        .with_line_numbers()
        .starting_at_top()
    });
    ExternalToolWindow::observe_merge_panes(&sources, &result, cx);
    let show_raw = session.hunks.is_empty();
    view.show_merge_raw = show_raw;
    view.merge.load(
        session.scroll_map.clone(),
        session.hunks.len() as u32,
        show_raw,
        session.initial_result.clone(),
    );
    ExternalToolState::Merge {
        session,
        sources,
        result,
    }
}
