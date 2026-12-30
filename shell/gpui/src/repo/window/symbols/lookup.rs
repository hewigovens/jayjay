use std::time::Duration;

use gpui::{App, AppContext as _, Context};
use jayjay_core::diff::symbols::symbol_language;
use jayjay_core::{JayResult, SymbolSearch};

use super::state::{DiffPointer, SymbolBasis, SymbolClick, SymbolPanel};
use crate::diff::{LinePosition, PointedName};
use crate::repo::window::{RepoModal, RepoWindow};

const PANEL_DELAY: Duration = Duration::from_millis(400);

impl RepoWindow {
    pub(super) fn symbol_basis(&self, cx: &App) -> SymbolBasis {
        let vm = self.vm.read(cx);
        (
            vm.selected_revision(),
            vm.compare.as_ref().map(|compare| compare.to_rev.clone()),
        )
    }

    /// The commit whose files the diff shows.
    pub(super) fn symbol_revision(&self, cx: &App) -> Option<String> {
        let vm = self.vm.read(cx);
        match &vm.compare {
            Some(compare) => Some(compare.to_rev.clone()),
            None => Some(vm.selected_change()?.commit_id.id.clone()),
        }
    }

    pub(super) fn pointed_name(&self, pointer: &DiffPointer, cx: &App) -> Option<PointedName> {
        // A jj server answers no lookups.
        let repo = self.vm.read(cx).repo.as_ref()?;
        if repo.is_read_only() {
            return None;
        }
        symbol_language(&pointer.path).filter(|_| pointer.on_text)?;
        pointer.rows.name_at(pointer.at, pointer.col)
    }

    pub(super) fn pointed_symbol(&self, pointer: &DiffPointer, cx: &App) -> Option<SymbolClick> {
        let pointed = self.pointed_name(pointer, cx)?;
        Some(SymbolClick::new(
            pointer,
            pointed,
            self.symbol_revision(cx)?,
        ))
    }

    /// The name selected in the diff, or the one it was last clicked on.
    fn selected_symbol(&self, cx: &App) -> Option<SymbolClick> {
        let selection = self.diff.selection?;
        let (ix, cols) = selection.line_cols()?;
        let path = self.vm.read(cx).selected_hunk()?.path.as_str().into();
        let mut pointer = DiffPointer {
            path,
            rows: self.source_rows(selection.side.view_mode(), cx)?,
            at: LinePosition {
                ix,
                side: selection.side,
            },
            col: cols.start,
            on_text: true,
            position: self.symbols.pressed_at.unwrap_or_default(),
        };
        if cols.is_empty() {
            return self.pointed_symbol(&pointer, cx).or_else(|| {
                pointer.col = cols.start.checked_sub(1)?;
                self.pointed_symbol(&pointer, cx)
            });
        }
        pointer.col = cols.end - 1;
        let pointed = self.pointed_name(&pointer, cx)?;
        let is_part_of_name = pointed.cols.start <= cols.start && cols.end <= pointed.cols.end;
        let is_whole = || self.selected_diff_text(cx).as_ref() == Some(&pointed.symbol);
        if !is_part_of_name && !is_whole() {
            return None;
        }
        Some(SymbolClick::new(
            &pointer,
            pointed,
            self.symbol_revision(cx)?,
        ))
    }

    /// Returns whether the pointer was on a name.
    pub(crate) fn find_pointed_symbol(
        &mut self,
        pointer: &DiffPointer,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(click) = self.pointed_symbol(pointer, cx) else {
            return false;
        };
        self.find_symbol(click, cx);
        true
    }

    pub fn go_to_definition(&mut self, cx: &mut Context<Self>) {
        match self.selected_symbol(cx) {
            Some(click) => self.find_symbol(click, cx),
            None => self.show_toast(jayjay_i18n::palette::go_to_definition_hint(), cx),
        }
    }

    pub(crate) fn find_symbol(&mut self, click: SymbolClick, cx: &mut Context<Self>) {
        if self.modal.is_some() || self.is_editing() {
            return;
        }
        let Some(repo) = self.vm.read(cx).repo.clone() else {
            return;
        };
        let shown_paths = self.jumpable_paths(cx);
        let loading = SymbolPanel::new(click.clone(), shown_paths.clone());
        self.symbols.delayed_panel = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PANEL_DELAY).await;
            let _ = this.update(cx, |view, cx| {
                view.present_modal(RepoModal::Symbol(loading), cx);
            });
        }));
        let lookup = click.clone();
        let search = cx.background_spawn(async move {
            repo.find_symbol(&lookup.revision, &lookup.symbol, Some(&lookup.path))
        });
        self.symbols.lookup = Some(cx.spawn(async move |this, cx| {
            let result = search.await;
            let _ = this.update(cx, |view, cx| {
                view.finish_symbol_lookup(click, shown_paths, result, cx);
            });
        }));
    }

    fn finish_symbol_lookup(
        &mut self,
        click: SymbolClick,
        shown_paths: Vec<String>,
        result: JayResult<SymbolSearch>,
        cx: &mut Context<Self>,
    ) {
        self.symbols.delayed_panel = None;
        // A jump would close an editor opened while the lookup ran, with its unsaved text.
        if self.is_editing() {
            self.close_symbol_panel(cx);
            return;
        }
        // Another dialog opened while the lookup ran.
        if self.modal.is_some() && self.symbol_panel().is_none() {
            return;
        }
        let target = result.as_ref().ok().and_then(|search| {
            search.jump_target(&click.path, click.line.new_line(), &shown_paths)
        });
        if let Some(target) = target {
            self.close_modal(|modal| matches!(modal, RepoModal::Symbol(_)), cx);
            self.jump_to_symbol(&target.path, target.line, click, cx);
            return;
        }
        if self.symbol_panel().is_none() {
            let panel = SymbolPanel::new(click, shown_paths);
            self.present_modal(RepoModal::Symbol(panel), cx);
        }
        if let Some(panel) = self.symbol_panel_mut() {
            panel.result = Some(result.map_err(|error| error.to_string().into()));
            self.load_symbol_preview(cx);
            cx.notify();
        }
    }

    /// The listed files whose diff can show a line; a rename without changes shows none.
    fn jumpable_paths(&self, cx: &App) -> Vec<String> {
        let Some(files) = self.vm.read(cx).files.clone() else {
            return Vec::new();
        };
        self.ordered_visible_file_indices(cx)
            .into_iter()
            .map(|ix| &files[ix])
            .filter(|hunk| !hunk.is_content_free_rename_or_copy())
            .map(|hunk| hunk.path.clone())
            .collect()
    }
}
