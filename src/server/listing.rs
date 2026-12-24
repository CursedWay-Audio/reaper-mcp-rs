//! The paged list tools (#237, #252).

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{to_args, ReaperMcp};
use crate::{args::*, bridge::bridge_tool, paging::PageSizes};

#[tool_router(router = listing_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "List REAPER tracks with zero-based indexes, names, GUIDs, volume and more. Returns 50 tracks by default; `next_offset` is set when more remain. `name` filters by a part of the name, `folder` keeps the tracks inside one folder track. `compact` returns each track as an array with fewer fields."
    )]
    async fn list_tracks(&self, Parameters(args): Parameters<ListTracksArgs>) -> CallToolResult {
        let mut args = to_args(&args);
        PageSizes::from_env().fill("list_tracks", &mut args);
        bridge_tool(&self.bridge, "list_tracks", args).await
    }

    #[tool(
        description = "List the parameters of an FX with names, normalized values and formatted values (real units). Returns 200 parameters by default; `next_offset` is set when more remain. `name` filters by a part of the name. `compact` returns each parameter as an array."
    )]
    async fn list_fx_params(
        &self,
        Parameters(args): Parameters<ListFxParamsArgs>,
    ) -> CallToolResult {
        let mut args = to_args(&args);
        PageSizes::from_env().fill("list_fx_params", &mut args);
        bridge_tool(&self.bridge, "list_fx_params", args).await
    }

    #[tool(
        description = "List media items on a track with position, length, gain, mute, take pan, take channel mode, source channel count and source file. Take pan acts before the track FX. Returns 50 items by default (`item_count` says how many there are); `next_offset` is set when more remain."
    )]
    async fn list_items(&self, Parameters(args): Parameters<ListItemsArgs>) -> CallToolResult {
        let mut args = to_args(&args);
        PageSizes::from_env().fill("list_items", &mut args);
        bridge_tool(&self.bridge, "list_items", args).await
    }

    #[tool(
        description = "The whole project in one call: tracks with folder structure, fader, pan, mute, FX, sends and item counts, plus the master FX. Compare two snapshots to see what changed. Returns 50 tracks by default (`track_count` says how many there are); `next_offset` is set when more remain."
    )]
    async fn project_snapshot(
        &self,
        Parameters(args): Parameters<ProjectSnapshotArgs>,
    ) -> CallToolResult {
        let mut args = to_args(&args);
        PageSizes::from_env().fill("project_snapshot", &mut args);
        bridge_tool(&self.bridge, "project_snapshot", args).await
    }
}
