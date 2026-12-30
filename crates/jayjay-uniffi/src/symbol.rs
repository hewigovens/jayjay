use jayjay_core::diff::DiffSpan;
use jayjay_core::diff::{self, PointedSymbol};
#[cfg(feature = "desktop")]
use jayjay_core::{SymbolLocation, SymbolSearch};

#[cfg(feature = "desktop")]
#[uniffi::export]
fn supports_symbol_search(path: &str) -> bool {
    diff::symbols::symbol_language(path).is_some()
}

#[uniffi::export]
fn symbol_at(spans: Vec<DiffSpan>, offset: u32) -> Option<PointedSymbol> {
    diff::symbol_at(&spans, offset)
}

#[uniffi::export]
fn find_name(spans: Vec<DiffSpan>, name: &str) -> Option<PointedSymbol> {
    diff::find_name(&spans, name)
}

/// Takes only the definitions, since a common name has too many uses to send back.
#[cfg(feature = "desktop")]
#[uniffi::export]
fn symbol_jump_target(
    definitions: Vec<SymbolLocation>,
    path: &str,
    line: Option<u32>,
    shown_paths: Vec<String>,
) -> Option<SymbolLocation> {
    let search = SymbolSearch {
        definitions,
        references: vec![],
    };
    search.jump_target(path, line, &shown_paths).cloned()
}
