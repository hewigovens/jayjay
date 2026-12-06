mod archive;
mod delimited;
mod ipynb;
mod markdown;
mod plist;
mod registry;
mod sarif;
mod types;

use crate::types::*;

#[derive(Clone, Copy)]
pub struct FormatInput<'a> {
    pub path: &'a str,
    pub old: Option<&'a [u8]>,
    pub new: Option<&'a [u8]>,
}

pub struct ProjectionPair {
    pub old_content: Option<String>,
    pub new_content: Option<String>,
    pub projection: DiffProjection,
}

pub use registry::PathProjection;

pub fn path_projection(path: &str, mode: DiffProjectionMode) -> PathProjection {
    registry::path_projection(path, mode)
}

pub fn projection_for_input(
    input: FormatInput<'_>,
    mode: DiffProjectionMode,
) -> Option<DiffProjection> {
    registry::projection_for_input(input, mode)
}

pub fn project_pair(input: FormatInput<'_>) -> Option<JayResult<ProjectionPair>> {
    registry::project_pair(input)
}
