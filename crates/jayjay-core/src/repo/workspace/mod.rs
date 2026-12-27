mod deletion;
mod listing;
mod mutation;
mod prune;
mod update_stale;

pub use listing::workspaces_written_since;
pub(crate) use prune::WorkspacePrune;
