use std::collections::BTreeMap;

use futures::{StreamExt as _, TryStreamExt as _, future, stream};
use jj_server_proto::backend::{
    ReadFileRequest, ReadSymlinkRequest, ReadTreeRequest, tree_value::Value,
};

use super::ServerWorkspace;
use crate::file_display::bytes_to_display;
use crate::{ChangeDetail, DiffContent, DiffHunk, HunkType, JayError, JayResult};

/// Each directory or file reads its old and new side together, so this keeps at most 8 requests in flight and bounds how many 8 MB files are held at once.
const PAIR_WINDOW: usize = 4;

type Entries = BTreeMap<String, Value>;
type Sides = (Option<Value>, Option<Value>);

impl ServerWorkspace {
    pub(crate) fn detail(&self, rev: &str, with_content: bool) -> JayResult<ChangeDetail> {
        let info = self.selected(rev)?;
        let diff = self.run(async {
            let files = self.changed_files(&info.commit_id.id, None).await?;
            if !with_content {
                return Ok(files
                    .into_iter()
                    .map(|(path, sides)| summary(path, &sides))
                    .collect::<Vec<_>>());
            }
            stream::iter(files)
                .map(|(path, sides)| self.hunk(path, sides))
                .buffered(PAIR_WINDOW)
                .try_collect::<Vec<_>>()
                .await
        })?;
        Ok(ChangeDetail {
            info,
            diff,
            renames_pending: false,
        })
    }

    pub(crate) fn file(&self, rev: &str, path: &str) -> JayResult<DiffHunk> {
        let info = self.selected(rev)?;
        self.run(async {
            let sides = self
                .changed_files(&info.commit_id.id, Some(path))
                .await?
                .remove(path)
                .ok_or_else(|| JayError::internal(format!("No change to {path}")))?;
            self.hunk(path.to_owned(), sides).await
        })
    }

    async fn hunk(&self, path: String, sides: Sides) -> JayResult<DiffHunk> {
        let mut hunk = summary(path, &sides);
        let (old, new) = future::join(
            self.content(&hunk.path, sides.0),
            self.content(&hunk.path, sides.1),
        )
        .await;
        (hunk.old, hunk.new) = (old?, new?);
        Ok(hunk)
    }

    async fn changed_files(
        &self,
        id: &str,
        filter: Option<&str>,
    ) -> JayResult<BTreeMap<String, Sides>> {
        let commit = self
            .commit(hex::decode(id).map_err(JayError::internal)?)
            .await?;
        let mut result = BTreeMap::new();
        if commit.parent_commit_ids.is_empty() {
            return Ok(result);
        }
        let [after] = commit.root_tree_id.as_slice() else {
            return Err(JayError::refused(
                "Cannot show a conflicted JJ Server root tree.",
            ));
        };
        let mut parent_tree = None;
        for parent in commit.parent_commit_ids {
            let c = self.commit(parent).await?;
            let [tree] = c.root_tree_id.as_slice() else {
                return Err(JayError::refused(
                    "Cannot show a conflicted JJ Server parent tree.",
                ));
            };
            if parent_tree.as_ref().is_some_and(|other| other != tree) {
                return Err(JayError::refused(
                    "The JJ Server merge has multiple parent trees. A merged-parent diff is unavailable.",
                ));
            }
            parent_tree = Some(tree.clone());
        }
        let mut dirs = vec![(String::new(), parent_tree, Some(after.clone()))];
        while !dirs.is_empty() {
            let level = std::mem::take(&mut dirs);
            let reads = stream::iter(level.into_iter().filter(|(_, old, new)| old != new))
                .map(|(dir, old, new)| async move {
                    let (old, new) =
                        future::join(self.entries(&dir, old), self.entries(&dir, new)).await;
                    Ok::<_, JayError>((dir, old?, new?))
                })
                .buffered(PAIR_WINDOW);
            futures::pin_mut!(reads);
            while let Some((dir, old, new)) = reads.try_next().await? {
                let mut entries: BTreeMap<String, Sides> = BTreeMap::new();
                for (name, value) in old {
                    entries.entry(name).or_default().0 = Some(value);
                }
                for (name, value) in new {
                    entries.entry(name).or_default().1 = Some(value);
                }
                for (name, (mut old, mut new)) in entries {
                    let path = if dir.is_empty() {
                        name
                    } else {
                        format!("{dir}/{name}")
                    };
                    if old == new
                        || filter.is_some_and(|target| {
                            target != path
                                && !target
                                    .strip_prefix(&path)
                                    .is_some_and(|s| s.starts_with('/'))
                        })
                    {
                        continue;
                    }
                    let old_tree = take_directory(&mut old);
                    let new_tree = take_directory(&mut new);
                    if old_tree.is_some() || new_tree.is_some() {
                        dirs.push((path.clone(), old_tree, new_tree));
                    }
                    if old.is_some() || new.is_some() {
                        result.insert(path, (old, new));
                    }
                }
            }
        }
        Ok(result)
    }

    async fn entries(&self, path: &str, tree: Option<Vec<u8>>) -> JayResult<Entries> {
        let mut entries = Entries::new();
        let Some(tree_id) = tree else {
            return Ok(entries);
        };
        let mut client = self.backend().await?;
        let mut page = String::new();
        loop {
            let response = client
                .read_tree(self.request(ReadTreeRequest {
                    project_id: self.project_id.clone(),
                    tree_id: tree_id.clone(),
                    path: path.to_owned(),
                    page_size: 1024,
                    page_token: page.clone(),
                })?)
                .await
                .map_err(JayError::internal)?
                .into_inner();
            for e in response.entries {
                if e.name.is_empty() || e.name.contains('/') || e.name == "." || e.name == ".." {
                    return Err(JayError::internal("Invalid JJ Server tree entry"));
                }
                entries.insert(
                    e.name,
                    e.value
                        .and_then(|v| v.value)
                        .ok_or_else(|| JayError::internal("Missing JJ Server tree value"))?,
                );
            }
            if response.next_page_token.is_empty() {
                break;
            }
            if response.next_page_token <= page {
                return Err(JayError::internal("Invalid JJ Server tree page"));
            }
            page = response.next_page_token;
        }
        Ok(entries)
    }

    async fn content(&self, path: &str, value: Option<Value>) -> JayResult<DiffContent> {
        const LIMIT: u64 = 8 * 1024 * 1024;
        let Some(value) = value else {
            return Ok(DiffContent::default());
        };
        let text = match value {
            Value::File(file) => {
                if file.size_bytes.is_some_and(|s| s > LIMIT) {
                    return Ok(DiffContent::new(Some("<file too large>".to_owned()), None));
                }
                let mut stream = self
                    .backend()
                    .await?
                    .read_file(self.request(ReadFileRequest {
                        project_id: self.project_id.clone(),
                        file_id: file.id,
                        path: path.to_owned(),
                        offset: 0,
                        max_bytes: LIMIT + 1,
                    })?)
                    .await
                    .map_err(JayError::internal)?
                    .into_inner();
                let mut bytes = Vec::new();
                while let Some(chunk) = stream.message().await.map_err(JayError::internal)? {
                    if bytes.len() + chunk.chunk.len() > LIMIT as usize {
                        return Ok(DiffContent::new(Some("<file too large>".to_owned()), None));
                    }
                    bytes.extend(chunk.chunk);
                }
                bytes_to_display(&bytes)
            }
            Value::SymlinkId(id) => format!(
                "symlink -> {}",
                self.backend()
                    .await?
                    .read_symlink(self.request(ReadSymlinkRequest {
                        project_id: self.project_id.clone(),
                        symlink_id: id,
                        path: path.to_owned()
                    })?)
                    .await
                    .map_err(JayError::internal)?
                    .into_inner()
                    .target
            ),
            Value::GitSubmoduleId(id) => format!("<git submodule {}>", hex::encode(id)),
            Value::ConflictId(_) => "<conflict>".to_owned(),
            Value::TreeId(_) => return Err(JayError::internal("Expected a file")),
        };
        Ok(DiffContent::new(Some(text), None))
    }
}

fn take_directory(value: &mut Option<Value>) -> Option<Vec<u8>> {
    if matches!(value, Some(Value::TreeId(_)))
        && let Some(Value::TreeId(id)) = value.take()
    {
        Some(id)
    } else {
        None
    }
}

fn summary(path: String, sides: &Sides) -> DiffHunk {
    let identity = |side: &Option<Value>| match side {
        None => String::new(),
        Some(Value::File(file)) => format!("file:{}:{}", file.executable, hex::encode(&file.id)),
        Some(Value::SymlinkId(id)) => format!("link:{}", hex::encode(id)),
        Some(Value::GitSubmoduleId(id)) => format!("submodule:{}", hex::encode(id)),
        Some(Value::ConflictId(id)) => format!("conflict:{}", hex::encode(id)),
        Some(Value::TreeId(id)) => format!("tree:{}", hex::encode(id)),
    };
    DiffHunk {
        path,
        old_path: None,
        old: DiffContent::default(),
        new: DiffContent::default(),
        hunk_type: match sides {
            (None, _) => HunkType::Added,
            (_, None) => HunkType::Removed,
            _ => HunkType::Modified,
        },
        supports_conflict_editor: false,
        supports_file_editor: false,
        review_identity: format!("{}/{}", identity(&sides.0), identity(&sides.1)),
        projection: None,
        matches_source: false,
    }
}

#[cfg(test)]
mod tests;
