pub mod actions;
pub mod cli_install;
pub mod config;
mod control;
mod error_text;
pub mod feedback;
pub mod fetch_times;
pub mod fonts;
pub mod fs_watcher;
mod gpui_assets;
pub mod key_caps;
pub mod links;
pub mod menus;
pub mod rating_prompt;
pub mod recent_revsets;
pub mod repositories;
pub(crate) mod runtime;
#[cfg(all(feature = "screenshot", debug_assertions))]
mod screenshot;
pub(crate) mod shortcut_action;
pub(crate) mod shortcut_chord;
pub(crate) mod stall_monitor;
pub mod startup_window;
pub mod telemetry;
pub mod theme;
pub mod tools;
mod window;

pub(crate) use error_text::error_text;
pub use window::window_options;
pub(crate) use window::{centered_window_options, find_window, open_window, open_window_task};

pub(crate) const APP_ID: &str = "dev.hewig.JayJay";
