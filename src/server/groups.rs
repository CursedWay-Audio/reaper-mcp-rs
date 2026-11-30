//! Global automation override, track group and selection tools.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};
use serde_json::json;

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = groups_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Set the global automation override for all tracks (none, trim_read, read, touch, write, latch, bypass). Track modes are set with set_track automation_mode."
    )]
    async fn set_global_automation_override(
        &self,
        Parameters(args): Parameters<SetGlobalAutomationOverrideArgs>,
    ) -> CallToolResult {
        bridge_tool(
            &self.bridge,
            "set_global_automation_override",
            to_args(&args),
        )
        .await
    }

    #[tool(
        description = "Add a track to a track group (1-64) for some parameters (volume, pan, mute, solo, record_arm …) as lead, follower or both, or remove it with member=false. Returns the track's groups."
    )]
    async fn set_track_group(
        &self,
        Parameters(args): Parameters<SetTrackGroupArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_track_group", to_args(&args)).await
    }

    #[tool(
        description = "List the track groups a track belongs to, with the parameters it leads and follows in each."
    )]
    async fn get_track_groups(&self, Parameters(args): Parameters<TrackRef>) -> CallToolResult {
        bridge_tool(&self.bridge, "get_track_groups", to_args(&args)).await
    }

    #[tool(
        description = "Select tracks (replacing the selection, or adding with add=true); an empty list clears it. Some REAPER actions work on the selected tracks. Returns the selection."
    )]
    async fn select_tracks(
        &self,
        Parameters(args): Parameters<SelectTracksArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "select_tracks", to_args(&args)).await
    }

    #[tool(
        description = "Select items by track and item index (replacing the selection, or adding with add=true); an empty list clears it. Returns the selection."
    )]
    async fn select_items(&self, Parameters(args): Parameters<SelectItemsArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "select_items", to_args(&args)).await
    }

    #[tool(
        description = "Read the selected tracks and items (track indexes, and track and item index pairs)."
    )]
    async fn get_selection(&self) -> CallToolResult {
        bridge_tool(&self.bridge, "get_selection", json!({})).await
    }
}
