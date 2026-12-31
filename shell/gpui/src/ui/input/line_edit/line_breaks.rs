use super::super::sanitize_single_line;

/// How a field holds the line breaks of text put into it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineBreaks {
    #[default]
    AsSpaces,
    /// Every kind as `\n`, for text matched against several lines.
    Kept,
}

impl LineBreaks {
    /// What a line break is drawn as where text stays on one line.
    pub(crate) const SYMBOL: &str = "↵";

    pub(super) fn apply(self, text: &str) -> String {
        match self {
            Self::AsSpaces => sanitize_single_line(text),
            Self::Kept => text.replace("\r\n", "\n").replace('\r', "\n"),
        }
    }
}
