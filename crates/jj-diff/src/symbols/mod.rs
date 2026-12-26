mod declarations;
mod occurrences;

#[cfg(test)]
mod tests;

pub use jayjay_primitives::SymbolKind;
pub use occurrences::{SymbolOccurrence, SymbolRole, symbol_occurrences};

use crate::syntax::language_for;

/// The language whose declarations can be told apart in `path`, by extension only.
pub fn symbol_language(path: &str) -> Option<&'static str> {
    let language = language_for(path, "");
    declarations::is_supported(language).then_some(language)
}
