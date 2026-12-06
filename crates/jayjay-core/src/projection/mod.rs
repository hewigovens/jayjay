#[cfg(feature = "projections")]
pub mod formats;
mod view;

pub use view::{
    DiffProjectionPlugin, ProjectionView, active_help, cache_identity, default_mode, help,
    opens_automatically, shows_banner, shows_source_toggle, svg_opens_preview, title,
};
