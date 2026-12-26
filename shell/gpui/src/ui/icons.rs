//! Octicons glyphs from `assets/fonts/Octicons.ttf`, which `scripts/octicons-font.py` builds from the constants below.
//!
//! Use `icon(glyph)` to render an icon span; pass `glyph::COPY` etc.

use gpui::{Div, ParentElement, SharedString, Styled, div, rgb};

use crate::app::theme::ui_size;

const FONT: &str = "Octicons";
pub(crate) const SETI_FONT: &str = "seti";
/// Prefix of the app marks keyed by `jayjay_core::ToolMark::name`.
pub const MARK_PREFIX: &str = "marks/";
pub const SYNC_PULL_SVG: &str = "icons/sync-pull.svg";
pub const SYNC_PUSH_SVG: &str = "icons/sync-push.svg";
pub const EXPAND_VERTICAL_SVG: &str = "icons/expand-vertical.svg";
pub const COLLAPSE_VERTICAL_SVG: &str = "icons/collapse-vertical.svg";
pub const IMAGE_SIDE_BY_SIDE_SVG: &str = "icons/image-side-by-side.svg";
pub const IMAGE_SWIPE_SVG: &str = "icons/image-swipe.svg";
pub const IMAGE_ONION_SKIN_SVG: &str = "icons/image-onion-skin.svg";
pub const CLOCK_SVG: &str = "icons/clock.svg";
pub const CHANGE_COMMIT_SVG: &str = "icons/change-commit.svg";
pub const CHECK_SVG: &str = "icons/check.svg";
/// Full color, drawn with `img` rather than tinted with `svg`.
pub const HEART_CIRCLE_SVG: &str = "icons/heart-circle.svg";

/// Every SVG the shell renders, paired with its bytes, so registering an icon is one entry here rather than a constant plus a match arm in the asset source.
pub const SVG_ASSETS: &[(&str, &[u8])] = &[
    (
        SYNC_PULL_SVG,
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/sync.pull.imageset/sync.pull.svg"
        ),
    ),
    (
        SYNC_PUSH_SVG,
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/sync.push.imageset/sync.push.svg"
        ),
    ),
    (
        EXPAND_VERTICAL_SVG,
        include_bytes!("../../assets/icons/expand-vertical.svg"),
    ),
    (
        COLLAPSE_VERTICAL_SVG,
        include_bytes!("../../assets/icons/collapse-vertical.svg"),
    ),
    (
        IMAGE_SIDE_BY_SIDE_SVG,
        include_bytes!("../../assets/icons/image-side-by-side.svg"),
    ),
    (
        IMAGE_SWIPE_SVG,
        include_bytes!("../../assets/icons/image-swipe.svg"),
    ),
    (
        IMAGE_ONION_SKIN_SVG,
        include_bytes!("../../assets/icons/image-onion-skin.svg"),
    ),
    (CLOCK_SVG, include_bytes!("../../assets/icons/clock.svg")),
    (
        CHANGE_COMMIT_SVG,
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/change.commit.imageset/change.commit.svg"
        ),
    ),
    (CHECK_SVG, include_bytes!("../../assets/icons/check.svg")),
    (
        HEART_CIRCLE_SVG,
        include_bytes!("../../assets/icons/heart-circle.svg"),
    ),
    (
        REFRESH_SVG,
        include_bytes!("../../assets/icons/refresh.svg"),
    ),
    (
        SIDEBAR_LEADING_SVG,
        include_bytes!("../../assets/icons/sidebar-leading.svg"),
    ),
    (PLUS_SVG, include_bytes!("../../assets/icons/plus.svg")),
    (MINUS_SVG, include_bytes!("../../assets/icons/minus.svg")),
    (
        PLUS_MINUS_SVG,
        include_bytes!("../../assets/icons/plus-minus.svg"),
    ),
    (
        ARROW_RIGHT_SVG,
        include_bytes!("../../assets/icons/arrow-right.svg"),
    ),
    (COPY_SVG, include_bytes!("../../assets/icons/copy.svg")),
    (
        "marks/editor.vscode",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/editor.vscode.imageset/editor.vscode.svg"
        ),
    ),
    (
        "marks/editor.vscodium",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/editor.vscodium.imageset/editor.vscodium.svg"
        ),
    ),
    (
        "marks/editor.cursor",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/editor.cursor.imageset/editor.cursor.svg"
        ),
    ),
    (
        "marks/editor.zed",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/editor.zed.imageset/editor.zed.svg"
        ),
    ),
    (
        "marks/editor.vim",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/editor.vim.imageset/editor.vim.svg"
        ),
    ),
    (
        "marks/editor.neovim",
        include_bytes!("../../assets/icons/apps/editor.neovim.svg"),
    ),
    (
        "marks/editor.sublime",
        include_bytes!("../../assets/icons/apps/editor.sublime.svg"),
    ),
    (
        "marks/terminal.iterm",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/terminal.iterm.imageset/terminal.iterm.svg"
        ),
    ),
    (
        "marks/terminal.ghostty",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/terminal.ghostty.imageset/terminal.ghostty.svg"
        ),
    ),
    (
        "marks/terminal.rex",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/terminal.rex.imageset/terminal.rex.svg"
        ),
    ),
    (
        "marks/terminal.tern",
        include_bytes!(
            "../../../mac/Resources/ToolbarIcons.xcassets/terminal.tern.imageset/terminal.tern.svg"
        ),
    ),
    (
        "marks/terminal.gnome-terminal",
        include_bytes!("../../assets/icons/apps/terminal.gnome-terminal.svg"),
    ),
    (
        "marks/terminal.alacritty",
        include_bytes!("../../assets/icons/apps/terminal.alacritty.svg"),
    ),
    (
        "marks/terminal.kitty",
        include_bytes!("../../assets/icons/apps/terminal.kitty.svg"),
    ),
];
pub const REFRESH_SVG: &str = "icons/refresh.svg";
pub const SIDEBAR_LEADING_SVG: &str = "icons/sidebar-leading.svg";
pub const PLUS_SVG: &str = "icons/plus.svg";
pub const MINUS_SVG: &str = "icons/minus.svg";
pub const PLUS_MINUS_SVG: &str = "icons/plus-minus.svg";
pub const ARROW_RIGHT_SVG: &str = "icons/arrow-right.svg";
pub const COPY_SVG: &str = "icons/copy.svg";

pub mod glyph {
    pub const APP_WINDOW: &str = "\u{eb7f}";
    pub const ARROW_CIRCLE_RIGHT: &str = "\u{ebfe}";
    pub const ARROW_DOWN: &str = "\u{ea9a}";
    pub const ARROW_RIGHT: &str = "\u{ea9c}";
    pub const ARROW_UP: &str = "\u{eaa1}";
    pub const ARROW_UP_DOWN: &str = "\u{e37d}";
    pub const ARROW_UTURN_BACK: &str = "\u{eae2}";
    pub const ARROWS_LEFT_RIGHT: &str = "\u{ebcb}";
    pub const A_LARGE_SMALL: &str = "\u{eb69}";
    pub const BIRD: &str = "\u{e0a0}";
    pub const BOOKMARK: &str = "\u{eaa5}";
    pub const BRACES: &str = "\u{ea8b}";
    pub const CARET_DOWN: &str = "\u{eab4}";
    pub const CARET_RIGHT: &str = "\u{eab6}";
    pub const CASE_SENSITIVE: &str = "\u{eab1}";
    pub const CHART_BAR: &str = "\u{eb03}";
    pub const CHECK: &str = "\u{eab2}";
    pub const CLOUD: &str = "\u{ebaa}";
    pub const CLOUD_OFF: &str = "\u{e08d}";
    pub const COLUMNS: &str = "\u{eb56}";
    pub const CONTRAST: &str = "\u{eac6}";
    pub const COPY: &str = "\u{ebcc}";
    pub const DATABASE: &str = "\u{eace}";
    pub const DIFF: &str = "\u{eae1}";
    pub const DOT: &str = "\u{eb8a}";
    pub const EDIT_CODE: &str = "\u{ec68}";
    pub const EXTERNAL_LINK: &str = "\u{eb14}";
    pub const EYE: &str = "\u{ea70}";
    pub const EYE_OFF: &str = "\u{eae7}";
    pub const FILE_CODE: &str = "\u{eae9}";
    pub const FILTER: &str = "\u{eaf1}";
    pub const FOLDER: &str = "\u{ea83}";
    pub const FOLDER_MINUS: &str = "\u{e0d8}";
    pub const GEAR: &str = "\u{eaf8}";
    pub const GIFT: &str = "\u{e0a1}";
    pub const GIT_BRANCH: &str = "\u{ea68}";
    pub const GIT_MERGE: &str = "\u{eafe}";
    pub const GLOBE: &str = "\u{eb01}";
    pub const HEART: &str = "\u{e2a1}";
    pub const HISTORY: &str = "\u{eb37}";
    pub const INFO: &str = "\u{ea74}";
    pub const KEYBOARD: &str = "\u{e2a0}";
    pub const LIGATURE: &str = "\u{eb7e}";
    pub const LIST: &str = "\u{eb17}";
    pub const LIST_CHECKS: &str = "\u{eab3}";
    pub const LIST_TREE: &str = "\u{eb86}";
    pub const MARK_GITHUB: &str = "\u{ea84}";
    pub const PACKAGE: &str = "\u{eb29}";
    pub const PALETTE: &str = "\u{eb5c}";
    pub const PANEL_LEFT: &str = "\u{ebf3}";
    pub const PENCIL: &str = "\u{ea73}";
    pub const PIN: &str = "\u{eb2b}";
    pub const PIN_OFF: &str = "\u{ec9e}";
    pub const PLUS: &str = "\u{ea60}";
    pub const ROWS: &str = "\u{eb57}";
    pub const SEARCH: &str = "\u{ea6d}";
    pub const SHIELD: &str = "\u{eb53}";
    pub const SLIDERS_HORIZONTAL: &str = "\u{eb52}";
    pub const SPARKLE: &str = "\u{ec10}";
    pub const SUBMODULE: &str = "\u{eaec}";
    pub const SYNC: &str = "\u{ea77}";
    pub const TAG: &str = "\u{ea66}";
    pub const TERMINAL: &str = "\u{ea85}";
    pub const TRASH: &str = "\u{ea81}";
    pub const UNFOLD_VERTICAL: &str = "\u{eb73}";
    pub const WARNING: &str = "\u{ea6c}";
    pub const WHITESPACE: &str = "\u{eb7d}";
    pub const WRENCH: &str = "\u{eb6d}";
    pub const X: &str = "\u{ea76}";
    pub const X_CIRCLE: &str = "\u{ea87}";
    pub const ZOOM_IN: &str = "\u{eb81}";
    pub const ZOOM_OUT: &str = "\u{eb82}";
}

/// Render an icon glyph at the given size, using a passed text color.
pub(crate) fn icon(glyph_str: &'static str, size: f32, color: u32) -> Div {
    div()
        .flex_none()
        .font_family(FONT)
        .text_size(ui_size(size))
        .text_color(rgb(color))
        .child(SharedString::from(glyph_str))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jayjay_core::{EDITOR_OPTIONS, TERMINAL_OPTIONS, ToolMark};

    #[test]
    fn every_offered_tool_mark_is_bundled() {
        let marks = EDITOR_OPTIONS
            .iter()
            .filter_map(|(id, _)| ToolMark::editor(id))
            .chain(
                TERMINAL_OPTIONS
                    .iter()
                    .filter_map(|(id, _)| ToolMark::terminal(id)),
            );
        for mark in marks {
            let path = format!("{MARK_PREFIX}{}", mark.name);
            assert!(
                SVG_ASSETS.iter().any(|(name, _)| *name == path),
                "{path} is not bundled"
            );
        }
    }
}
