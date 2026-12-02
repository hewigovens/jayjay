macro_rules! config {
    ($build:expr) => {{
        static CONFIG: std::sync::LazyLock<Option<tree_sitter_highlight::HighlightConfiguration>> =
            std::sync::LazyLock::new($build);
        CONFIG.as_ref()
    }};
}

pub(super) use config;
