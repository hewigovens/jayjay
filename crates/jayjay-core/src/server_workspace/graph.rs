use std::collections::{HashMap, HashSet};

use futures::{StreamExt as _, TryStreamExt as _, stream};
use jj_lib::hex_util::encode_reverse_hex;
use jj_server_proto::backend::{Commit, ReadCommitRequest};
use jj_server_proto::op_store::{
    ReadOperationRequest, ReadViewRequest, View, op_store_service_client::OpStoreServiceClient,
};

use super::{MAX_GRPC_MESSAGE_BYTES, ServerWorkspace};
use crate::{
    ChangeInfo, ChangeVersion, CommitAuthor, EdgeType, GraphEdge, GraphEntry, JayError, JayResult,
    NewChangeEligibility, ShortId,
};

impl ServerWorkspace {
    pub(crate) fn log_graph(&self, revset: &str) -> JayResult<Vec<GraphEntry>> {
        let entries = self.run(self.graph_at_head(revset))?;
        self.graph.lock().unwrap().clone_from(&entries);
        Ok(entries)
    }

    pub(crate) fn log(&self, revset: &str) -> JayResult<Vec<ChangeInfo>> {
        Ok(self
            .run(self.graph_at_head(revset))?
            .into_iter()
            .map(|entry| entry.change)
            .collect())
    }

    async fn graph_at_head(&self, revset: &str) -> JayResult<Vec<GraphEntry>> {
        let revset = self.expanded_revset(revset)?;
        let log = self.query_log(&revset).await?;
        let view = self.view(&log.operation_id).await?;
        let commits: Vec<_> = stream::iter(log.resolved_commit_ids)
            .map(|id| async move {
                self.commit(hex::decode(id).map_err(JayError::internal)?)
                    .await
            })
            .buffered(8)
            .try_collect()
            .await?;
        let visible: HashSet<_> = commits.iter().map(|c| hex::encode(&c.commit_id)).collect();
        let mut trees: HashMap<_, _> = commits
            .iter()
            .map(|c| (c.commit_id.clone(), c.root_tree_id.clone()))
            .collect();
        let indirect = self
            .hidden_parents(&commits, &visible, &mut trees, &revset, &log.operation_id)
            .await?;
        let mut seen = HashSet::new();
        let divergent: HashSet<_> = commits
            .iter()
            .filter_map(|c| (!seen.insert(&c.change_id)).then_some(&c.change_id))
            .collect();
        let mut names_by_commit: HashMap<_, _> = commits
            .iter()
            .map(|c| (c.commit_id.as_slice(), (Vec::new(), Vec::new())))
            .collect();
        for (name, target) in view.local_bookmarks {
            for term in target.adds {
                if let Some((bookmarks, _)) = names_by_commit.get_mut(term.commit_id.as_slice()) {
                    bookmarks.push(name.clone());
                }
            }
        }
        for (name, id) in view.wc_commit_ids {
            if name != self.name
                && let Some((_, workspaces)) = names_by_commit.get_mut(id.as_slice())
            {
                workspaces.push(name);
            }
        }
        Ok(commits
            .iter()
            .map(|commit| {
                GraphEntry::from_server_commit(
                    commit,
                    names_by_commit
                        .remove(commit.commit_id.as_slice())
                        .unwrap_or_default(),
                    &log.wc_commit_id,
                    divergent.contains(&commit.change_id),
                    &trees,
                    graph_edges(&commit.parent_commit_ids, &visible, &indirect),
                )
            })
            .collect())
    }

    async fn hidden_parents(
        &self,
        commits: &[Commit],
        visible: &HashSet<String>,
        trees: &mut HashMap<Vec<u8>, Vec<Vec<u8>>>,
        revset: &str,
        operation: &str,
    ) -> JayResult<HashMap<Vec<u8>, Vec<String>>> {
        let mut hidden = HashMap::new();
        for (index, commit) in commits.iter().enumerate() {
            for parent in &commit.parent_commit_ids {
                if !trees.contains_key(parent) {
                    let (need_tree, need_edges) = hidden.entry(parent).or_insert((false, false));
                    *need_tree |= commit.parent_commit_ids.len() == 1;
                    *need_edges |= index + 1 < commits.len();
                }
            }
        }
        let mut indirect = HashMap::new();
        let mut boundary = stream::iter(hidden)
            .map(|(parent, (need_tree, need_edges))| {
                async move {
                    let id = hex::encode(parent);
                    let tree = if need_tree {
                        Some(self.commit(parent.clone()).await?.root_tree_id)
                    } else {
                        None
                    };
                    let nearest = if need_edges {
                        let ancestors = format!("heads(ancestors({id}) & ({revset}))");
                        let result = self.query_log(&ancestors).await?;
                        if result.operation_id != operation {
                            return Err(JayError::internal("The JJ Server operation changed while loading the graph. Refresh to try again."));
                        }
                        result.resolved_commit_ids
                    } else {
                        Vec::new()
                    };
                    Ok((parent, tree, nearest))
                }
            })
            .buffer_unordered(8);
        while let Some((parent, tree, nearest)) = boundary.try_next().await? {
            if let Some(tree) = tree {
                trees.insert(parent.clone(), tree);
            }
            indirect.insert(
                parent.clone(),
                nearest
                    .into_iter()
                    .filter(|id| visible.contains(id))
                    .collect::<Vec<_>>(),
            );
        }
        Ok(indirect)
    }

    pub(super) fn selected(&self, rev: &str) -> JayResult<ChangeInfo> {
        let cached = self
            .graph
            .lock()
            .unwrap()
            .iter()
            .map(|entry| &entry.change)
            .find(|c| {
                c.commit_id.id == rev
                    || c.selection_revision() == rev
                    || rev == "@" && c.is_working_copy
            })
            .cloned();
        if let Some(change) = cached {
            return Ok(change);
        }
        let mut changes = self.log(rev)?;
        if changes.len() == 1 {
            Ok(changes.remove(0))
        } else {
            Err(JayError::RevNotFound {
                rev: rev.to_owned(),
            })
        }
    }

    pub(super) async fn commit(&self, id: Vec<u8>) -> JayResult<Commit> {
        let request = self.request(ReadCommitRequest {
            project_id: self.project_id.clone(),
            commit_id: id,
        })?;
        self.backend()
            .await?
            .read_commit(request)
            .await
            .map_err(JayError::internal)?
            .into_inner()
            .commit
            .ok_or_else(|| JayError::internal("Missing JJ Server commit"))
    }

    async fn view(&self, operation: &str) -> JayResult<View> {
        let mut client = OpStoreServiceClient::new(self.channel().await?)
            .max_decoding_message_size(MAX_GRPC_MESSAGE_BYTES);
        let op = client
            .read_operation(self.request(ReadOperationRequest {
                repo_id: self.repo_id.clone(),
                operation_id: hex::decode(operation).map_err(JayError::internal)?,
            })?)
            .await
            .map_err(JayError::internal)?
            .into_inner()
            .operation
            .ok_or_else(|| JayError::internal("Missing JJ Server operation"))?;
        client
            .read_view(self.request(ReadViewRequest {
                repo_id: self.repo_id.clone(),
                view_id: op.view_id,
            })?)
            .await
            .map_err(JayError::internal)?
            .into_inner()
            .view
            .ok_or_else(|| JayError::internal("Missing JJ Server view"))
    }
}

trait ServerGraphEntry {
    fn from_server_commit(
        commit: &Commit,
        names: (Vec<String>, Vec<String>),
        working_copy_id: &str,
        is_divergent: bool,
        trees: &HashMap<Vec<u8>, Vec<Vec<u8>>>,
        edges: Vec<GraphEdge>,
    ) -> Self;
}

impl ServerGraphEntry for GraphEntry {
    fn from_server_commit(
        commit: &Commit,
        (mut bookmarks, mut workspaces): (Vec<String>, Vec<String>),
        working_copy_id: &str,
        is_divergent: bool,
        trees: &HashMap<Vec<u8>, Vec<Vec<u8>>>,
        edges: Vec<GraphEdge>,
    ) -> Self {
        let id = hex::encode(&commit.commit_id);
        let is_working_copy = id == working_copy_id;
        let author = commit.author.clone().unwrap_or_default();
        bookmarks.sort();
        bookmarks.dedup();
        workspaces.sort();
        Self {
            edges,
            change: ChangeInfo {
                change_id: ShortId::new(encode_reverse_hex(&commit.change_id), 8),
                commit_id: ShortId::new(id, 8),
                description: commit.description.clone(),
                author: CommitAuthor::new(
                    author.name,
                    author.email,
                    author.timestamp.unwrap_or_default().millis_since_epoch,
                ),
                committed_at_millis: commit
                    .committer
                    .as_ref()
                    .and_then(|s| s.timestamp.as_ref())
                    .map_or(0, |t| t.millis_since_epoch),
                co_authors: vec![],
                parents: commit.parent_commit_ids.iter().map(hex::encode).collect(),
                bookmarks,
                tags: vec![],
                workspaces,
                is_working_copy,
                has_conflict: commit.root_tree_id.len() > 1,
                is_empty: commit.parent_commit_ids.is_empty()
                    || commit.parent_commit_ids.len() == 1
                        && trees
                            .get(&commit.parent_commit_ids[0])
                            .is_some_and(|t| *t == commit.root_tree_id),
                is_immutable: true,
                version: if is_divergent {
                    ChangeVersion::Divergent
                } else {
                    ChangeVersion::Unique
                },
                has_immutable_parent: true,
                new_change: NewChangeEligibility::default(),
            },
        }
    }
}

fn graph_edges(
    parents: &[Vec<u8>],
    visible: &HashSet<String>,
    indirect: &HashMap<Vec<u8>, Vec<String>>,
) -> Vec<GraphEdge> {
    let mut edges = Vec::new();
    let mut targets: HashSet<_> = parents.iter().map(hex::encode).collect();
    for parent in parents {
        let target = hex::encode(parent);
        if visible.contains(&target) {
            edges.push(GraphEdge {
                target,
                edge_type: EdgeType::Direct,
            });
        } else if let Some(nearest) = indirect.get(parent).filter(|ids| !ids.is_empty()) {
            edges.extend(
                nearest
                    .iter()
                    .filter(|id| targets.insert((*id).clone()))
                    .map(|id| GraphEdge {
                        target: id.clone(),
                        edge_type: EdgeType::Indirect,
                    }),
            );
        } else {
            edges.push(GraphEdge {
                target,
                edge_type: EdgeType::Missing,
            });
        }
    }
    edges
}

#[cfg(test)]
mod tests;
