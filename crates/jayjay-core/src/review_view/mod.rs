//! The JSON `@jayjay/review-web` renders, shared by its WASM engine and `jayjay review serve`.
#[cfg(feature = "review-view")]
mod bundle;
#[cfg(feature = "review-view")]
mod file_projection;
mod render;
#[cfg(feature = "review-view")]
mod session;

#[cfg(feature = "review-server")]
pub(crate) use bundle::{FileKind, ReviewBundle, ReviewFile};
#[cfg(feature = "review-server")]
pub(crate) use file_projection::FileProjection;
pub use render::diff as render_diff;
#[cfg(feature = "review-view")]
pub use session::{ReviewAction, ReviewSession};
