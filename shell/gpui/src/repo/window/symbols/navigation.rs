use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div,
};
use jayjay_core::diff::ContextExpansion;

use super::state::{LineReveal, ShownFiles, SymbolClick, SymbolNavigation, SymbolOrigin};
use crate::app::theme::{Theme, ui_size};
use crate::diff::{DiffSelection, SourceLine};
use crate::repo::window::RepoWindow;
use crate::ui::primitives::button;

const REVEAL_ATTEMPTS: u8 = 8;

impl RepoWindow {
    fn shown_files(&self, cx: &App) -> ShownFiles {
        if !self.diff.stack.solo && self.stackable_files(cx).is_some() {
            return ShownFiles::Stack;
        }
        let selected = self.vm.read(cx).selected_hunk();
        ShownFiles::File(selected.map(|hunk| hunk.path.clone()))
    }

    pub(super) fn jump_to_symbol(
        &mut self,
        path: &str,
        line: u32,
        click: SymbolClick,
        cx: &mut Context<Self>,
    ) {
        if self.is_editing() {
            return;
        }
        let shown = self.shown_files(cx);
        let name = click.name.clone();
        if !self.show_symbol_file(path, shown == ShownFiles::Stack, cx) {
            return;
        }
        self.symbols.origins.push(SymbolOrigin {
            click,
            shown,
            destination: self.shown_files(cx),
        });
        self.reveal_line(path.into(), SourceLine::New(line), name, cx);
    }

    fn show_symbol_file(&mut self, path: &str, in_stack: bool, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.file_hunk_index(path, cx) else {
            return false;
        };
        if in_stack {
            self.diff.stack.solo = false;
            self.activate_stacked_file(ix, cx);
        } else {
            self.show_stacked_file_alone(ix, cx);
        }
        true
    }

    fn reveal_line(
        &mut self,
        path: Arc<str>,
        line: SourceLine,
        name: String,
        cx: &mut Context<Self>,
    ) {
        self.symbols.reveal = Some(LineReveal {
            path,
            line,
            name,
            attempts: 0,
            unfolded: false,
        });
        cx.notify();
    }

    fn can_go_back_from_definition(&self, cx: &App) -> bool {
        !self.is_editing()
            && self.symbols.origins.last().is_some_and(|origin| {
                origin.destination == self.shown_files(cx)
                    // A rewrite moves the lines the jump started from.
                    && self.symbol_revision(cx).as_ref() == Some(&origin.click.revision)
            })
    }

    /// Returns whether there was a jump to go back from.
    pub fn go_back_from_definition(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_go_back_from_definition(cx) {
            return false;
        }
        let Some(origin) = self.symbols.origins.pop() else {
            return false;
        };
        let click = origin.click;
        if self.show_symbol_file(&click.path, origin.shown == ShownFiles::Stack, cx) {
            self.reveal_line(click.path, click.line, click.name, cx);
        }
        true
    }

    /// Runs before each render. The reveal itself waits for the frame, which measures the panels and builds the stacked files it depends on.
    pub(crate) fn sync_symbols(&mut self, cx: &mut Context<Self>) {
        let basis = self.symbol_basis(cx);
        if self.symbols.basis != basis {
            self.symbols = SymbolNavigation {
                basis,
                ..Default::default()
            };
        }
        if self.symbols.reveal.is_some() {
            let view = cx.entity();
            cx.defer(move |cx| view.update(cx, |view, cx| view.continue_reveal(cx)));
        }
    }

    fn continue_reveal(&mut self, cx: &mut Context<Self>) {
        let Some(mut reveal) = self.symbols.reveal.take() else {
            return;
        };
        let vm = self.vm.read(cx);
        if vm.selected_hunk().map(|hunk| hunk.path.as_str()) != Some(reveal.path.as_ref()) {
            return;
        }
        let diff = vm.shown.diff().filter(|_| vm.shown.is_for(&reveal.path));
        let Some(diff) = diff.cloned() else {
            self.symbols.reveal = Some(reveal);
            return;
        };
        let Some((rows, at)) = self
            .shown_source_rows(cx)
            .and_then(|rows| rows.position(reveal.line).map(|at| (rows, at)))
        else {
            let region = reveal.line.new_line().and_then(|line| {
                diff.lines
                    .iter()
                    .filter_map(|shown| shown.context_region)
                    .find(|region| {
                        (region.new_start_line..region.new_start_line + region.line_count)
                            .contains(&line)
                    })
            });
            if let Some(region) = region {
                if !reveal.unfolded {
                    reveal.unfolded = true;
                    self.expand_context(region.id, ContextExpansion::ShowAll, cx);
                }
                self.symbols.reveal = Some(reveal);
            }
            return;
        };
        if self.folds_selected_file(cx) {
            self.unfold_jump_target(&reveal.path, cx);
        } else if self.scroll_stack_to_selected_file(cx) {
            if let Some(cols) = rows.cols_of(at, &reveal.name) {
                self.diff.gutter_selection = None;
                self.diff.selection = Some(DiffSelection::word(at.ix, cols, at.side));
            }
            self.scroll_diff_to_source_row(at.ix, cx);
            cx.notify();
            return;
        }
        reveal.attempts += 1;
        if reveal.attempts < REVEAL_ATTEMPTS {
            self.symbols.reveal = Some(reveal);
            cx.notify();
        }
    }

    /// Opens a folded file in the stack, or alone when it is too large for it, which must not lose the way back.
    fn unfold_jump_target(&mut self, path: &str, cx: &App) {
        if self.diff.stack.collapsed.set(path, false) {
            return;
        }
        let follows = self.can_go_back_from_definition(cx);
        self.diff.stack.solo = true;
        let destination = self.shown_files(cx);
        if let Some(origin) = self.symbols.origins.last_mut().filter(|_| follows) {
            origin.destination = destination;
        }
    }
}

pub(crate) fn symbol_back_button(
    view: &RepoWindow,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Option<AnyElement> {
    if !view.can_go_back_from_definition(cx) {
        return None;
    }
    let label = jayjay_i18n::diff::symbol_back_to(&view.symbols.origins.last()?.place());
    Some(
        div()
            .absolute()
            .bottom(ui_size(14.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                button("symbol-back", format!("‹ {label}"), t, false)
                    .debug_selector(|| "symbol-back".to_owned())
                    .occlude()
                    .shadow_md()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.go_back_from_definition(cx);
                    })),
            )
            .into_any_element(),
    )
}
