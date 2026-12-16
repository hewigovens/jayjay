use crate::app::config::AppConfig;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};
use jayjay_i18n::settings;

use super::search::SettingsItem;
use super::shared::toggle_field;
use crate::app::theme::{Theme, ui_size};
use crate::ui::form::form_section;
use crate::ui::icons::glyph;

pub(super) fn diff_section(cfg: &AppConfig, t: &Theme) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(ui_size(24.))
        .children([
            form_section(
                settings::display(),
                [
                    toggle_field(
                        glyph::COLUMNS,
                        SettingsItem::SideBySide.label(t),
                        cfg.diff.side_by_side,
                        |c| c.diff.side_by_side ^= true,
                        "diff-sbs",
                        t,
                    ),
                    toggle_field(
                        glyph::LIST,
                        SettingsItem::ShowAllFileDiffs.label(t),
                        cfg.diff.show_all_file_diffs,
                        |c| c.diff.show_all_file_diffs ^= true,
                        "diff-show-all",
                        t,
                    ),
                    toggle_field(
                        glyph::BRACES,
                        SettingsItem::SyntaxAwareDiff.label(t),
                        cfg.diff.syntax_aware,
                        |c| c.diff.syntax_aware ^= true,
                        "diff-syntax-aware",
                        t,
                    ),
                    toggle_field(
                        glyph::WHITESPACE,
                        SettingsItem::IgnoreWhitespace.label(t),
                        cfg.diff.ignore_whitespace,
                        |c| c.diff.ignore_whitespace ^= true,
                        "diff-ws",
                        t,
                    ),
                    toggle_field(
                        glyph::LIST_TREE,
                        SettingsItem::TreeView.label(t),
                        cfg.diff.tree_file_list,
                        |c| c.diff.tree_file_list ^= true,
                        "diff-tree",
                        t,
                    ),
                    toggle_field(
                        glyph::EYE_OFF,
                        SettingsItem::HideReviewed.label(t),
                        cfg.diff.hide_reviewed_files,
                        |c| c.diff.hide_reviewed_files ^= true,
                        "diff-hide-reviewed",
                        t,
                    ),
                    toggle_field(
                        glyph::UNFOLD_VERTICAL,
                        SettingsItem::AutoExpand.label(t),
                        cfg.diff.auto_expand_description,
                        |c| c.diff.auto_expand_description ^= true,
                        "diff-auto-expand",
                        t,
                    ),
                ],
                t,
            ),
            form_section(
                settings::lfs_and_submodules(),
                [
                    toggle_field(
                        glyph::DATABASE,
                        SettingsItem::HideLfs.label(t),
                        cfg.diff.hide_git_lfs,
                        |c| c.diff.hide_git_lfs ^= true,
                        "diff-lfs",
                        t,
                    ),
                    toggle_field(
                        glyph::SUBMODULE,
                        SettingsItem::ShowSubmoduleChanges.label(t),
                        cfg.diff.show_git_submodule_changes,
                        |c| c.diff.show_git_submodule_changes ^= true,
                        "diff-submodules",
                        t,
                    ),
                ],
                t,
            ),
        ])
        .into_any_element()
}
