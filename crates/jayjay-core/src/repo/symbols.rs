use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::StreamExt as _;
use jj_diff::DiffSpanStyle;
use jj_diff::symbols::{SymbolRole, symbol_language, symbol_occurrences};
use jj_lib::backend::{FileId, TreeValue};
use jj_lib::merged_tree::MergedTree;
use jj_lib::repo::{ReadonlyRepo, Repo as _};
use jj_lib::repo_path::{RepoPath, RepoPathBuf};

use super::Repo;
use super::support::{block_on, block_on_result, on_worker_stack};
use crate::file_display::{MAX_DIFF_BYTES, text_content};
use crate::filesystem::read_to_limit;
use crate::types::*;

/// `load`, or `Store::load` and `store.load` when the text before the name is known.
struct SymbolName<'a> {
    qualifier: Option<&'a str>,
    name: &'a str,
}

impl<'a> SymbolName<'a> {
    fn parse(symbol: &'a str) -> Self {
        let (rest, name) = symbol.rsplit_once(['.', ':']).unwrap_or(("", symbol));
        let qualifier = rest.trim_end_matches(':').rsplit(['.', ':']).next();
        Self {
            qualifier: qualifier.filter(|qualifier| !qualifier.is_empty()),
            name,
        }
    }

    /// Keeps the members of the type or module the qualifier names, or everything when it names neither, as a variable does.
    fn narrow(&self, definitions: &mut Vec<SymbolLocation>) {
        let Some(qualifier) = self.qualifier else {
            return;
        };
        let in_container = |found: &SymbolLocation| found.container.as_deref() == Some(qualifier);
        let in_module = |found: &SymbolLocation| {
            found.container.is_none()
                && found
                    .path
                    .split('/')
                    .any(|part| part.split('.').next() == Some(qualifier))
        };
        if definitions.iter().any(in_container) {
            definitions.retain(in_container);
        } else if definitions.iter().any(in_module) {
            definitions.retain(in_module);
        }
    }
}

struct SourceFile {
    path: RepoPathBuf,
    language: &'static str,
    /// `None` when the file is conflicted.
    id: Option<FileId>,
}

impl Repo {
    /// Definitions and uses of `symbol` in the tree of `rev`, matched by name and syntax. With `from`, the file the symbol was read in, only languages that can call each other are searched. The change's own additions come first.
    pub fn find_symbol(
        &self,
        rev: &str,
        symbol: &str,
        from: Option<&str>,
    ) -> JayResult<SymbolSearch> {
        let symbol = SymbolName::parse(symbol);
        let repo = self.get_repo();
        let tree = self.resolve_commit(&repo, rev)?.tree();
        let from_language = from.and_then(symbol_language).map(language_family);
        let files = source_files(&tree, |language| {
            from_language.is_none_or(|family| family == language_family(language))
        })?;
        let mut found = self.search_files(&repo, &tree, &files, symbol.name)?;

        let changed: HashMap<String, Option<String>> = self
            .show_summary(rev)?
            .diff
            .into_iter()
            .map(|hunk| (hunk.path, hunk.old_path))
            .collect();
        self.mark_added_lines(rev, &changed, &mut found)?;
        self.mark_in_working_copy(&repo, &tree, &mut found)?;
        found.sort_by_cached_key(|found| {
            (
                !found.is_added,
                from != Some(found.path.as_str()),
                !changed.contains_key(&found.path),
                Reverse(from.map_or(0, |from| shared_folders(from, &found.path))),
                found.path.clone(),
                found.line,
            )
        });
        let (mut definitions, references) =
            found.into_iter().partition(|found| found.kind.is_some());
        symbol.narrow(&mut definitions);
        Ok(SymbolSearch {
            definitions,
            references,
        })
    }

    fn search_files(
        &self,
        repo: &Arc<ReadonlyRepo>,
        tree: &MergedTree,
        files: &[SourceFile],
        name: &str,
    ) -> JayResult<Vec<SymbolLocation>> {
        let next = AtomicUsize::new(0);
        let search = || -> JayResult<Vec<SymbolLocation>> {
            let mut found = Vec::new();
            while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                if let Some(source) = self.source_text(repo, tree, file)?
                    && source.contains(name)
                {
                    found.extend(locations(file, &source, name));
                }
            }
            Ok(found)
        };
        let workers = std::thread::available_parallelism().map_or(1, NonZero::get);
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..workers)
                .map(|_| scope.spawn(|| on_worker_stack(search)))
                .collect();
            let mut found = Vec::new();
            for worker in workers {
                found.extend(worker.join().expect("symbol search worker panicked")?);
            }
            Ok(found)
        })
    }

    fn source_text(
        &self,
        repo: &Arc<ReadonlyRepo>,
        tree: &MergedTree,
        file: &SourceFile,
    ) -> JayResult<Option<String>> {
        let Some(id) = &file.id else {
            return self.materialize_path_text(repo, tree, &file.path);
        };
        let (bytes, _) = block_on_result("read source file", async {
            let mut reader = repo.store().read_file(&file.path, id).await?;
            Ok::<_, Box<dyn std::error::Error>>(read_to_limit(&mut reader, MAX_DIFF_BYTES).await?)
        })?;
        Ok(text_content(&bytes).map(str::to_owned))
    }

    fn mark_added_lines(
        &self,
        rev: &str,
        changed: &HashMap<String, Option<String>>,
        found: &mut [SymbolLocation],
    ) -> JayResult<()> {
        let mut added_lines: HashMap<String, HashSet<u32>> = HashMap::new();
        for location in found {
            let Some(old_path) = changed.get(&location.path) else {
                continue;
            };
            if !added_lines.contains_key(&location.path) {
                let hunk = match old_path {
                    Some(old_path) => self.show_file_rename_raw(rev, old_path, &location.path)?,
                    None => self.show_file_raw(rev, &location.path)?,
                };
                added_lines.insert(location.path.clone(), hunk_added_lines(&hunk));
            }
            location.is_added = added_lines[&location.path].contains(&location.line);
        }
        Ok(())
    }

    fn mark_in_working_copy(
        &self,
        repo: &ReadonlyRepo,
        tree: &MergedTree,
        found: &mut [SymbolLocation],
    ) -> JayResult<()> {
        let working_copy = self.working_copy_commit(repo)?.tree();
        let mut same_files: HashMap<String, bool> = HashMap::new();
        for location in found {
            if !same_files.contains_key(&location.path) {
                let path =
                    RepoPath::from_internal_string(&location.path).map_err(JayError::internal)?;
                let value =
                    |tree: &MergedTree| block_on_result("load symbol file", tree.path_value(path));
                same_files.insert(location.path.clone(), value(tree)? == value(&working_copy)?);
            }
            location.is_in_working_copy = same_files[&location.path];
        }
        Ok(())
    }
}

fn source_files(tree: &MergedTree, includes: impl Fn(&str) -> bool) -> JayResult<Vec<SourceFile>> {
    let mut entries = tree.entries();
    on_worker_stack(|| {
        let mut files = Vec::new();
        while let Some((path, value)) = block_on(entries.next()) {
            let Some(language) = symbol_language(path.as_internal_file_string())
                .filter(|language| includes(language))
            else {
                continue;
            };
            let value = value.map_err(JayError::internal)?;
            let id = match value.as_resolved() {
                Some(Some(TreeValue::File { id, .. })) => Some(id.clone()),
                Some(_) => continue,
                None => None,
            };
            files.push(SourceFile { path, language, id });
        }
        Ok(files)
    })
}

fn locations(file: &SourceFile, source: &str, name: &str) -> Vec<SymbolLocation> {
    let lines: Vec<&str> = source.split('\n').collect();
    symbol_occurrences(source, file.language, name)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|found| {
            let kind = match found.role {
                SymbolRole::Definition(kind) => Some(kind),
                SymbolRole::Reference => None,
                SymbolRole::Local => return None,
            };
            Some(SymbolLocation {
                path: file.path.as_internal_file_string().to_owned(),
                line: found.line,
                text: excerpt(lines[found.line as usize - 1], found.column),
                kind,
                container: found.container,
                is_added: false,
                is_in_working_copy: false,
            })
        })
        .collect()
}

/// The whole line, or the part around `column` of one too long to read, which minified code repeats for every match.
fn excerpt(line: &str, column: usize) -> String {
    const LENGTH: usize = 240;
    const BEFORE: usize = 40;
    if line.len() <= LENGTH {
        return line.trim().to_owned();
    }
    let start = line[..column]
        .char_indices()
        .rev()
        .take(BEFORE)
        .last()
        .map_or(column, |(ix, _)| ix);
    let text: String = line[start..].chars().take(LENGTH).collect();
    text.trim().to_owned()
}

fn hunk_added_lines(hunk: &DiffHunk) -> HashSet<u32> {
    let text = |content: &DiffContent| content.content.clone().unwrap_or_default();
    jj_diff::compute_file_diff_full_plain(&hunk.path, &text(&hunk.old), &text(&hunk.new), false)
        .lines
        .iter()
        .filter(|line| line.style == DiffSpanStyle::Added)
        .filter_map(|line| line.new_line_no)
        .collect()
}

/// Languages whose files call each other share a family.
fn language_family(language: &str) -> &str {
    match language {
        "typescript" | "tsx" => "javascript",
        "cpp" => "c",
        language => language,
    }
}

fn shared_folders(a: &str, b: &str) -> usize {
    a.split('/')
        .zip(b.split('/'))
        .take_while(|(a, b)| a == b)
        .count()
}

#[cfg(test)]
mod tests {
    use super::excerpt;

    #[test]
    fn a_long_line_is_cut_around_the_name() {
        assert_eq!(excerpt("    load();", 4), "load();");

        let line = format!("{}load();{}", "é".repeat(5_000), "x".repeat(5_000));
        let text = excerpt(&line, line.find("load").unwrap());
        assert!(text.contains("load();"));
        assert_eq!(text.chars().count(), 240);
    }
}
