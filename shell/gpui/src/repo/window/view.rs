use super::control::unix_millis_now;
use super::diff_stack::DiffStackState;
use crate::ui::commit_message_editor::CommitMessageEditor;
use crate::ui::pane_drag::PaneDrag;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use gpui::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, Pixels, ScrollHandle,
    ScrollStrategy, SharedString, Subscription, UniformListScrollHandle, WeakEntity, Window, point,
};

use jayjay_core::DiffHunk;
use jayjay_markdown::MarkdownDiffDocument;
use jayjay_review::NoteEntry;

use crate::app::fs_watcher::{FsEvent, IsRelevantWcChange, RepoFsWatcher};
use crate::app::theme::{Theme, theme};
use crate::diff::projection::ProjectionView;
use crate::diff::{
    DiffSelection, DiffWrapCache, FileTreeCache, GutterLineSelection, MarkdownImageCache,
    MarkdownImageCacheSlot,
};
use crate::repo::tabs::RepoTabs;
use crate::repo::view_model::{ActionSucceeded, BackgroundSnapshotFailed, RepoViewModel};
#[cfg(not(target_os = "macos"))]
use crate::repo::window::app_menu::{AppMenuState, MenuTitleBounds};
use crate::ui::input::LineInput;
use crate::ui::overlay::TextPrompt;
use crate::ui::primitives::MenuHost as _;
use crate::ui::text_area::TextArea;

use super::bisect::BisectControls;
use super::commit_ai::CommitAiState;
use super::commit_box::CommitBoxState;
use super::overlay_state::OverlayState;
use super::revset_filter::RevsetEditorState;
use super::workspace_drafts::WorkspaceDrafts;
use super::{
    ConflictEditorState, ContextExpansionState, DiffEditState, FileEditorState, RepoModal,
};

// Written by a canvas overlay during prepaint, read by mouse handlers.
pub type PanelBoundsSlot = Rc<Cell<Option<Bounds<Pixels>>>>;

pub struct RepoWindow {
    pub(crate) overlays: OverlayState,
    pub(crate) revset: RevsetEditorState,
    pub(crate) bisect: BisectControls,
    pub(crate) vm: Entity<RepoViewModel>,
    /// The tabbed window showing this view; a view that is its window's root has none.
    pub(crate) tabs: Option<WeakEntity<RepoTabs>>,
    pub(super) focus_when_left: Option<gpui::WeakFocusHandle>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) changes_focus: FocusHandle,
    pub(crate) active_pane: ActivePane,
    /// Reconciled with real text focus before rendering and handling keys.
    pub(crate) focused_control: Option<super::FocusStop>,
    pub(super) last_window_title: String,
    pub(crate) layout: LayoutState,
    pub(crate) file_column: FileColumnUiState,
    pub(crate) file_filter_focus: FocusHandle,
    pub(crate) find: FindState,
    _context_menu_keys: Subscription,
    pub(crate) selected_change_bounds: PanelBoundsSlot,
    pub(crate) selected_file_bounds: PanelBoundsSlot,
    pub(crate) panes: super::render::CachedPanes,
    pub(crate) pending_reveal: Option<(String, String)>,
    pub(crate) activated_at: u64,
    pub(crate) diff: DiffPanelState,
    pub(crate) symbols: super::SymbolNavigation,
    pub(crate) diff_edit: DiffEditState,
    pub(crate) conflict_editor: ConflictEditorState,
    pub(crate) file_editor: FileEditorState,
    pub(crate) scrolls: ScrollHandles,
    pub(crate) feedback: FeedbackState,
    pub(crate) sync_activity: SyncActivity,
    pub(crate) collapsed_dirs: std::collections::HashSet<String>,
    pub(crate) file_tree_cache: FileTreeCacheSlot,
    #[cfg(not(target_os = "macos"))]
    pub(crate) app_menu: Option<AppMenuState>,
    #[cfg(not(target_os = "macos"))]
    pub(crate) app_menu_titles: MenuTitleBounds,
    #[cfg(not(target_os = "macos"))]
    pub(crate) app_menu_button_bounds: PanelBoundsSlot,
    pub(crate) commit_message: CommitMessageEditor,
    pub(crate) description: super::detail::DescriptionState,
    pub(crate) commit_box: CommitBoxState,
    pub(super) switching: Option<gpui::Task<()>>,
    pub(crate) commit_ai: CommitAiState,
    pub(crate) modal: Option<RepoModal>,
    pub(crate) stacked_pr_provider: std::sync::Arc<dyn crate::repo::StackedPrProvider>,
    fs_watcher: Option<gpui::Task<()>>,
    /// True once the watcher's start preconditions are met (repo open + `.jj`), even when the real OS watcher is suppressed under test; lets tests assert the decision.
    fs_watcher_armed: bool,
    pub(super) offline: bool,
    /// The row j/k last stopped at and a count that restarts its dimming animation.
    pub(crate) lane_end_blink: Option<(usize, usize)>,
    pub(crate) review_store: super::review::SharedReviewStore,
    pub(super) drawn_review_contents: Option<jayjay_review::ContentsFingerprint>,
    pub(crate) operation_log: super::operation_log::OperationLogPane,
}

#[derive(Default)]
pub(crate) struct SyncActivity {
    pub(crate) fetch: Option<jayjay_core::SyncToken>,
    pub(crate) push: Option<jayjay_core::SyncToken>,
}

impl SyncActivity {
    pub(crate) fn is_fetching(&self) -> bool {
        self.fetch.is_some()
    }

    pub(crate) fn is_pushing(&self) -> bool {
        self.push.is_some()
    }
}

// Closing the window must not leave its jj process running unseen, where a reopened window could start a second push.
impl Drop for SyncActivity {
    fn drop(&mut self) {
        for sync in [&self.fetch, &self.push].into_iter().flatten() {
            sync.cancel();
        }
    }
}

#[derive(Default)]
pub(crate) struct LayoutState {
    pub(crate) sidebar_width: f32,
    pub(crate) sidebar_hidden: bool,
    pub(crate) sidebar_closing: bool,
    pub(crate) sidebar_slide: usize,
    pub(crate) file_column_width: f32,
    pub(crate) operation_log_shown: bool,
    pub(crate) operation_log_closing: bool,
    pub(crate) operation_log_slide: usize,
    pub(crate) operation_log_width: f32,
    /// The width of the last render, which decides whether the operation log has room.
    pub(crate) viewport_width: f32,
    pub(crate) drag: Option<PaneDrag<DragTarget>>,
}

#[derive(Default)]
pub(crate) struct FileColumnUiState {
    pub(crate) hide_reviewed: bool,
    pub(crate) hide_git_lfs: bool,
    pub(crate) show_git_submodule_changes: bool,
    pub(crate) notes_only: bool,
    pub(crate) filter: Option<LineInput>,
    pub(crate) multi_select: super::file_select::FileMultiSelect,
}

#[derive(Default)]
pub(crate) struct FindState {
    pub(crate) query: Option<LineInput>,
    pub(crate) matches: Vec<usize>,
    pub(crate) current: usize,
}

pub(crate) type DiffWrapCacheSlot = Rc<RefCell<DiffWrapCache>>;

pub(crate) type FileTreeCacheSlot = Rc<RefCell<FileTreeCache>>;

pub(crate) struct DiffPanelState {
    pub(crate) selection: Option<DiffSelection>,
    /// Gutter's line-range selection; mutually exclusive with `selection` (starting one clears the other).
    pub(crate) gutter_selection: Option<GutterLineSelection>,
    pub(crate) rich_preview: Option<DiffRichPreviewSelection>,
    pub(crate) unified_bounds: PanelBoundsSlot,
    pub(crate) sbs_old_bounds: PanelBoundsSlot,
    pub(crate) sbs_new_bounds: PanelBoundsSlot,
    pub(crate) markdown_scroll: ScrollHandle,
    /// Markdown preview pane's rendered width, used to size table columns by content.
    pub(crate) markdown_bounds: PanelBoundsSlot,
    pub(crate) markdown_images: MarkdownImageCacheSlot,
    pub(crate) markdown_expanded: MarkdownExpandedSections,
    pub(crate) wrap_cache: DiffWrapCacheSlot,
    pub(crate) stack: DiffStackState,
    pub(crate) context_expansion: ContextExpansionState,
    /// `sync_review_notes`'s change-detection key: reviewable-files fingerprint + last raw note list, so a store write or a diff refresh (identity change) both trigger re-reconciliation.
    pub(crate) review_notes_sync_key: Option<(u64, Vec<NoteEntry>)>,
}

impl Default for DiffPanelState {
    fn default() -> Self {
        Self {
            selection: None,
            gutter_selection: None,
            rich_preview: None,
            unified_bounds: Rc::new(Cell::new(None)),
            sbs_old_bounds: Rc::new(Cell::new(None)),
            sbs_new_bounds: Rc::new(Cell::new(None)),
            markdown_scroll: ScrollHandle::new(),
            markdown_bounds: Rc::new(Cell::new(None)),
            markdown_images: Rc::new(RefCell::new(MarkdownImageCache::default())),
            markdown_expanded: MarkdownExpandedSections::default(),
            wrap_cache: Rc::new(RefCell::new(DiffWrapCache::default())),
            stack: DiffStackState::default(),
            context_expansion: ContextExpansionState::default(),
            review_notes_sync_key: None,
        }
    }
}

/// Tracks expanded collapsed-section keys for the active `MarkdownDiffDocument` allocation so same-file reloads drop stale indices.
#[derive(Default)]
pub(crate) struct MarkdownExpandedSections {
    document: Weak<MarkdownDiffDocument>,
    keys: HashSet<(usize, Option<usize>)>,
}

impl MarkdownExpandedSections {
    pub(crate) fn clear(&mut self) {
        self.document = Weak::new();
        self.keys.clear();
    }

    pub(crate) fn is_expanded(
        &self,
        document: &Arc<MarkdownDiffDocument>,
        key: (usize, Option<usize>),
    ) -> bool {
        std::ptr::eq(self.document.as_ptr(), Arc::as_ptr(document)) && self.keys.contains(&key)
    }

    pub(crate) fn toggle(
        &mut self,
        document: &Arc<MarkdownDiffDocument>,
        key: (usize, Option<usize>),
    ) {
        if !std::ptr::eq(self.document.as_ptr(), Arc::as_ptr(document)) {
            self.keys.clear();
            self.document = Arc::downgrade(document);
        }
        if !self.keys.remove(&key) {
            self.keys.insert(key);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiffRichPreviewSelection {
    pub(crate) kind: DiffRichPreviewKind,
    pub(crate) path: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiffRichPreviewKind {
    Projection,
    Markdown,
    Svg,
    Source,
}

impl DiffPanelState {
    pub(crate) fn rich_preview_kind(&self, path: &str) -> Option<DiffRichPreviewKind> {
        self.rich_preview
            .as_ref()
            .filter(|selection| selection.path == path)
            .map(|selection| selection.kind)
    }

    pub(crate) fn projection_view(&self, hunk: &DiffHunk) -> Option<ProjectionView> {
        let projection = hunk.projection.as_ref()?;
        Some(match self.rich_preview_kind(&hunk.path) {
            Some(DiffRichPreviewKind::Projection) => ProjectionView::Rendered,
            Some(DiffRichPreviewKind::Source) => ProjectionView::Source,
            _ => ProjectionView::default_for(projection),
        })
    }
}

impl DiffRichPreviewSelection {
    pub(crate) fn is_active(&self, kind: DiffRichPreviewKind, path: &str) -> bool {
        self.kind == kind && self.path == path
    }
}

pub(crate) struct ScrollHandles {
    pub(crate) changes: UniformListScrollHandle,
    pub(crate) files: UniformListScrollHandle,
    pub(crate) diff: UniformListScrollHandle,
}

impl Default for ScrollHandles {
    fn default() -> Self {
        Self {
            changes: UniformListScrollHandle::new(),
            files: UniformListScrollHandle::new(),
            diff: UniformListScrollHandle::new(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Toast {
    pub(crate) message: SharedString,
    pub(crate) undo_operation_id: Option<String>,
}

#[derive(Default)]
pub(crate) struct FeedbackState {
    pub(crate) recently_copied: Option<SharedString>,
    pub(crate) toast: Option<Toast>,
    pub(crate) toast_dismiss: Option<gpui::Task<()>>,
    pub(crate) pending_push_bookmark: Option<SharedString>,
}

pub(crate) struct TextModalState {
    pub(crate) prompt: TextPrompt,
    pub(crate) action: TextModalAction,
    /// Read-only diff excerpt shown above the input; only the review-note composer sets this, and its presence is also the render-time signal that gates the `"NoteComposer"` key context so mod+Return doesn't grow a new shortcut on every other text modal.
    pub(crate) context: Option<TextModalContext>,
    /// Optional labeled toggle rendered below the input; only the split-files modal sets this (SwiftUI's "Parallel split" checkbox).
    pub(crate) checkbox: Option<TextModalCheckbox>,
    /// Optional monospace path list rendered below the checkbox; only the split-files modal sets this.
    pub(crate) file_list: Option<Vec<SharedString>>,
}

impl TextModalState {
    pub(crate) fn new(prompt: TextPrompt, action: TextModalAction) -> Self {
        Self {
            prompt,
            action,
            context: None,
            checkbox: None,
            file_list: None,
        }
    }
}

pub(crate) struct TextModalContext {
    pub(crate) lines: Vec<super::note_composer::NoteContextLine>,
    pub(crate) input: Entity<TextArea>,
}

pub(crate) struct TextModalCheckbox {
    pub(crate) label: SharedString,
    pub(crate) checked: bool,
}

#[derive(Clone)]
pub(crate) enum TextModalAction {
    EditDescription {
        rev: String,
        /// The working copy's sheet also commits and generates its message.
        working_copy: bool,
    },
    DiffEditDescription {
        session: u64,
    },
    CreateBookmark {
        rev: String,
    },
    CreateTag {
        rev: String,
    },
    RenameBookmark {
        old_name: String,
    },
    ReviewNote(super::note_composer::NoteComposerTarget),
    EditRepositoryAlias,
    /// Carries the already-validated parent directory the workspace will be created under.
    CreateWorkspace(std::path::PathBuf),
    SplitFiles(std::sync::Arc<super::file_actions::SelectedFilesRequest>),
}

impl TextModalAction {
    pub(super) fn submits_on_enter(&self) -> bool {
        matches!(
            self,
            Self::CreateBookmark { .. }
                | Self::CreateTag { .. }
                | Self::RenameBookmark { .. }
                | Self::EditRepositoryAlias
                | Self::CreateWorkspace(_)
                | Self::SplitFiles(_)
                | Self::EditDescription { .. }
                | Self::DiffEditDescription { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePane {
    Sidebar,
    FileColumn,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum DragTarget {
    Sidebar,
    FileColumn,
    OperationLog,
}

pub(crate) const SIDEBAR_MIN: f32 = 240.;
pub(crate) const SIDEBAR_MAX: f32 = 600.;
pub(crate) const SECONDARY_PANE_DEFAULT: f32 = 260.;
pub(crate) const SECONDARY_PANE_MIN: f32 = 220.;
pub(crate) const SECONDARY_PANE_MAX: f32 = 480.;
/// Both shells fit the sidebar and file column so the preview keeps at least this.
pub(crate) const PREVIEW_MIN: f32 = 420.;
pub(crate) const OPERATION_LOG_MIN: f32 = 220.;
pub(crate) const OPERATION_LOG_MAX: f32 = 560.;
pub(crate) const OPERATION_LOG_DEFAULT: f32 = 320.;

impl RepoWindow {
    pub fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        Self::register_menu_host(cx);
        // Open off the main thread (`Repo::open` + initial revset eval are slow on large repos); render a loading pane until it lands.
        let vm_path = path.clone();
        let vm = cx.new(|cx| {
            let mut vm = RepoViewModel::opening(vm_path);
            vm.open_async(cx);
            vm
        });
        let mut view = Self::for_vm(vm, cx);
        // Real AI-CLI detection may spawn a login shell to resolve PATH; keep it out of the deterministic test scheduler (tests inject a mock provider explicitly), same reason the fs watcher is suppressed.
        if !crate::app::fs_watcher::is_watcher_suppressed(cx) {
            view.redetect_commit_ai_provider(cx);
        }
        let window = cx.entity_id();
        cx.on_release(move |_, cx| WorkspaceDrafts::clear(window, cx))
            .detach();
        cx.observe_global::<crate::app::config::AppConfigStore>(|this, cx| {
            let cfg = crate::app::config::current(cx);
            this.description
                .apply_preference(cfg.diff.auto_expand_description);
            let (hide_reviewed, hide_git_lfs, show_submodules) = (
                cfg.diff.hide_reviewed_files,
                cfg.diff.hide_git_lfs,
                cfg.diff.show_git_submodule_changes,
            );
            let visibility_changed = this.file_column.hide_reviewed != hide_reviewed
                || this.file_column.hide_git_lfs != hide_git_lfs
                || this.file_column.show_git_submodule_changes != show_submodules;
            this.file_column.hide_reviewed = hide_reviewed;
            this.file_column.hide_git_lfs = hide_git_lfs;
            this.file_column.show_git_submodule_changes = show_submodules;
            if visibility_changed {
                this.reconcile_file_selection(cx);
            }
            this.apply_sidebar_hidden(cfg.layout.sidebar_hidden, cx);
            this.apply_operation_log_shown(cfg.layout.show_operation_log, cx);
            cx.notify();
        })
        .detach();
        // Code typography rescales and rewraps diff rows, so a kept pixel offset would land on a different source line.
        let mut line_height = cx.try_global::<Theme>().map(Theme::code_line_height);
        cx.observe_global::<Theme>(move |this, cx| {
            let next = theme(cx).code_line_height();
            let Some(previous) = line_height.replace(next) else {
                return;
            };
            let y = this.diff_scroll_offset_y();
            this.diff
                .wrap_cache
                .borrow_mut()
                .pin_row((-f32::from(y) / previous).max(0.));
            if previous != next {
                this.set_diff_scroll_offset_y(y * (next / previous));
            }
        })
        .detach();
        view
    }

    pub(super) fn for_vm(vm: Entity<RepoViewModel>, cx: &mut Context<Self>) -> Self {
        // Bound actions run before element key handlers, so menus intercept keys at the window boundary.
        let context_menu_keys = cx.listener(|view, event: &gpui::KeystrokeEvent, window, cx| {
            if view.focus_handle.contains_focused(window, cx)
                && view.handle_context_menu_key(&event.keystroke, cx)
            {
                cx.stop_propagation();
            }
        });
        let context_menu_keys = cx.intercept_keystrokes(context_menu_keys);
        let review_store = super::review::shared(cx);
        let drawn_review_contents = review_store.borrow().loaded_fingerprint();
        let commit_message = CommitMessageEditor::new("", 60., cx);
        let bisect_command =
            cx.new(|cx| TextArea::new("", jayjay_i18n::repo::test_command(), false, 28., cx));
        observe_view_model(&vm, cx);
        // `current` panics without the store; bare `cx.new(RepoWindow::new)` tests skip `install_test_globals`.
        let cfg = cx
            .has_global::<crate::app::config::AppConfigStore>()
            .then(|| crate::app::config::current(cx));
        let sidebar_hidden = cfg.as_ref().is_some_and(|cfg| cfg.layout.sidebar_hidden);
        let operation_log_shown = cfg
            .as_ref()
            .is_some_and(|cfg| cfg.layout.show_operation_log);
        Self {
            overlays: OverlayState::default(),
            revset: RevsetEditorState {
                input: None,
                focus: cx.focus_handle(),
                edit_requested: false,
                had_focus: false,
                bar_bounds: PanelBoundsSlot::default(),
                completions: None,
            },
            bisect: BisectControls {
                command: bisect_command,
                test_runner_open: false,
            },
            vm,
            tabs: None,
            focus_when_left: None,
            focus_handle: cx.focus_handle(),
            changes_focus: cx.focus_handle(),
            active_pane: if sidebar_hidden {
                ActivePane::FileColumn
            } else {
                ActivePane::Sidebar
            },
            focused_control: None,
            last_window_title: String::new(),
            layout: LayoutState {
                sidebar_width: 380.,
                sidebar_hidden,
                sidebar_closing: false,
                sidebar_slide: 0,
                file_column_width: SECONDARY_PANE_DEFAULT,
                operation_log_shown,
                operation_log_closing: false,
                operation_log_slide: 0,
                operation_log_width: OPERATION_LOG_DEFAULT,
                viewport_width: 0.,
                drag: None,
            },
            file_column: FileColumnUiState {
                hide_reviewed: cfg.as_ref().is_some_and(|cfg| cfg.diff.hide_reviewed_files),
                hide_git_lfs: cfg.as_ref().is_none_or(|cfg| cfg.diff.hide_git_lfs),
                show_git_submodule_changes: cfg
                    .as_ref()
                    .is_some_and(|cfg| cfg.diff.show_git_submodule_changes),
                ..FileColumnUiState::default()
            },
            file_filter_focus: cx.focus_handle(),
            find: FindState::default(),
            _context_menu_keys: context_menu_keys,
            selected_change_bounds: PanelBoundsSlot::default(),
            selected_file_bounds: PanelBoundsSlot::default(),
            panes: super::render::CachedPanes::new(cx),
            pending_reveal: None,
            activated_at: unix_millis_now(),
            diff: DiffPanelState::default(),
            symbols: super::SymbolNavigation::default(),
            diff_edit: DiffEditState::default(),
            conflict_editor: ConflictEditorState::default(),
            file_editor: FileEditorState::default(),
            scrolls: ScrollHandles::default(),
            feedback: FeedbackState::default(),
            sync_activity: SyncActivity::default(),
            collapsed_dirs: std::collections::HashSet::new(),
            file_tree_cache: Rc::new(RefCell::new(FileTreeCache::default())),
            #[cfg(not(target_os = "macos"))]
            app_menu: None,
            #[cfg(not(target_os = "macos"))]
            app_menu_titles: MenuTitleBounds::default(),
            #[cfg(not(target_os = "macos"))]
            app_menu_button_bounds: PanelBoundsSlot::default(),
            commit_message,
            description: super::detail::DescriptionState::default(),
            commit_box: CommitBoxState::default(),
            switching: None,
            commit_ai: CommitAiState::default(),
            modal: None,
            stacked_pr_provider: std::sync::Arc::new(crate::repo::CoreStackedPrProvider),
            fs_watcher: None,
            fs_watcher_armed: false,
            offline: false,
            lane_end_blink: None,
            review_store,
            drawn_review_contents,
            operation_log: super::operation_log::OperationLogPane::new(cx),
        }
    }

    pub fn boot(&mut self, cx: &mut Context<Self>) {
        let cfg = crate::app::config::current(cx);
        if cfg.layout.sidebar_width > 0. {
            self.layout.sidebar_width = cfg.layout.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
        }
        if cfg.layout.secondary_pane_width > 0. {
            self.layout.file_column_width = cfg
                .layout
                .secondary_pane_width
                .clamp(SECONDARY_PANE_MIN, SECONDARY_PANE_MAX);
        }
        self.layout.operation_log_width = cfg
            .layout
            .operation_log_width
            .clamp(OPERATION_LOG_MIN, OPERATION_LOG_MAX);
        // `boot` only restores window layout; the repo is opened async from `RepoWindow::new`.
    }

    /// For a view mounted as its window's root; a tab leaves theme tracking and focus to its host.
    pub fn attach_to_window(&self, window: &mut Window, cx: &mut Context<Self>) {
        crate::app::theme::observe_window_appearance(window, cx);
        window.focus(&self.focus_handle, cx);
        // Closing a modal or editor drops its focused input; without this the window's key handlers stay deaf until a click.
        cx.on_focus_lost(window, |view, window, cx| {
            view.focus_handle.focus(window, cx)
        })
        .detach();
        cx.observe_window_activation(window, |view, window, cx| {
            if window.is_window_active() {
                view.note_activated(cx);
            }
        })
        .detach();
    }

    pub fn view_model(&self) -> Entity<RepoViewModel> {
        self.vm.clone()
    }

    pub fn summary_input(&self) -> Entity<TextArea> {
        self.commit_message.summary.clone()
    }

    pub fn description_input(&self) -> Entity<TextArea> {
        self.commit_message.body.clone()
    }

    pub fn active_pane(&self) -> ActivePane {
        self.active_pane
    }

    pub fn set_active_pane(&mut self, pane: ActivePane) {
        self.active_pane = pane;
    }

    pub fn set_diff_selection(&mut self, selection: Option<DiffSelection>) {
        self.diff.selection = selection;
    }

    pub fn has_diff_selection(&self) -> bool {
        self.diff.selection.is_some()
    }

    pub fn gutter_selection(&self) -> Option<GutterLineSelection> {
        self.diff.gutter_selection.clone()
    }

    pub fn toast(&self) -> Option<SharedString> {
        self.feedback
            .toast
            .as_ref()
            .map(|toast| toast.message.clone())
    }

    pub fn revset_editor_text(&self) -> Option<String> {
        self.revset
            .input
            .as_ref()
            .map(|input| input.text().to_owned())
    }

    pub fn revset_popup_open(&self) -> bool {
        self.overlays.revset_popup.is_some()
    }

    pub fn pending_push_bookmark(&self) -> Option<SharedString> {
        self.feedback.pending_push_bookmark.clone()
    }

    pub fn pending_diff_scroll_target(&self) -> Option<(usize, ScrollStrategy, bool)> {
        self.scrolls
            .diff
            .0
            .borrow()
            .deferred_scroll_to_item
            .map(|target| (target.item_index, target.strategy, target.scroll_strict))
    }

    pub fn set_diff_scroll_offset_y(&mut self, y: Pixels) {
        let base = self.scrolls.diff.0.borrow().base_handle.clone();
        let offset = base.offset();
        base.set_offset(point(offset.x, y));
    }

    pub fn diff_scroll_offset_y(&self) -> Pixels {
        self.scrolls.diff.0.borrow().base_handle.offset().y
    }

    pub fn markdown_preview_scroll_offset_y(&self) -> Pixels {
        self.diff.markdown_scroll.offset().y
    }

    pub fn has_text_modal(&self) -> bool {
        matches!(self.modal, Some(RepoModal::Text(_)))
    }

    /// Mirrors `summary_input()`/`description_input()`: `pub` so the separate `tests/` crate can drive the review-note composer without reaching `pub(crate)` state.
    pub fn text_modal_input(&self) -> Option<Entity<TextArea>> {
        self.text_modal().map(|m| m.prompt.input())
    }

    pub fn text_modal_body_input(&self) -> Option<Entity<TextArea>> {
        self.text_modal()
            .and_then(|modal| modal.prompt.body_input())
    }

    pub fn text_modal_context_input(&self) -> Option<Entity<TextArea>> {
        self.text_modal()
            .and_then(|m| m.context.as_ref())
            .map(|context| context.input.clone())
    }

    /// Mirrors `text_modal_input()`: lets the tests crate assert header hints such as the New Workspace destination.
    pub fn text_modal_subtitle(&self) -> Option<SharedString> {
        self.text_modal().map(|m| m.prompt.subtitle.clone())
    }

    /// `None` when the current modal has no checkbox row (only the split-files modal does).
    pub fn text_modal_checkbox_checked(&self) -> Option<bool> {
        self.text_modal()
            .and_then(|m| m.checkbox.as_ref())
            .map(|c| c.checked)
    }

    /// `None` when the current modal has no file-list section (only the split-files modal does).
    pub fn text_modal_file_list(&self) -> Option<Vec<SharedString>> {
        self.text_modal().and_then(|m| m.file_list.clone())
    }

    pub fn notes_only_files(&self) -> bool {
        self.file_column.notes_only
    }

    pub fn fs_watcher_armed(&self) -> bool {
        self.fs_watcher_armed
    }

    pub fn handle_fs_event(&mut self, event: FsEvent, cx: &mut Context<Self>) {
        self.sync_refresh_gate(cx);
        self.vm.update(cx, |vm, cx| match event {
            FsEvent::OpHeads => vm.handle_operation_change(cx),
            FsEvent::WorkingCopy => vm.handle_working_copy_change(cx),
        });
    }

    /// One chokepoint for refresh suspension: render (and the event path) mirror the overlay state into the view model, which owes itself a deferred refresh once the gate clears.
    pub(crate) fn sync_refresh_gate(&self, cx: &mut Context<Self>) {
        let suspended = self.has_refresh_sensitive_interaction();
        if self.vm.read(cx).refresh_suspended != suspended {
            self.vm
                .update(cx, |vm, cx| vm.set_refresh_suspended(suspended, cx));
        }
    }

    pub(super) fn has_refresh_sensitive_interaction(&self) -> bool {
        !matches!(self.modal, None | Some(RepoModal::RatingPrompt))
            || self.overlays.is_open()
            || self.app_menu_open()
            || self.is_editing()
    }

    /// An editor covers the diff, or is about to; showing another file would close it.
    pub(super) fn is_editing(&self) -> bool {
        self.diff_edit.active
            || self.file_editor.active
            || self.file_editor.preparing
            || self.conflict_editor.active
            || self.conflict_editor.preparing
    }

    pub fn hide_reviewed_files(&self) -> bool {
        self.file_column.hide_reviewed
    }

    pub fn file_filter_visible(&self) -> bool {
        self.file_column.filter.is_some()
    }

    pub fn file_filter_query(&self) -> Option<&str> {
        self.file_column.filter.as_ref().map(LineInput::text)
    }

    pub fn mark_unreviewed(&mut self, change_id: &str, path: &str) {
        super::review::mutate(&self.review_store, |store| {
            store.mark_unreviewed(change_id, path);
        });
    }

    fn poll_remote_working_copy(
        &mut self,
        repo: std::sync::Arc<jayjay_core::Repo>,
        cx: &mut Context<Self>,
    ) {
        self.fs_watcher = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(3))
                    .await;
                let changed = cx
                    .background_spawn({
                        let repo = repo.clone();
                        async move {
                            repo.connection_state() == jayjay_core::ssh::ConnectionState::Connected
                                && repo.poll_remote_changes().unwrap_or(true)
                        }
                    })
                    .await;
                let polling = this.update(cx, |view, cx| {
                    let vm = view.vm.clone();
                    // A workspace switch swaps the view model; stop polling the repo it replaced.
                    if !vm
                        .read(cx)
                        .repo
                        .as_ref()
                        .is_some_and(|current| std::sync::Arc::ptr_eq(current, &repo))
                    {
                        return false;
                    }
                    if changed {
                        vm.update(cx, |vm, cx| vm.request_background_reload(cx));
                    }
                    cx.notify();
                    true
                });
                if !matches!(polling, Ok(true)) {
                    break;
                }
            }
        }));
    }

    fn start_fs_watcher(&mut self, cx: &mut Context<Self>) {
        let (repo_path, repo) = {
            let vm = self.vm.read(cx);
            (vm.repo_path.to_string(), vm.repo.clone())
        };
        let Some(repo) = repo else {
            return;
        };
        if repo_path.is_empty() || repo.is_read_only() {
            return;
        }
        let path = std::path::PathBuf::from(&repo_path);
        if !repo.is_remote() && !path.join(".jj").exists() {
            return;
        }
        self.fs_watcher_armed = true;
        if crate::app::fs_watcher::is_watcher_suppressed(cx) {
            return;
        }
        if repo.is_remote() {
            self.poll_remote_working_copy(repo, cx);
            return;
        }
        let (tx, rx) = flume::unbounded::<FsEvent>();
        let filter: IsRelevantWcChange = std::sync::Arc::new({
            let repo = repo.clone();
            move |paths: &[std::path::PathBuf]| -> bool {
                let strs: Vec<String> = paths
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                repo.has_unignored_working_copy_paths(&strs).unwrap_or(true)
            }
        });
        self.fs_watcher = Some(cx.spawn(async move |this, cx| {
            // inotify's recursive `watch` blocks until every directory is watched.
            let Some(_watcher) = cx
                .background_spawn(async move { RepoFsWatcher::new(&path, tx, filter) })
                .await
            else {
                return;
            };
            while let Ok(event) = rx.recv_async().await {
                let _ = this.update(cx, |view, cx| {
                    view.handle_fs_event(event, cx);
                });
            }
        }));
    }
}

fn observe_view_model(vm: &Entity<RepoViewModel>, cx: &mut Context<RepoWindow>) {
    cx.observe(vm, |this, _vm, cx| {
        // A repo that opened after `new` (e.g. in-app `jj git init`) has no watcher yet.
        if !this.fs_watcher_armed {
            this.start_fs_watcher(cx);
        }
        if this.vm.read(cx).repo.is_some()
            && let Some((head, select)) = this.pending_reveal.take()
        {
            this.reveal_ancestors(head, select, cx);
        }
        let vm = this.vm.read(cx);
        let selected = if vm.compare.is_none() && !vm.has_multiple_change_selection() {
            vm.selected_change()
        } else {
            None
        };
        this.description.sync_selection(
            selected.map(|change| change.selection_revision().to_owned()),
            crate::app::config::current(cx).diff.auto_expand_description,
        );
        this.recompute_find_matches(cx);
        this.reset_context_expansion_if_basis_changed(cx);
        this.clear_notes_only_if_empty(cx);
        if this.vm.read(cx).selected_file_ix.is_some() {
            this.reconcile_file_selection(cx);
        } else {
            this.prune_file_multi_select(cx);
        }
        this.sync_diff_edit_loaded_files(cx);
        this.sync_commit_box_from_working_copy(cx);
        this.open_pending_conflict_editor(cx);
        cx.notify();
    })
    .detach();
    cx.subscribe(vm, |this, _, _: &ActionSucceeded, cx| {
        this.record_successful_action(cx)
    })
    .detach();
    cx.subscribe(vm, |this, _, failure: &BackgroundSnapshotFailed, cx| {
        this.show_toast(failure.0.clone(), cx)
    })
    .detach();
}

impl Focusable for RepoWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
