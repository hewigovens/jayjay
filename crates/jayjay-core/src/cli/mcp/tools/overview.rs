use std::path::Path;

use serde_json::{Value, json};

use super::arguments::RepoArg;
use crate::JayResult;
use crate::cli::mcp::protocol::ToolCallOutput;
use crate::repo::Repo;

pub(super) fn overview_lanes(args: RepoArg) -> JayResult<ToolCallOutput> {
    let snapshot = Repo::open(Path::new(&args.repo))?.overview_snapshot()?;
    let lanes: Vec<Value> = snapshot
        .lane_ids()
        .into_iter()
        .zip(&snapshot.overview.lanes)
        .map(|(id, lane)| {
            let mut lane = json!(lane);
            lane["id"] = id.into();
            lane
        })
        .collect();
    Ok(ToolCallOutput::ok_json(&json!({
        "lanes": lanes,
        "workspaces": snapshot.workspaces,
    })))
}
