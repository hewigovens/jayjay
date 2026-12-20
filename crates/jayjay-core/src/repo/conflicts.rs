use std::path::Path;

use futures::StreamExt as _;
use jj_lib::backend::{MergedTreeValueExt as _, TreeValue};
use jj_lib::conflicts::{
    MaterializedTreeValue, choose_materialized_conflict_marker_len,
    materialize_merge_result_to_bytes, materialize_tree_value, update_from_content,
};
use jj_lib::dsl_util::format_string;
use jj_lib::hex_util::encode_reverse_hex;
use jj_lib::merged_tree_builder::MergedTreeBuilder;
use jj_lib::object_id::ObjectId as _;
use jj_lib::repo::Repo as _;
use jj_lib::settings::UserSettings;

use super::Repo;
use crate::file_display::{MAX_DIFF_BYTES, bytes_to_display};
use crate::repo::support::{block_on, block_on_result, short_change_id, short_commit_id};
use crate::types::*;

pub(super) use self::content::materialized_conflict_supports_editor;
use self::content::{
    conflict_fingerprint, conflict_materialize_options, conflict_supports_editor,
    conflict_total_bytes, display_conflict_term,
};

mod content;
mod labels;

impl Repo {
    /// List conflicted files for a revision.
    pub fn resolve_list(&self, rev: &str) -> JayResult<Vec<String>> {
        let repo = self.get_repo();
        let commit = self.resolve_commit(&repo, rev)?;
        block_on(commit.tree().conflicts().collect::<Vec<_>>())
            .into_iter()
            .map(|(path, value)| {
                value.map_err(|error| JayError::Internal {
                    message: format!("read conflict {}: {error}", path.as_internal_file_string()),
                })?;
                Ok(path.as_internal_file_string().to_owned())
            })
            .collect()
    }

    pub(super) fn conflict_summaries(&self, rev: &str) -> JayResult<Vec<(String, bool)>> {
        let repo = self.get_repo();
        let commit = self.resolve_commit(&repo, rev)?;
        let tree = commit.tree();
        block_on(tree.conflicts().collect::<Vec<_>>())
            .into_iter()
            .map(|(path, value)| {
                let value = value.map_err(|error| JayError::Internal {
                    message: format!("read conflict {}: {error}", path.as_internal_file_string()),
                })?;
                let path_string = path.as_internal_file_string().to_owned();
                let supported = conflict_supports_editor(repo.store(), path.as_ref(), &value)?;
                Ok((path_string, supported))
            })
            .collect()
    }

    /// Resolve a conflicted file using a named tool (e.g. ":ours", ":theirs", or an editor).
    pub fn resolve_with_tool(&self, rev: &str, path: &str, tool: &str) -> JayResult<()> {
        self.run_resolve(rev, &["--tool", tool], path)
    }

    pub fn resolve_with_merge_editor(&self, rev: &str, path: &str) -> JayResult<()> {
        self.run_resolve(rev, &[], path)
    }

    /// `None` for jj's built-in tools and JayJay, which have their own actions.
    pub fn merge_editor_name(&self) -> Option<String> {
        merge_editor_name(self.get_repo().settings())
    }

    fn run_resolve(&self, rev: &str, tool_args: &[&str], path: &str) -> JayResult<()> {
        let _write = self.write_guard()?;
        let rev = self.snapshot_and_follow_one(rev)?;
        let fileset = format!("root-file:{}", format_string(path));
        let mut args = vec!["resolve", "-r", &rev];
        args.extend_from_slice(tool_args);
        args.extend(["--", &fileset]);
        let output = self.run_jj_output(&args)?;
        // A tool closed without saving leaves the conflict, which jj reports as a failure.
        if !output.status.success()
            && Self::stderr_text(&output).contains("unchanged or empty after the editor quit")
        {
            return Ok(());
        }
        self.ensure_success(&output, "command failed")?;
        self.reload()
    }

    /// Load a file conflict for editing inside the current repository window.
    pub fn conflict_editor(&self, rev: &str, path: &str) -> JayResult<ConflictEditorData> {
        let repo = self.get_repo();
        let commit = self.resolve_commit(&repo, rev)?;
        let is_working_copy = self.is_working_copy_commit(&repo, &commit);
        // Only editing the working-copy change warrants a snapshot; loading an ancestor's conflict must not create operations.
        let (repo, commit) = if is_working_copy {
            self.refresh_working_copy()?;
            let repo = self.get_repo();
            let commit = self.working_copy_commit(&repo)?;
            (repo, commit)
        } else {
            (repo, commit)
        };
        let repo_path = self.parse_repo_path(path)?;
        let tree = commit.tree();
        let value = block_on_result(
            &format!("read conflict {path}"),
            tree.path_value(repo_path.as_ref()),
        )?;
        let inherited_from = commit.parent_ids().iter().find_map(|id| {
            let parent = repo.store().get_commit(id).ok()?;
            if !parent.has_conflict() {
                return None;
            }
            let previous = block_on(parent.tree().path_value(repo_path.as_ref())).ok()?;
            if previous != value {
                return None;
            }
            Some(match Self::change_version(repo.as_ref(), &parent).ok()? {
                ChangeVersion::Unique => short_change_id(repo.as_ref(), &parent),
                _ => short_commit_id(repo.as_ref(), &parent),
            })
        });
        let materialized = block_on_result(
            &format!("materialize conflict {path}"),
            materialize_tree_value(repo.store(), repo_path.as_ref(), value, tree.labels()),
        )?;
        let is_text = materialized_conflict_supports_editor(&materialized);
        let MaterializedTreeValue::FileConflict(file) = materialized else {
            return Err(JayError::Internal {
                message: format!("{path} is not an editable file conflict"),
            });
        };

        let marker_length = choose_materialized_conflict_marker_len(&file.contents);
        let total_bytes = conflict_total_bytes(&file.contents);
        let options = conflict_materialize_options(marker_length);
        let result = if total_bytes > MAX_DIFF_BYTES {
            format!("<conflict too large to edit (over {MAX_DIFF_BYTES} bytes)>")
        } else {
            bytes_to_display(&materialize_merge_result_to_bytes(
                &file.contents,
                &file.labels,
                &options,
            ))
        };
        let hunks = if is_text {
            crate::merge_editor::merge_editor_hunks(&file.contents, &options, &result)
        } else {
            Vec::new()
        };

        let side = |content, label, base| {
            labels::side(
                &repo,
                display_conflict_term(content, total_bytes),
                label,
                base,
            )
        };
        Ok(ConflictEditorData {
            path: path.to_owned(),
            is_working_copy,
            change_id: encode_reverse_hex(commit.change_id().as_bytes()),
            inherited_from,
            conflict_id: conflict_fingerprint(&file.unsimplified_ids),
            left: side(file.contents.get_add(0), file.labels.get_add(0), false),
            base: side(file.contents.get_remove(0), file.labels.get_remove(0), true),
            right: side(file.contents.get_add(1), file.labels.get_add(1), false),
            result,
            marker_length: marker_length as u32,
            side_count: file.contents.num_sides() as u32,
            is_text,
            hunks,
        })
    }

    /// Parse the edited marker text with jj's own conflict parser and rewrite the selected change.
    pub fn apply_conflict_editor(
        &self,
        rev: &str,
        data: &ConflictEditorData,
        content: &str,
    ) -> JayResult<()> {
        let _write = self.write_guard()?;
        let path = data.path.as_str();
        if !data.is_text {
            return Err(JayError::internal(format!(
                "{path} is not an editable text conflict"
            )));
        }
        self.refresh_working_copy()?;
        let repo = self.get_repo();
        let commit = if data.is_working_copy {
            self.working_copy_commit(&repo)?
        } else {
            self.resolve_current_commit(&repo, rev)?
        };
        if encode_reverse_hex(commit.change_id().as_bytes()) != data.change_id {
            return Err(JayError::ConflictEditorStale {
                path: path.to_owned(),
            });
        }
        self.ensure_commit_mutable(&repo, &commit, rev)?;

        let repo_path = self.parse_repo_path(path)?;
        let tree = commit.tree();
        let current_value = block_on_result(
            &format!("read conflict {path}"),
            tree.path_value(repo_path.as_ref()),
        )?;
        let materialized = block_on_result(
            &format!("materialize conflict {path}"),
            materialize_tree_value(
                repo.store(),
                repo_path.as_ref(),
                current_value.clone(),
                tree.labels(),
            ),
        )?;
        let MaterializedTreeValue::FileConflict(file) = materialized else {
            return Err(JayError::ConflictEditorStale {
                path: path.to_owned(),
            });
        };
        // If the sides changed since load, applying the stale marker text would silently discard the incoming side.
        if conflict_fingerprint(&file.unsimplified_ids) != data.conflict_id {
            return Err(JayError::ConflictEditorStale {
                path: path.to_owned(),
            });
        }
        let new_file_ids = block_on_result(
            &format!("update conflict {path}"),
            update_from_content(
                &file.unsimplified_ids,
                repo.store(),
                repo_path.as_ref(),
                content.as_bytes(),
                data.marker_length as usize,
            ),
        )?;
        let new_value = match new_file_ids.into_resolved() {
            Ok(Some(id)) => {
                if let (Some(executable), Some(copy_id)) = (file.executable, file.copy_id.clone()) {
                    jj_lib::merge::Merge::normal(TreeValue::File {
                        id,
                        executable,
                        copy_id,
                    })
                } else {
                    let expanded_ids = file
                        .unsimplified_ids
                        .map(|old_id| old_id.as_ref().map(|_| id.clone()));
                    current_value.with_new_file_ids(&expanded_ids)
                }
            }
            Ok(None) => jj_lib::merge::Merge::absent(),
            Err(new_file_ids) => current_value.with_new_file_ids(&new_file_ids),
        };
        let mut builder = MergedTreeBuilder::new(tree);
        builder
            .set_or_remove_merge(repo_path, new_value)
            .map_err(|_| JayError::ConflictEditorStale {
                path: path.to_owned(),
            })?;
        let new_tree = block_on_result("write conflict resolution", builder.write_tree())?;
        self.rewrite_existing_commit_with_tree(
            repo,
            commit,
            "resolve conflict in JayJay",
            true,
            "rewrite conflict resolution",
            |_, _| Ok(new_tree),
        )
    }

    /// Resolve a file by accepting "ours" (side #1).
    pub fn resolve_use_ours(&self, rev: &str, path: &str) -> JayResult<()> {
        self.resolve_with_tool(rev, path, ":ours")
    }

    /// Resolve a file by accepting "theirs" (side #2).
    pub fn resolve_use_theirs(&self, rev: &str, path: &str) -> JayResult<()> {
        self.resolve_with_tool(rev, path, ":theirs")
    }
}

fn merge_editor_name(settings: &UserSettings) -> Option<String> {
    let program = match settings.get_string("ui.merge-editor") {
        Ok(line) => line.split_whitespace().next()?.to_owned(),
        Err(_) => ["ui.merge-editor", "ui.merge-editor.command"]
            .into_iter()
            .find_map(|key| settings.get::<Vec<String>>(key).ok()?.into_iter().next())?,
    };
    let name = Path::new(&program).file_stem()?.to_str()?;
    (!name.starts_with(':') && name != "jayjay").then(|| name.to_owned())
}

#[cfg(test)]
mod tests;
