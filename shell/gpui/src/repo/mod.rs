mod stacked_pr;
pub(crate) mod tabs;
pub mod toggles;
pub(crate) mod toolbar;
pub mod view_model;
pub mod window;

pub(crate) use stacked_pr::CoreStackedPrProvider;
pub use stacked_pr::StackedPrProvider;
pub use tabs::RepoTabs;
pub use window::{ActivePane, FocusStop, RepoWindow, open_repo_window};
