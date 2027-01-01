use std::path::Path;

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use jayjay_core::diff::ColumnCount;

use crate::app::fonts::{CodeText as _, mono_advance};
use crate::app::theme::{Theme, ui_size};
use crate::diff::middle_elide;
use crate::repo::window::RepoWindow;
use crate::ui::icons::{glyph, icon};
use crate::ui::loading::loading_status;
use crate::ui::primitives::button;

const CARD_WIDTH: f32 = 420.;
const CARD_PADDING: f32 = 24.;
const PATH_FONT_SIZE: f32 = 11.;

pub(super) fn repo_init_error_pane(
    repo_path: gpui::SharedString,
    message: gpui::SharedString,
    initializing: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let path = Path::new(repo_path.as_ref());
    let has_jj = path.join(".jj").exists();
    let enclosing = |marker: &str| {
        path.ancestors()
            .skip(1)
            .find(|dir| dir.join(marker).exists())
    };
    let enclosing_jj = enclosing(".jj").filter(|_| !has_jj);
    let enclosing_git = enclosing(".git").filter(|_| !path.join(".git").exists());
    let missing = message.starts_with("repository not found at ");
    let remote = jayjay_core::ssh::RemoteLocation::from_path(path).is_some();
    let can_initialize = if remote {
        missing
    } else {
        path.is_dir() && !has_jj && enclosing_jj.is_none()
    };
    // Any other message, e.g. a failed init, is a real error.
    let needs_setup = can_initialize && missing;
    let (glyph, color, title, message): (_, _, _, gpui::SharedString) =
        if let Some(root) = enclosing_jj {
            (
                glyph::INFO,
                t.fg_dim,
                jayjay_i18n::repo::inside_jj_repository(),
                jayjay_i18n::repo::open_repository_root(&root.display().to_string()).into(),
            )
        } else if let Some(root) = enclosing_git.filter(|_| needs_setup) {
            (
                glyph::INFO,
                t.fg_dim,
                jayjay_i18n::repo::inside_git_repository(),
                jayjay_i18n::repo::open_git_root_or_initialize(&root.display().to_string()).into(),
            )
        } else if !remote && !path.is_dir() {
            (
                glyph::WARNING,
                t.compare_accent,
                jayjay_i18n::repo::failed_to_open_repository(),
                jayjay_i18n::repo::folder_no_longer_exists().into(),
            )
        } else if !needs_setup {
            (
                glyph::WARNING,
                t.compare_accent,
                jayjay_i18n::repo::failed_to_open_repository(),
                repo_init_error_message(message.as_ref(), repo_path.as_ref()),
            )
        } else if path.join(".git").exists() {
            (
                glyph::GIT_BRANCH,
                t.fg_dim,
                jayjay_i18n::repo::set_up_jj_for_git_repository(),
                jayjay_i18n::repo::git_history_stays().into(),
            )
        } else {
            (
                glyph::FOLDER,
                t.fg_dim,
                jayjay_i18n::repo::no_repository_here_yet(),
                jayjay_i18n::repo::jj_git_init_creates_repository().into(),
            )
        };

    let advance = mono_advance(cx, px(t.scaled_code_font_size(PATH_FONT_SIZE)));
    let path_width = t.scaled_font_size(CARD_WIDTH - 2. * CARD_PADDING);
    let path_cols = ColumnCount::new((path_width / f32::from(advance)) as u32);

    let mut actions = div().flex().justify_center();
    if can_initialize {
        let label = if initializing {
            jayjay_i18n::repo::initializing_ellipsis()
        } else {
            jayjay_i18n::repo::initialize_jj()
        };
        let mut init_button = button("repo-init", label, t, true);
        if !initializing {
            init_button = init_button.on_click(cx.listener(|view, _, _, cx| {
                let task = view.vm.update(cx, |vm, cx| vm.initialize_repo(cx));
                task.detach();
            }));
        }
        actions = actions.child(init_button);
    }

    div()
        .id("repo-init-pane")
        .flex()
        .flex_1()
        .size_full()
        .items_center()
        .justify_center()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(ui_size(14.))
                .max_w(px(t.scaled_font_size(CARD_WIDTH)))
                .px(px(t.scaled_font_size(CARD_PADDING)))
                .child(icon(glyph, 40., color))
                .child(
                    div()
                        .text_size(ui_size(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.fg))
                        .child(title),
                )
                .child(
                    div()
                        .code_text(PATH_FONT_SIZE, t)
                        .text_color(rgb(t.fg_faint))
                        .child(two_line_path(&repo_path, path_cols)),
                )
                .child(
                    div()
                        .text_size(ui_size(12.))
                        .line_height(ui_size(18.))
                        .text_color(rgb(t.fg_dim))
                        .text_align(gpui::TextAlign::Center)
                        .child(message),
                )
                .child(actions),
        )
        .into_any_element()
}

/// Shown while the repo is opening off the main thread (see `RepoViewModel::open_async`).
pub(super) fn repo_loading_pane(t: &Theme) -> AnyElement {
    loading_status(jayjay_i18n::repo::opening_repository_ellipsis(), t)
}

fn repo_init_error_message(message: &str, repo_path: &str) -> gpui::SharedString {
    let without_path = message.replace(repo_path, &jayjay_i18n::repo::this_path());
    without_path
        .trim()
        .trim_start_matches("repository not found at ")
        .trim()
        .trim_start_matches(':')
        .trim()
        .into()
}

/// GPUI's middle truncation is single-line.
fn two_line_path(path: &str, cols: ColumnCount) -> String {
    use unicode_segmentation::UnicodeSegmentation;
    use unicode_width::UnicodeWidthStr;
    let cols = cols.max(ColumnCount::ONE);
    let mut lines = vec![String::new()];
    let mut used = ColumnCount::ZERO;
    for grapheme in middle_elide(path, cols.saturating_add(cols)).graphemes(true) {
        let width = ColumnCount::from_len(grapheme.width());
        if used.saturating_add(width) > cols {
            lines.push(String::new());
            used = ColumnCount::ZERO;
        }
        used = used.saturating_add(width);
        lines.last_mut().unwrap().push_str(grapheme);
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use jayjay_core::diff::ColumnCount;

    use super::two_line_path;

    #[test]
    fn long_paths_elide_in_the_middle_to_two_lines() {
        assert_eq!(two_line_path("/a/b", ColumnCount::new(10)), "/a/b");
        assert_eq!(
            two_line_path("/abcdefghij/klmnopqrst", ColumnCount::new(6)),
            "/abcd…\nopqrst"
        );
    }
}
