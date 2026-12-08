use super::ColorTheme;
use crate::theme::{DiffThemeColors, RepoColors, ThemeSeed};

pub(super) fn deep() -> ColorTheme {
    let seed = ThemeSeed {
        background: 0x05080e,
        foreground: 0xdfe5ee,
        surface: 0x0e1119,
        muted: 0xa1aabd,
        border: 0x232b36,
        accent: 0x2474d0,
        selection: 0x1c3453,
        red: 0xf05b50,
        green: 0x49ce68,
        yellow: 0xd9bf65,
        blue: 0x77b4f8,
        magenta: 0xd996ed,
        cyan: 0x57c9c2,
        orange: 0xf2a56a,
    };
    let colors = DiffThemeColors {
        added_bg: 0x0b1b18,
        removed_bg: 0x1b1116,
        added_word_bg: 0x1b3b2e,
        removed_word_bg: 0x401c25,
        separator_bg: 0x151d29,
        text_added: seed.green,
        text_removed: 0xf16b5f,
        tok_keyword: seed.blue,
        tok_string: 0x83c975,
        tok_comment: 0x9bb69e,
        tok_number: seed.orange,
        tok_type: seed.magenta,
        tok_property: seed.cyan,
        ..DiffThemeColors::from_seed(&seed)
    };
    let repo = RepoColors::from_seed(&seed);
    ColorTheme::new("aardvark-deep", "Aardvark Deep", seed, colors, repo)
}
