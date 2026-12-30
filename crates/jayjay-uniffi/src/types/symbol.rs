use jayjay_core::diff::PointedSymbol;
#[cfg(feature = "desktop")]
use jayjay_core::{SymbolKind, SymbolLocation, SymbolSearch};

#[cfg(feature = "desktop")]
#[uniffi::remote(Enum)]
pub enum SymbolKind {
    Function,
    Type,
    Value,
    Module,
    Macro,
}

#[cfg(feature = "desktop")]
#[uniffi::remote(Record)]
pub struct SymbolLocation {
    pub path: String,
    pub line: u32,
    pub text: String,
    pub kind: Option<SymbolKind>,
    pub container: Option<String>,
    pub is_added: bool,
    pub is_in_working_copy: bool,
}

#[cfg(feature = "desktop")]
#[uniffi::remote(Record)]
pub struct SymbolSearch {
    pub definitions: Vec<SymbolLocation>,
    pub references: Vec<SymbolLocation>,
}

#[uniffi::remote(Record)]
pub struct PointedSymbol {
    pub name: String,
    pub start: u32,
    pub length: u32,
}
