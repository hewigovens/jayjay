use std::time::Duration;

use gpui::{AsyncApp, Context, WeakEntity};

use super::OverviewView;
use crate::repo::window::RepoWindow;

const LOAD_POLL: Duration = Duration::from_millis(20);
const LOAD_POLLS: u32 = 1500;

fn closed<E>(_: E) -> String {
    "The Overview window closed.".to_owned()
}

impl OverviewView {
    /// Opens the repository's Overview, or reloads the one already open, then narrows it to `filter` and selects the lane holding `change`; answers with the selected lane's ID.
    pub async fn show(
        repo: String,
        filter: String,
        change: Option<String>,
        cx: &mut AsyncApp,
    ) -> Result<Option<String>, String> {
        let parent = RepoWindow::opened(repo, cx).await?;
        RepoWindow::settled(&parent, cx).await?;
        let view = Self::shown(&parent, cx).await?;
        Self::loaded(&view, cx).await?;
        let selected = match change {
            Some(change) => {
                let commit_id = RepoWindow::resolved(&parent, &change, cx).await?;
                Some((change, commit_id))
            }
            None => None,
        };
        view.update(cx, |view, cx| {
            view.filter
                .input
                .update(cx, |input, cx| input.set_text(filter.clone(), cx));
            view.filter.shown |= !filter.is_empty();
            if let Some((change, commit_id)) = selected {
                view.select_commit(&change, commit_id, cx)?;
            }
            view.keep_selection_visible(cx);
            cx.notify();
            Ok(view.selection.lane.clone())
        })
        .map_err(closed)?
    }

    async fn shown(
        parent: &WeakEntity<RepoWindow>,
        cx: &mut AsyncApp,
    ) -> Result<WeakEntity<Self>, String> {
        let repo_path = parent
            .update(cx, |parent, cx| {
                let repo_path = parent.view_model().read(cx).repo_path.clone();
                if let Some(open) = Self::window(&repo_path, cx) {
                    let _ = open.update(cx, |view, _, cx| view.load(cx));
                }
                parent.open_overview(cx);
                repo_path
            })
            .map_err(|_| "The repository window closed.".to_owned())?;
        for _ in 0..LOAD_POLLS {
            let view = cx.update(|cx| Self::window(&repo_path, cx)?.entity(cx).ok());
            if let Some(view) = view {
                return Ok(view.downgrade());
            }
            cx.background_executor().timer(LOAD_POLL).await;
        }
        Err("The Overview window did not open.".to_owned())
    }

    async fn loaded(view: &WeakEntity<Self>, cx: &mut AsyncApp) -> Result<(), String> {
        for _ in 0..LOAD_POLLS {
            let (loading, error) = view
                .read_with(cx, |view, _| (view.load.loading, view.load.error.clone()))
                .map_err(closed)?;
            if !loading {
                return error.map_or(Ok(()), |error| Err(error.to_string()));
            }
            cx.background_executor().timer(LOAD_POLL).await;
        }
        Err("The Overview did not load within 30 seconds.".to_owned())
    }

    fn select_commit(
        &mut self,
        change: &str,
        commit_id: String,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let lane = self.snapshot.as_ref().and_then(|snapshot| {
            snapshot.overview.lanes.iter().position(|lane| {
                lane.changes
                    .iter()
                    .any(|shown| shown.commit_id.id == commit_id)
            })
        });
        let Some(lane) = lane else {
            return Err(format!("{change} is not in a lane of the Overview."));
        };
        if !self.visible_lanes(cx).contains(&lane) {
            return Err(format!("The filter hides the lane of {change}."));
        }
        self.select_change(lane, commit_id, cx);
        self.reveal_selection = true;
        Ok(())
    }
}
