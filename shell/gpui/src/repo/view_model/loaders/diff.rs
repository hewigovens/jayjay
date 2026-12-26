use std::sync::Arc;

use gpui::{AppContext, Context};
use jayjay_core::diff::FileDiff;
use jayjay_core::{DiffHunk, DiffPreview};

use super::super::{DiffLoadState, LoadedDiff, LoadedReviewSnapshot, RepoViewModel};
use super::diff_compute::{ComputedDiff, DiffOptions, compute_diff_blocking, diff_cache_key};
use crate::diff::{DetailMode, projection};

impl RepoViewModel {
    pub(crate) fn load_diff_async(&mut self, rev: String, hunk: DiffHunk, cx: &mut Context<Self>) {
        // Reloading the file already on screen swaps it when the new diff lands instead of blanking first.
        let keeps_shown = self.shown.source_path.as_deref() == Some(hunk.path.as_str());
        let projection_mode = match &self.projection_mode_override {
            Some((path, mode)) if *path == hunk.path => Some(*mode),
            _ => projection::default_mode(hunk.projection.as_ref()),
        };
        // Every request supersedes the previous one, even a cache hit, or an older in-flight miss can overwrite the cached selection.
        self.loading.diff_gen = self.loading.diff_gen.wrapping_add(1);
        let generation = self.loading.diff_gen;
        if matches!(self.detail_mode, DetailMode::Annotate) {
            self.loading.annotate_gen = self.loading.annotate_gen.wrapping_add(1);
            if !keeps_shown {
                self.annotation = None;
            }
        }
        let compare_from_rev = self
            .compare
            .as_ref()
            .map(|compare| compare.from_rev.clone());
        let cache_key = diff_cache_key(
            compare_from_rev.as_deref(),
            &rev,
            &hunk,
            projection_mode,
            self.diff_options(),
            self.language.as_deref(),
        );
        if let Some(cached) = self.diff_cache.select(&cache_key) {
            self.show_cached_diff(hunk.path, cx, cached);
            cx.notify();
            return;
        }

        if !keeps_shown {
            self.shown.clear();
        }
        self.loading.diff = true;
        self.resume_warming(cx);

        let Some(repo) = self.repo.clone() else {
            self.loading.diff = false;
            cx.notify();
            return;
        };
        let fallback_path = hunk.path.clone();
        let options = self.diff_options();
        let reviewable = self.shows_review_controls();
        cx.notify();

        Self::background_update(
            cx,
            async move {
                compute_diff_blocking(
                    &repo,
                    &rev,
                    &hunk,
                    compare_from_rev.as_deref(),
                    projection_mode,
                    options,
                    reviewable,
                )
            },
            move |vm, file_diff, cx| {
                if vm.loading.diff_gen != generation {
                    return;
                }
                vm.loading.diff = false;
                match file_diff {
                    Ok(loaded) => {
                        let Some(ix) = vm.selected_file_ix else {
                            return;
                        };
                        let cached = vm.prepare_diff(&fallback_path, loaded);
                        vm.diff_cache.insert(cache_key, ix, cached.clone());
                        vm.show_cached_diff(fallback_path, cx, cached);
                    }
                    Err(error) => {
                        vm.diff_cache.load_failures.insert(cache_key);
                        vm.shown.clear();
                        vm.shown.source_path = Some(fallback_path.clone());
                        vm.shown.set_diff(Some(Arc::new(FileDiff {
                            path: fallback_path,
                            language: String::new(),
                            lines: Vec::new(),
                            whitespace_only_hidden: false,
                        })));
                        vm.present_error(error);
                        if matches!(vm.detail_mode, DetailMode::Annotate) {
                            vm.load_annotate(cx);
                        }
                    }
                }
                cx.notify();
            },
        );
    }

    fn diff_options(&self) -> DiffOptions {
        DiffOptions {
            ignore_whitespace: self.ignore_whitespace,
            syntax_aware: self.syntax_aware,
        }
    }

    fn show_cached_diff(
        &mut self,
        path: String,
        cx: &mut Context<RepoViewModel>,
        cached: LoadedDiff,
    ) {
        self.shown.set_diff(Some(cached.diff));
        self.shown.source_path = Some(path);
        self.shown.projection = cached.projection;
        self.shown.svg_preview = cached.svg_preview;
        self.shown.markdown_preview = cached.markdown_preview;
        self.shown.old_content = cached.old_content;
        self.shown.new_content = cached.new_content;
        self.shown.supports_file_editor = cached.supports_file_editor;
        self.loading.diff = false;
        if matches!(self.detail_mode, DetailMode::Annotate) {
            self.load_annotate(cx);
        }
    }

    fn prepare_diff(&mut self, path: &str, loaded: ComputedDiff) -> LoadedDiff {
        self.apply_hunk_previews(path, loaded.old_preview, loaded.new_preview);
        LoadedDiff {
            diff: Arc::new(loaded.file_diff),
            projection: loaded.projection,
            svg_preview: loaded.svg_preview.map(Arc::new),
            markdown_preview: loaded.markdown_preview.map(Arc::new),
            old_content: Some(loaded.old_content),
            new_content: Some(loaded.new_content),
            supports_file_editor: loaded.supports_file_editor,
            review: loaded.review,
        }
    }

    fn apply_hunk_previews(
        &mut self,
        path: &str,
        old_preview: Option<DiffPreview>,
        new_preview: Option<DiffPreview>,
    ) {
        if old_preview.is_none() && new_preview.is_none() {
            return;
        }
        if let Some(files) = self.files.as_mut()
            && let Some(h) = Arc::make_mut(files).iter_mut().find(|h| h.path == path)
        {
            h.old.preview = old_preview;
            h.new.preview = new_preview;
        }
    }

    pub(crate) fn warm_diffs(&mut self, cx: &mut Context<Self>) {
        self.diff_cache.next_preload = Some(0);
        self.resume_warming(cx);
    }

    fn resume_warming(&mut self, cx: &mut Context<Self>) {
        if let Some(start) = self.diff_cache.next_preload
            && self.diff_cache.can_warm()
            && self.diff_cache.preloads_in_flight.is_empty()
        {
            let end = self.files.as_ref().map_or(0, |files| files.len());
            self.preload_diffs_async(start..end, true, cx);
        }
    }

    pub(crate) fn preload_diffs_async(
        &mut self,
        indices: impl IntoIterator<Item = usize>,
        warm: bool,
        cx: &mut Context<Self>,
    ) {
        let (Some(repo), Some(files), Some(rev)) =
            (&self.repo, &self.files, self.selected_revision())
        else {
            return;
        };
        let generation = self.loading.change_gen;
        let options = self.diff_options();
        let reviewable = self.shows_review_controls();
        for ix in indices {
            if self.diff_cache.preloads_in_flight.len() >= 4 {
                break;
            }
            if warm {
                self.diff_cache.next_preload = Some(ix + 1);
            }
            let hunk = &files[ix];
            let mode = projection::default_mode(hunk.projection.as_ref());
            let key = diff_cache_key(None, &rev, hunk, mode, options, self.language.as_deref());
            if self.diff_cache.loaded.contains_key(&key)
                || self.diff_cache.preloads_in_flight.contains_key(&key)
                || self.diff_cache.load_failures.contains(&key)
                || (Some(ix) == self.selected_file_ix && self.loading.diff)
            {
                continue;
            }
            let repo = repo.clone();
            let rev = rev.clone();
            let path = hunk.path.clone();
            let hunk = hunk.clone();
            let cache_key = key.clone();
            let task = cx.spawn(async move |this, cx| {
                let result = cx
                    .background_spawn(async move {
                        compute_diff_blocking(&repo, &rev, &hunk, None, mode, options, reviewable)
                    })
                    .await;
                let _ = this.update(cx, |vm, cx| {
                    vm.diff_cache.preloads_in_flight.remove(&cache_key);
                    if vm.loading.change_gen != generation {
                        return;
                    }
                    match result {
                        Ok(loaded) => {
                            let cached = vm.prepare_diff(&path, loaded);
                            if warm && !vm.diff_cache.fits_preload(&cached) {
                                // Stop speculative work at the first oversized file. Visible blocks and editing still request it directly.
                                vm.diff_cache.next_preload = None;
                            } else {
                                vm.diff_cache.insert(cache_key, ix, cached);
                            }
                        }
                        Err(_) => {
                            vm.diff_cache.load_failures.insert(cache_key);
                        }
                    }
                    vm.resume_warming(cx);
                    cx.notify();
                });
            });
            self.diff_cache.preloads_in_flight.insert(key, task);
        }
    }

    pub(crate) fn retry_failed_diffs(&mut self, cx: &mut Context<Self>) {
        let failed_selection = self
            .selected_hunk()
            .filter(|hunk| matches!(self.diff_load_state(hunk), DiffLoadState::Failed))
            .cloned()
            .zip(self.selected_revision());
        self.diff_cache.load_failures.clear();
        if let Some((hunk, rev)) = failed_selection {
            self.load_diff_async(rev, hunk, cx);
        }
        cx.notify();
    }

    fn selected_diff_key(&self, hunk: &DiffHunk) -> Option<String> {
        Some(diff_cache_key(
            None,
            &self.selected_revision()?,
            hunk,
            projection::default_mode(hunk.projection.as_ref()),
            self.diff_options(),
            self.language.as_deref(),
        ))
    }

    pub(crate) fn loaded_review_snapshot(&self, hunk: &DiffHunk) -> Option<&LoadedReviewSnapshot> {
        self.diff_cache
            .loaded
            .get(&self.selected_diff_key(hunk)?)?
            .review
            .as_deref()
    }

    pub(crate) fn diff_load_state(&self, hunk: &DiffHunk) -> DiffLoadState {
        let Some(key) = self.selected_diff_key(hunk) else {
            return DiffLoadState::Missing;
        };
        if let Some(loaded) = self.diff_cache.loaded.get(&key) {
            DiffLoadState::Loaded(loaded.clone())
        } else if self.diff_cache.load_failures.contains(&key) {
            DiffLoadState::Failed
        } else {
            DiffLoadState::Missing
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::Arc};

    use gpui::{AppContext, TestAppContext};
    use jj_test::{LinearFixture, run_jj_in};

    use super::{DiffLoadState, RepoViewModel};

    #[gpui::test]
    fn warming_resumes_when_selection_cancels_the_last_speculative_load(cx: &mut TestAppContext) {
        let fixture = LinearFixture::build();
        for ix in 0..8 {
            fs::write(fixture.path.join(format!("file-{ix}.txt")), "hello\n").unwrap();
        }
        run_jj_in(&fixture.path, &["st"]);
        for requested in [0, 3] {
            let model = cx.new(|_| RepoViewModel::new(fixture.path.clone()));
            model.update(cx, |vm, cx| {
                let rev = vm.selected_revision().unwrap();
                vm.files = Some(Arc::new(
                    vm.repo.as_ref().unwrap().show_summary(&rev).unwrap().diff,
                ));
                vm.warm_diffs(cx);
                for ix in 0..3 {
                    vm.select_file(ix, cx);
                }
                vm.preload_diffs_async(4..4 + requested, false, cx);
                vm.select_file(3, cx);
            });
            cx.run_until_parked();
            model.read_with(cx, |vm, _| {
                let last = vm.files.as_ref().unwrap().last().unwrap();
                assert!(
                    matches!(vm.diff_load_state(last), DiffLoadState::Loaded(_)),
                    "warming stalled with {requested} demand loads"
                );
            });
        }
    }
}
