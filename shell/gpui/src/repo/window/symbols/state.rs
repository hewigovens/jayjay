use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use gpui::{Pixels, Point, SharedString, Task, UniformListScrollHandle};
use jayjay_core::{SymbolLocation, SymbolSearch};

use super::preview::SymbolPreview;
use crate::diff::{LinePosition, PointedName, SourceLine, SourceRows};

/// A pointer position in the text of a diff.
#[derive(Clone)]
pub(crate) struct DiffPointer {
    pub(crate) path: Arc<str>,
    pub(crate) rows: SourceRows,
    pub(crate) at: LinePosition,
    pub(crate) col: usize,
    /// Whether a glyph is drawn there, rather than the blank space after a wrapped row.
    pub(crate) on_text: bool,
    pub(crate) position: Point<Pixels>,
}

/// A name to look up, and where it was read.
#[derive(Clone)]
pub struct SymbolClick {
    /// The commit whose diff was clicked.
    pub(crate) revision: String,
    pub(crate) path: Arc<str>,
    pub(crate) symbol: String,
    pub(crate) name: String,
    pub(crate) line: SourceLine,
    pub(crate) position: Point<Pixels>,
}

impl SymbolClick {
    pub(super) fn new(pointer: &DiffPointer, pointed: PointedName, revision: String) -> Self {
        Self {
            revision,
            path: pointer.path.clone(),
            symbol: pointed.symbol,
            name: pointed.name,
            line: pointed.line,
            position: pointer.position,
        }
    }
}

#[derive(Default)]
pub(crate) struct SymbolNavigation {
    /// The change and comparison everything below belongs to.
    pub(super) basis: SymbolBasis,
    pub(super) lookup: Option<Task<()>>,
    pub(super) delayed_panel: Option<Task<()>>,
    pub(super) origins: Vec<SymbolOrigin>,
    pub(super) reveal: Option<LineReveal>,
    pub(super) pointer: Option<DiffPointer>,
    pub(super) hovered: Option<(Arc<str>, LinePosition, Range<usize>)>,
    pub(crate) pressed_at: Option<Point<Pixels>>,
}

pub(super) type SymbolBasis = (Option<String>, Option<String>);

impl SymbolNavigation {
    pub(crate) fn hovered_in(&self, path: &str) -> Option<(LinePosition, Range<usize>)> {
        self.hovered
            .as_ref()
            .filter(|(hovered, ..)| hovered.as_ref() == path)
            .map(|(_, at, cols)| (*at, cols.clone()))
    }

    pub(super) fn cancel_lookup(&mut self) {
        self.lookup = None;
        self.delayed_panel = None;
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum ShownFiles {
    Stack,
    File(Option<String>),
}

/// Where a jump to a definition started, and what it left on show.
pub(super) struct SymbolOrigin {
    pub(super) click: SymbolClick,
    pub(super) shown: ShownFiles,
    pub(super) destination: ShownFiles,
}

impl SymbolOrigin {
    pub(super) fn place(&self) -> String {
        let name = file_name(&self.click.path);
        match self.click.line.new_line() {
            Some(line) => format!("{name}:{line}"),
            None => name.to_owned(),
        }
    }
}

/// A line to scroll to and the name to select on it, once the diff that shows it is ready.
pub(super) struct LineReveal {
    pub(super) path: Arc<str>,
    pub(super) line: SourceLine,
    pub(super) name: String,
    /// Bounds the frames spent waiting for a stacked file to be built, so a file that never shows rows ends the jump.
    pub(super) attempts: u8,
    pub(super) unfolded: bool,
}

pub(super) enum PreviewState {
    Loading(#[expect(dead_code, reason = "dropping it cancels the load")] Task<()>),
    Loaded(SymbolPreview),
    Failed(SharedString),
}

pub(crate) struct SymbolPanel {
    pub(super) click: SymbolClick,
    /// The files the diff can jump to.
    pub(super) shown_paths: Vec<String>,
    pub(super) result: Option<Result<SymbolSearch, SharedString>>,
    pub(super) selected: usize,
    pub(super) list: UniformListScrollHandle,
    pub(super) previews: HashMap<String, PreviewState>,
    pub(super) preview_scroll: UniformListScrollHandle,
}

impl SymbolPanel {
    pub(super) fn new(click: SymbolClick, shown_paths: Vec<String>) -> Self {
        Self {
            click,
            shown_paths,
            result: None,
            selected: 0,
            list: UniformListScrollHandle::new(),
            previews: HashMap::new(),
            preview_scroll: UniformListScrollHandle::new(),
        }
    }

    pub(super) fn search(&self) -> Option<&SymbolSearch> {
        self.result.as_ref()?.as_ref().ok()
    }

    pub(super) fn count(&self) -> usize {
        self.search().map_or(0, |search| {
            search.definitions.len() + search.references.len()
        })
    }

    pub(super) fn location(&self, ix: usize) -> Option<&SymbolLocation> {
        let search = self.search()?;
        search.definitions.get(ix).or_else(|| {
            search
                .references
                .get(ix.checked_sub(search.definitions.len())?)
        })
    }

    pub(super) fn can_jump_to(&self, location: &SymbolLocation) -> bool {
        self.shown_paths.contains(&location.path)
    }
}

pub(super) fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
