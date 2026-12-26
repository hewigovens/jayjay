mod command;
mod drag;
mod item;
mod label;
mod open;
mod overflow;
mod registry;
mod render;
mod strip;
mod view;

pub use command::TabCommand;
pub(crate) use label::TabIdentity;
pub(crate) use registry::OpenRepoTabs;
pub(crate) use strip::{ROW_HEIGHT as TAB_STRIP_HEIGHT, tab_strip};
pub use view::RepoTabs;
