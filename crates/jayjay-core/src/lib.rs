pub use jayjay_primitives::seti::{SetiGlyph, SetiMetrics};
pub use jayjay_primitives::{
    AppDirs, EvologRow, JAYJAY_CONFIG_COMMAND, JAYJAY_IMPORT_COMMAND, JAYJAY_REVIEW_COMMAND,
    JAYJAY_TOOL_COMMAND, JAYJAY_WORKSPACE_COMMAND, JJ_TOOL_CONFIG, evolog_rows,
    is_prerelease_build, is_snapshot_operation, os_version,
};
pub use jayjay_primitives::{avatar, file_tree, github_alias};
pub use jj_diff as diff;
pub use jj_diff::syntax;
#[cfg(feature = "repository")]
pub mod agent_skills;
#[cfg(feature = "repository")]
pub mod app_control;
mod bookmark_sync;
pub mod bookmark_tree;
#[cfg(feature = "repository")]
mod cli;
pub mod commit_message;
pub mod compare;
pub mod converge;
pub mod dag;
pub mod diff_edit;
pub mod error_message;
#[cfg(feature = "repository")]
pub mod external_tools;
mod file_collapse;
#[cfg(feature = "repository")]
mod file_display;
mod file_size_formatter;
#[cfg(feature = "repository")]
mod filesystem;
#[cfg(feature = "repository")]
pub mod flock;
pub mod fonts;
pub mod fuzzy;
#[cfg(feature = "repository")]
mod image_cache;
pub mod image_diff;
#[cfg(feature = "repository")]
mod jj_command;
#[cfg(feature = "repository")]
mod json_store;
#[cfg(feature = "repository")]
mod lock_registry;
#[cfg(feature = "repository")]
mod log_file;
#[cfg(feature = "repository")]
mod merge_editor;
#[cfg(any(test, feature = "mock"))]
pub mod mock;
#[cfg(feature = "repository")]
mod operation_receipt;
pub mod overview;
pub mod palette;
pub mod placeholder;
pub mod projection;
#[cfg(feature = "repository")]
mod repo;
#[cfg(feature = "repository")]
mod repository;
#[cfg(feature = "jj-server")]
mod server_workspace;
#[cfg(feature = "repository")]
pub use operation_receipt::{capture_mutation_operation_id, take_mutation_operation_id};
#[cfg(feature = "repository")]
mod rooted_directory;
#[cfg(feature = "repository")]
pub mod ssh;
#[cfg(feature = "repository")]
pub use repository::{Repo, RepositoryContext};
#[cfg(feature = "repository")]
pub mod repositories;
#[cfg(any(feature = "repository", feature = "review-view"))]
pub mod review_view;
#[cfg(feature = "review-server")]
pub use repo::{LiveReview, LiveReviewOptions, LiveReviewSelection, ReviewableChange};
#[cfg(feature = "repository")]
pub mod revset;
pub mod shortcuts;
pub mod theme;
pub mod toast;
#[cfg(feature = "repository")]
pub mod tools;
pub mod trunk;
mod types;
pub mod utf16;

pub use bookmark_sync::BookmarkSync;
#[cfg(feature = "review-server")]
pub use cli::serve_review;
#[cfg(feature = "repository")]
pub use cli::{McpClientSetup, run_app_cli_command, run_review_command, serve_mcp};
pub use file_collapse::FileCollapse;
#[cfg(feature = "repository")]
pub use file_display::MAX_IMAGE_BYTES;
pub use file_size_formatter::FileSizeFormatter;
#[cfg(feature = "repository")]
pub use filesystem::write_atomically;
pub use fonts::{
    CodeFontChoices, FontSpecimen, SpecimenChange, SpecimenFile, coding_font_families,
    font_family_choices, is_user_font_path, mono_font_family,
};
#[cfg(feature = "repository")]
pub use jj_command::{JjCommand, JjCommandResult};
#[cfg(feature = "repository")]
pub use log_file::LogFile;
#[cfg(feature = "repository")]
pub use merge_editor::{MergeEditorHunkExt, MergeScrollMap, pick_merge_hunk};
#[cfg(feature = "repository")]
pub(crate) use repo::jj_binary;
#[cfg(feature = "repository")]
pub use repo::{
    AiProvider, AvatarCache, CloneRequest, DeviceSignIn, DiffExcerpt, HostLogin, JjConfigEntry,
    JjConfigSection, JjUserConfig, RepoHost, ReviewNotesReport, ReviewOutputFormat, ReviewPrune,
    SyncToken, TokenSource, UserIdentity, WorkingCopyReview, WorkingCopyReviewFile,
    WorkingCopyReviewMark, WorkingCopyReviewNote, WorkingCopyReviewStatus, add_review_note,
    branch_name_slug, check_jj_environment, compose_bisect_range, enclosing_workspace_root,
    expand_home, find_existing_binary, home_dir, init_jj_git_repo, is_executable_file,
    is_valid_bookmark_name, is_valid_workspace_name, jj_user_config, login_shell, login_shell_path,
    mark_review_file, pull_request_identifier, resolve_review_note,
    review_display_group_map_from_hunk, review_notes_output, review_snapshot_from_hunk,
    review_status_output, unmark_review_files, use_system_keychain, workspace_primary_root,
    workspace_root, workspaces_written_since,
};
#[cfg(feature = "repository")]
pub use revset::{
    BookmarkFilterTarget, DEFAULT_REVSET, DEFAULT_REVSET_DEPTH, RecentRevsetStore,
    RevsetCompletion, RevsetCompletionKind, RevsetFilter, RevsetFilterKind, RevsetFilterState,
    RevsetName, RevsetPreset, RevsetSuggestion, RevsetSuggestionKind, RevsetVocabulary,
    ancestors_revset, bookmark_filter_revset, build_default_revset, default_revset_depth,
    default_revset_preset, revset_completions, revset_presets, typed_revset,
    workspace_filter_revset,
};
pub use theme::{ColorTheme, DiffThemeColors, RepoColors, ThemeSeed, color_themes};
#[cfg(feature = "repository")]
pub use tools::{
    EDITOR_OPTIONS, TERMINAL_OPTIONS, ToolMark, ToolsConfig, editor_opens_at_line, open_in_editor,
    open_in_terminal, repo_file_path, repo_file_url,
};
pub use types::*;
