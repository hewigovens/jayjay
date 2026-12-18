use crate::repo::Repo;
use crate::repo::hosted_repo::RepoHost;
use crate::types::*;

use super::forge::ForgeTarget;
use super::stack_forge::StackForge;
use super::validation::validate_stack_changes;
use crate::repo::ref_name::ensure_valid_ref_name;

impl Repo {
    pub fn submit_stack(&self, layers: Vec<SubmitStackLayer>) -> JayResult<StackedPrResult> {
        if layers.is_empty() {
            return Err(JayError::Internal {
                message: "No changes to submit.".to_owned(),
            });
        }
        for layer in &layers {
            ensure_valid_ref_name("bookmark", &layer.bookmark)?;
        }

        // Two layers sharing a bookmark would move it twice and mis-head the PRs.
        let mut seen = std::collections::HashSet::new();
        if let Some(dup) = layers.iter().find(|l| !seen.insert(l.bookmark.as_str())) {
            return Err(JayError::Internal {
                message: format!(
                    "Bookmark \"{}\" is used by more than one change.",
                    dup.bookmark
                ),
            });
        }

        // The panel is only a preview; re-resolve every change before the first bookmark move.
        self.reload()?;
        let remote = self.stack_remote();
        let single_pull = remote
            .as_ref()
            .is_some_and(|remote| remote.host == RepoHost::Tangled);
        self.validate_stack(&layers, single_pull)?;
        let mut forge = StackForge::for_remote(remote)?;

        // Preflight the forge first, or a failure leaves dangling remote branches and moved bookmarks.
        let base_bookmark = forge.preflight(self, &layers)?;

        let mut targets: Vec<ForgeTarget> = Vec::with_capacity(layers.len());
        let write = self.write_guard()?;
        // Forge authentication can take a while; validate again against the head the lock just reloaded.
        let changes = self.validate_stack(&layers, single_pull)?;
        for (i, layer) in layers.iter().enumerate() {
            self.move_bookmark(&layer.bookmark, &layer.change_id)?;
            let base = if i == 0 {
                base_bookmark.clone()
            } else {
                layers[i - 1].bookmark.clone()
            };
            targets.push(ForgeTarget {
                bookmark: layer.bookmark.clone(),
                base,
                title: layer.title.clone(),
                body: layer.body.clone(),
            });
        }

        drop(write);

        // Push the whole set first so every PR base and head exists.
        let names: Vec<&str> = targets.iter().map(|t| t.bookmark.as_str()).collect();
        let mut message = self.git_push_bookmarks(&names)?;

        let layers: Vec<_> = targets
            .iter()
            .zip(changes)
            .map(|(target, change)| forge.submit_layer(self, target, &change.commit_id.id))
            .collect();

        let mut linked = false;
        if let Some(outcome) = forge.link(&targets, &layers) {
            linked = outcome.is_linked();
            append_message(&mut message, &outcome.into_message());
        }

        let open_urls = forge.open_urls(&layers, linked);
        Ok(StackedPrResult {
            layers,
            message,
            open_urls,
        })
    }

    fn validate_stack(
        &self,
        layers: &[SubmitStackLayer],
        single_pull: bool,
    ) -> JayResult<Vec<ChangeInfo>> {
        let changes = self.resolve_stack_changes(layers)?;
        validate_stack_changes(&changes)?;
        if single_pull && let [tip] = changes.as_slice() {
            self.stack_changes("trunk()", &tip.commit_id.id)?;
        }
        self.ensure_bookmarks_unclaimed(layers)?;
        Ok(changes)
    }

    // An edited name may already belong to another change (worst case: trunk); reject instead of silently retargeting it.
    fn ensure_bookmarks_unclaimed(&self, layers: &[SubmitStackLayer]) -> JayResult<()> {
        let bookmarks = self.list_bookmarks()?;
        if let Some((layer, existing)) = layers.iter().find_map(|layer| {
            bookmarks
                .iter()
                .find(|bookmark| {
                    bookmark.name == layer.bookmark
                        && !self.bookmark_targets_change(bookmark, &layer.change_id)
                })
                .map(|bookmark| (layer, bookmark))
        }) {
            let owner = if existing.is_conflicted {
                "a conflicted change".to_owned()
            } else {
                let remote_owner = self
                    .remote_bookmark_change_id(&existing.name, &self.default_remote())
                    .filter(|change| !change.is_empty() && change != &layer.change_id);
                let local_owner = (existing.has_local_target
                    && !existing.is_deleted
                    && existing.change_id.as_str() != layer.change_id)
                    .then(|| existing.change_id.id.clone());
                remote_owner.or(local_owner).map_or_else(
                    || "another local or remote change".to_owned(),
                    |change| format!("change {change}"),
                )
            };
            return Err(JayError::Internal {
                message: format!(
                    "Bookmark \"{}\" already belongs to {owner}; choose a different bookmark for change {}.",
                    layer.bookmark, layer.change_id
                ),
            });
        }
        Ok(())
    }

    fn resolve_stack_changes(&self, layers: &[SubmitStackLayer]) -> JayResult<Vec<ChangeInfo>> {
        layers
            .iter()
            .map(|layer| {
                let mut matches = self.log(&layer.change_id)?;
                if matches.len() != 1 || matches[0].change_id.id != layer.change_id {
                    return Err(JayError::Internal {
                        message: "The stack changed since preview. Refresh it before submitting."
                            .to_owned(),
                    });
                }
                Ok(matches.pop().expect("exactly one stack change"))
            })
            .collect()
    }

    fn bookmark_targets_change(&self, bookmark: &BookmarkInfo, change_id: &str) -> bool {
        if bookmark.is_conflicted {
            return false;
        }
        let local_active = bookmark.has_local_target && !bookmark.is_deleted;
        if local_active && bookmark.change_id.as_str() != change_id {
            return false;
        }
        let remote_change = self.remote_bookmark_change_id(&bookmark.name, &self.default_remote());
        if remote_change
            .as_deref()
            .is_some_and(|remote_change| remote_change != change_id)
        {
            return false;
        }
        local_active || remote_change.as_deref() == Some(change_id)
    }
}

fn append_message(message: &mut String, extra: &str) {
    if extra.is_empty() {
        return;
    }
    if !message.is_empty() {
        message.push('\n');
    }
    message.push_str(extra);
}
