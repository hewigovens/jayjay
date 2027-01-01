use jayjay_core::theme::{DiffThemeColors, RepoColors, ThemeSeed, mix};

use super::{SyntaxColors, Theme};
use crate::app::config::AppConfig;

impl Theme {
    pub(crate) fn from_seed(seed: &ThemeSeed, diff: DiffThemeColors, repo: RepoColors) -> Self {
        let dark = seed.is_dark();
        let bg = seed.background;
        let fg = seed.foreground;
        let pick = |on_dark: f32, on_light: f32| if dark { on_dark } else { on_light };
        let tag_bg = mix(bg, fg, pick(0.09, 0.075));
        // SwiftUI paints the default light side panels with the plain background.
        let navigation = repo.navigation_bg.unwrap_or(bg);
        let toolbar_group = mix(navigation, fg, pick(0.06, 0.045));
        let tag_fg = mix(fg, bg, pick(0.15, 0.25));
        Self {
            is_dark: dark,
            font_size: AppConfig::DEFAULT_FONT_SIZE,
            code_font_size: AppConfig::DEFAULT_FONT_SIZE,
            code_line_spacing: AppConfig::MIN_LINE_SPACING,

            sidebar_bg: navigation,
            detail_bg: bg,
            header_bg: if dark { seed.surface } else { bg },
            row_alt_bg: mix(bg, fg, pick(0.06, 0.045)),
            sidebar_row_alt_bg: toolbar_group,
            // Leans toward the accent to stay visible on the dark side panels.
            selected_bg: if dark {
                mix(seed.selection, seed.accent, 0.15)
            } else {
                seed.selection
            },

            fg,
            fg_dim: seed.muted,
            fg_faint: mix(fg, bg, 0.55),

            border: seed.border,
            row_border: mix(bg, fg, pick(0.08, 0.065)),
            sidebar_row_border: mix(navigation, fg, pick(0.08, 0.065)),

            selected_accent: seed.accent,
            success_fg: diff.text_added,
            added_fg: diff.gutter_added_fg,
            removed_fg: diff.gutter_removed_fg,
            wc_accent: mix(seed.orange, 0x000000, pick(0., 0.1)),
            compare_bg: seed.tint(seed.orange, pick(0.14, 0.09)),
            compare_accent: seed.orange,
            dag_line: repo.graph_line,
            dag_edge: repo.graph_line,
            dag_node: seed.muted,

            tag_bg,
            tag_fg,
            tag_wc_bg: mix(bg, repo.workspace, pick(0.15, 0.18)),
            tag_wc_fg: repo.workspace,
            tag_conflict_bg: seed.tint(seed.red, pick(0.25, 0.14)),
            tag_conflict_fg: seed.ink(seed.red),
            tag_divergent_bg: seed.tint(seed.orange, pick(0.25, 0.16)),
            tag_divergent_fg: seed.orange,
            tag_bookmark_bg: mix(bg, repo.bookmark, pick(0.16, 0.14)),
            tag_bookmark_fg: fg,
            tag_bookmark_icon: repo.bookmark,
            change_id_prefix: repo.change_id_prefix,
            commit_id_prefix: repo.commit_id_prefix,
            tag_tag_bg: mix(bg, repo.commit_id_prefix, pick(0.16, 0.12)),
            tag_tag_fg: fg,
            tag_tag_icon: repo.commit_id_prefix,

            diff_added_bg: diff.added_bg,
            diff_removed_bg: diff.removed_bg,
            diff_context_bg: diff.context_bg,
            diff_separator_bg: diff.separator_bg,
            media_frame_bg: repo.media_frame_bg,
            diff_conflict_header_bg: diff.conflict_header_bg,
            diff_conflict_section_bg: diff.conflict_section_bg,
            diff_conflict_content_bg: diff.conflict_content_bg,
            diff_conflict_header_fg: diff.conflict_header_fg,
            diff_conflict_section_fg: diff.conflict_section_fg,
            diff_conflict_stripe: diff.conflict_stripe,
            diff_added_word_bg: diff.added_word_bg,
            diff_removed_word_bg: diff.removed_word_bg,
            diff_gutter_bg: diff.gutter_bg,
            diff_gutter_fg: diff.gutter_fg,
            diff_gutter_added_fg: diff.gutter_added_fg,
            diff_gutter_removed_fg: diff.gutter_removed_fg,
            diff_text_context: diff.text_context,
            diff_text_added: diff.text_added,
            diff_text_removed: diff.text_removed,
            diff_text_dim: diff.text_dim,

            syntax: SyntaxColors::of(&diff),

            tag_added_bg: seed.tint(seed.green, pick(0.35, 0.16)),
            tag_added_fg: seed.ink(seed.green),
            tag_removed_bg: seed.tint(seed.red, pick(0.40, 0.09)),
            tag_removed_fg: seed.ink(seed.red),
            // Modified shares renamed's blue so orange reads as divergent/warning only.
            tag_modified_bg: seed.tint(seed.blue, pick(0.40, 0.14)),
            tag_modified_fg: seed.ink(seed.blue),
            tag_renamed_bg: seed.tint(seed.blue, pick(0.40, 0.14)),
            tag_renamed_fg: seed.ink(seed.blue),

            file_added_color: repo.file_added,
            file_removed_color: repo.file_removed,
            file_modified_color: repo.file_modified,
            file_renamed_color: repo.file_renamed,
            file_badge_added_fg: seed.deep(repo.file_added),
            file_badge_removed_fg: seed.deep(repo.file_removed),
            file_badge_modified_fg: seed.deep(repo.file_modified),
            note_accent: repo.note_accent,
            bisect_accent: seed.magenta,
            bisect_bar_bg: mix(bg, seed.magenta, 0.08),

            error_fg: if dark {
                mix(seed.red, fg, 0.25)
            } else {
                mix(seed.red, 0x000000, 0.3)
            },

            warning_fg: seed.orange,
            warning_bar_bg: mix(bg, seed.orange, 0.08),
            error_bar_bg: mix(bg, seed.red, 0.08),

            find_match_bg: diff.find_match_bg,
            find_match_fg: diff.find_match_fg,
            find_other_match_bg: diff.find_other_match_bg(),
            find_other_match_fg: diff.find_other_match_fg(),

            switch_active_bg: seed.accent,
            switch_inactive_bg: mix(bg, fg, 0.16),
            switch_thumb: ThemeSeed::light().background,
            toggle_active_bg: seed.tint(seed.blue, pick(0.28, 0.14)),
            toggle_active_fg: seed.ink(seed.blue),
            toggle_inactive_bg: tag_bg,
            toggle_inactive_fg: tag_fg,

            toolbar_group_bg: toolbar_group,
            toolbar_hover_bg: mix(toolbar_group, fg, pick(0.1, 0.08)),
            toolbar_field_bg: mix(bg, fg, pick(0.04, 0.035)),
        }
    }
}
