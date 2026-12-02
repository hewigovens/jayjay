#![forbid(unsafe_code)]

mod calls;
mod clojure;
mod elixir;
mod fluent;
mod git_pattern;
mod heredoc;
mod langs;
mod literals;
mod markdown;
mod names;
mod objc;
mod php;
mod scanner;
mod shell;
mod spans;
mod spec;
mod xml;

pub(crate) use markdown::document_spans;
pub use markdown::markdown_fence_languages;
pub use scanner::supports;
pub(crate) use scanner::{groups_by_indent, highlight, scan};
