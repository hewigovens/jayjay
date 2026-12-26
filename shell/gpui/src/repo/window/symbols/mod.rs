//! Go to definition: looking up a name from the diff, jumping to where it is defined, and the panel that lists what was found.

mod lookup;
mod menu;
mod navigation;
mod panel;
mod preview;
mod state;

pub(super) use navigation::symbol_back_button;
pub(super) use panel::symbol_panel_overlay;
pub(crate) use state::{DiffPointer, SymbolClick, SymbolNavigation, SymbolPanel};
