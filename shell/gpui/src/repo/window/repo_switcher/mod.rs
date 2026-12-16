mod controller;
mod model;
mod rows;
mod sections;
mod view;

pub(crate) use model::{RepoSwitcherBounds, RepoSwitcherScope, RepoSwitcherState};
pub(crate) use view::render_repo_switcher;
