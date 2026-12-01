#![forbid(unsafe_code)]

mod fluent;
mod langs;
mod markdown;
mod names;
mod scanner;
mod shell;
mod spans;
mod spec;
mod xml;

pub(crate) use markdown::document_spans;
pub use markdown::markdown_fence_languages;
pub use scanner::supports;
pub(crate) use scanner::{groups_by_indent, highlight, scan};
