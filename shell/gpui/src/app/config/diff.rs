use jayjay_core::ColorTheme;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct DiffConfig {
    pub image_mode: String,
    pub side_by_side: bool,
    pub syntax_aware: bool,
    pub(crate) ignore_whitespace: bool,
    pub hide_git_lfs: bool,
    #[serde(rename = "enable_git_submodule_support")]
    pub show_git_submodule_changes: bool,
    pub tree_file_list: bool,
    pub show_all_file_diffs: bool,
    pub hide_reviewed_files: bool,
    pub auto_expand_description: bool,
    pub palette: ThemeSelection,
}

impl Default for DiffConfig {
    fn default() -> Self {
        Self {
            image_mode: jayjay_core::image_diff::ImageDiffMode::SideBySide
                .id()
                .into(),
            side_by_side: false,
            syntax_aware: false,
            ignore_whitespace: false,
            hide_git_lfs: true,
            show_git_submodule_changes: false,
            tree_file_list: false,
            show_all_file_diffs: false,
            hide_reviewed_files: false,
            auto_expand_description: false,
            palette: ThemeSelection::default(),
        }
    }
}

/// Stored theme ids, kept verbatim even when this build does not know them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct ThemeSelection {
    pub light: String,
    pub dark: String,
}

impl Default for ThemeSelection {
    fn default() -> Self {
        Self {
            light: ColorTheme::default_id(false).to_owned(),
            dark: ColorTheme::default_id(true).to_owned(),
        }
    }
}

impl ThemeSelection {
    pub fn resolve(&self, is_dark: bool) -> ColorTheme {
        ColorTheme::resolve(if is_dark { &self.dark } else { &self.light }, is_dark)
    }
}
