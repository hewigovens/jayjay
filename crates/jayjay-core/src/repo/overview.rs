use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use jj_lib::backend::CommitId;
use jj_lib::commit::Commit;
use jj_lib::object_id::ObjectId;
use jj_lib::repo::ReadonlyRepo;

use super::Repo;
use super::support::{
    block_on, block_on_result, on_worker_stack, short_change_id, short_commit_id,
};
use crate::overview::{OverviewSnapshot, overview_groups};
use crate::types::*;

impl Repo {
    pub fn overview_snapshot(&self) -> JayResult<OverviewSnapshot> {
        let repo = block_on_result(
            "load overview",
            self.get_repo()
                .loader()
                .load_at_head(Some(&self.workspace_name)),
        )?;
        self.set_repo(repo.clone());
        let workspaces = self.workspace_list_at(&repo)?;
        let mut overview = on_worker_stack(|| self.overview_of(&repo))?;
        let stale: HashSet<_> = workspaces
            .iter()
            .filter(|ws| ws.is_stale)
            .map(|ws| &ws.name)
            .collect();
        for lane in &mut overview.lanes {
            let warnings = lane
                .workspaces
                .iter()
                .filter(|ws| stale.contains(&ws.name))
                .map(|ws| jayjay_i18n::overview::stale_workspace(&ws.name));
            lane.attention.splice(..0, warnings);
        }
        Ok(OverviewSnapshot {
            groups: overview_groups(&overview),
            workspaces,
            overview,
        })
    }

    pub fn overview(&self) -> JayResult<Overview> {
        Ok(self.overview_snapshot()?.overview)
    }

    fn overview_of(&self, repo: &Arc<ReadonlyRepo>) -> JayResult<Overview> {
        let ordered = self.revset_commits(repo, "mutable()")?;
        let mutable: HashSet<CommitId> = ordered.iter().cloned().collect();
        let mut mutable_children: HashMap<CommitId, u32> = HashMap::new();
        let mut commits: HashMap<CommitId, Commit> = HashMap::new();
        for id in &ordered {
            let commit = self.commit(repo, id)?;
            for parent in commit.parent_ids() {
                if mutable.contains(parent) {
                    *mutable_children.entry(parent.clone()).or_default() += 1;
                }
            }
            commits.insert(id.clone(), commit);
        }

        let trunk_ids = self.revset_commit_ids(repo, "trunk()");
        let trunk_ancestors = self.evaluate_revset(repo, "::trunk()")?;
        let on_trunk = trunk_ancestors.containing_fn();
        let mut workspaces_by_commit: HashMap<CommitId, Vec<String>> = HashMap::new();
        for (name, id) in repo.view().wc_commit_ids() {
            workspaces_by_commit
                .entry(id.clone())
                .or_default()
                .push(name.as_str().to_owned());
        }

        let mut assigned: HashSet<CommitId> = HashSet::new();
        let mut behind_trunk_by_base: HashMap<CommitId, u32> = HashMap::new();
        let mut lanes = Vec::new();
        for head in &ordered {
            if assigned.contains(head) {
                continue;
            }
            let mut chain = vec![head.clone()];
            let mut current = head.clone();
            loop {
                let parents: Vec<&CommitId> = commits[&current]
                    .parent_ids()
                    .iter()
                    .filter(|parent| mutable.contains(*parent))
                    .collect();
                let [parent] = parents[..] else { break };
                if mutable_children.get(parent).copied().unwrap_or(0) != 1
                    || assigned.contains(parent)
                {
                    break;
                }
                chain.push(parent.clone());
                current = parent.clone();
            }
            assigned.extend(chain.iter().cloned());

            let changes: Vec<OverviewChange> = chain
                .iter()
                .map(|id| self.overview_change(repo, &commits[id], &workspaces_by_commit))
                .collect();
            let base_id = commits[&current]
                .parent_ids()
                .first()
                .cloned()
                .ok_or_else(|| JayError::Internal {
                    message: "mutable change without a parent".to_owned(),
                })?;
            let base_commit = match commits.get(&base_id) {
                Some(commit) => commit.clone(),
                None => self.commit(repo, &base_id)?,
            };
            let kind = if trunk_ids.contains(&base_id.hex()) {
                OverviewBaseKind::Trunk
            } else if mutable.contains(&base_id) {
                OverviewBaseKind::Mutable
            } else if block_on(on_trunk(&base_id)).unwrap_or(false) {
                OverviewBaseKind::OlderTrunk
            } else {
                OverviewBaseKind::Other
            };
            let behind_trunk = match kind {
                OverviewBaseKind::OlderTrunk => *behind_trunk_by_base
                    .entry(base_id.clone())
                    .or_insert_with(|| {
                        self.count_revset(repo, &format!("{}..trunk()", base_id.hex()))
                    }),
                _ => 0,
            };
            let base = OverviewBase {
                change_id: short_change_id(&**repo, &base_commit),
                commit_id: short_commit_id(&**repo, &base_commit),
                description: base_commit
                    .description()
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_owned(),
                timestamp_millis: base_commit.committer().timestamp.timestamp.0,
                kind,
                bookmarks: self.commit_bookmarks(repo).names(base_commit.id()),
                behind_trunk,
            };
            let workspaces = changes
                .iter()
                .enumerate()
                .flat_map(|(above, change)| {
                    change.workspaces.iter().map(move |name| OverviewWorkspace {
                        name: name.clone(),
                        is_current: *name == *self.workspace_name.as_str(),
                        changes_above: above as u32,
                    })
                })
                .collect();
            lanes.push(OverviewLane::new(changes, base, workspaces));
        }

        Ok(Overview {
            lanes,
            workspace_count: repo.view().wc_commit_ids().len() as u32,
        })
    }

    fn overview_change(
        &self,
        repo: &Arc<ReadonlyRepo>,
        commit: &Commit,
        workspaces_by_commit: &HashMap<CommitId, Vec<String>>,
    ) -> OverviewChange {
        OverviewChange {
            change_id: short_change_id(&**repo, commit),
            commit_id: short_commit_id(&**repo, commit),
            description: commit.description().lines().next().unwrap_or("").to_owned(),
            full_description: commit.description().trim_end().to_owned(),
            timestamp_millis: commit.committer().timestamp.timestamp.0,
            is_empty: self.commit_emptiness.is_empty(repo, commit),
            has_conflict: commit.has_conflict(),
            bookmarks: self.commit_bookmarks(repo).names(commit.id()),
            workspaces: workspaces_by_commit
                .get(commit.id())
                .cloned()
                .unwrap_or_default(),
        }
    }
}
