//! Tools for single markers and the tempo map.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};
use serde_json::json;

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = markers_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Change one marker or region by its number: name, position, end (regions) or color. Fields that are not given keep their value. Returns all markers."
    )]
    async fn set_marker(&self, Parameters(args): Parameters<SetMarkerArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "set_marker", to_args(&args)).await
    }

    #[tool(
        description = "Delete one marker or region by its number. Returns the remaining markers."
    )]
    async fn delete_marker(
        &self,
        Parameters(args): Parameters<DeleteMarkerArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "delete_marker", to_args(&args)).await
    }

    #[tool(
        description = "List the tempo map: every tempo and time signature marker with its time (seconds and bar.beat), BPM and the time signature in effect there."
    )]
    async fn get_tempo_map(&self) -> CallToolResult {
        bridge_tool(&self.bridge, "get_tempo_map", json!({})).await
    }
}
