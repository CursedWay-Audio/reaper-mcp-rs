//! Split, duplicate, take, stretch marker and take marker tools.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = takes_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Split every item of the given tracks that crosses a position (seconds, or bar and beat). The right part plays on from where the left part stops. Returns how many items were split."
    )]
    async fn split_items(&self, Parameters(args): Parameters<SplitItemsArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "split_items", to_args(&args)).await
    }

    #[tool(
        description = "Repeat items of one track after themselves: count copies of the block, each shifted by one more offset_seconds (default: the block's length, so the copies follow it back to back). Takes, MIDI, fades and FX are kept. Returns the new items' positions."
    )]
    async fn duplicate_items(
        &self,
        Parameters(args): Parameters<DuplicateItemsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "duplicate_items", to_args(&args)).await
    }

    #[tool(
        description = "Glue the given items of one track into one new item, rendered with their FX (REAPER's glue, ignoring the time selection). Other items keep their selection; the glued item ends up selected. Returns its index, position and length."
    )]
    async fn glue_items(&self, Parameters(args): Parameters<GlueItemsArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "glue_items", to_args(&args)).await
    }

    #[tool(
        description = "Render an item with its take and track FX into a new take (REAPER's apply FX to items, stereo), keeping the original as another take. The frozen take becomes active. Returns the item's takes."
    )]
    async fn freeze_item_fx(&self, Parameters(args): Parameters<ItemRefArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "freeze_item_fx", to_args(&args)).await
    }

    #[tool(
        description = "Add a take with the active take's content reversed, keeping the original as another take. The reversed take becomes active."
    )]
    async fn reverse_items(&self, Parameters(args): Parameters<ItemRefArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "reverse_items", to_args(&args)).await
    }

    #[tool(description = "List the takes of an item: name, source file and which one is active.")]
    async fn list_takes(&self, Parameters(args): Parameters<ItemRefArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "list_takes", to_args(&args)).await
    }

    #[tool(
        description = "Add a take that plays another audio file to an item (for comp takes or alternatives). The active take, or active empty take lane, stays unless activate is true. Returns the takes."
    )]
    async fn add_take(&self, Parameters(args): Parameters<AddTakeArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "add_take", to_args(&args)).await
    }

    #[tool(
        description = "Spread the takes of one item into items of their own (REAPER's explode takes): in_place, in_order, tracks (a new track per extra take) or lanes (the fixed lanes of the track, for comping). The original item is replaced. Returns the mode, the number of takes and the tracks added."
    )]
    async fn explode_takes(
        &self,
        Parameters(args): Parameters<ExplodeTakesArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "explode_takes", to_args(&args)).await
    }

    #[tool(
        description = "Keep only the active take of an item and delete the other takes (REAPER's crop to active take). Returns the takes that are left."
    )]
    async fn crop_to_active_take(
        &self,
        Parameters(args): Parameters<ItemRefArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "crop_to_active_take", to_args(&args)).await
    }

    #[tool(
        description = "Choose the active take of an item by its index from list_takes, an empty take lane included. Returns the takes."
    )]
    async fn set_active_take(
        &self,
        Parameters(args): Parameters<SetActiveTakeArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_active_take", to_args(&args)).await
    }

    #[tool(
        description = "List the stretch markers of an item's active take: position on the item and the source position that plays there."
    )]
    async fn list_stretch_markers(
        &self,
        Parameters(args): Parameters<ItemRefArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "list_stretch_markers", to_args(&args)).await
    }

    #[tool(
        description = "Replace the stretch markers of an item's active take (an empty list removes them). Moving a marker's source_position away from its position stretches the audio between markers. Returns the markers."
    )]
    async fn set_stretch_markers(
        &self,
        Parameters(args): Parameters<SetStretchMarkersArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_stretch_markers", to_args(&args)).await
    }

    #[tool(
        description = "List the take markers of an item's active take: source position, name and color."
    )]
    async fn list_take_markers(&self, Parameters(args): Parameters<ItemRefArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "list_take_markers", to_args(&args)).await
    }

    #[tool(
        description = "Replace the take markers of an item's active take (named points in its source, an empty list removes them). Returns the markers."
    )]
    async fn set_take_markers(
        &self,
        Parameters(args): Parameters<SetTakeMarkersArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_take_markers", to_args(&args)).await
    }

    #[tool(
        description = "List the fixed item lanes of a track: per lane its name, whether it plays and the item indexes on it. explode_takes with mode lanes makes lanes from takes."
    )]
    async fn list_track_lanes(
        &self,
        Parameters(args): Parameters<TrackLanesArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "list_track_lanes", to_args(&args)).await
    }

    #[tool(
        description = "Comp by lane: play only this fixed item lane of a track (one undo step). Returns the lanes. To mix parts of several takes, split the items first (split_items); choosing comp areas within a lane is not covered."
    )]
    async fn select_comp_lane(
        &self,
        Parameters(args): Parameters<SelectCompLaneArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "select_comp_lane", to_args(&args)).await
    }

    #[tool(
        description = "Prepare recording of one range without starting it: sets the time selection and loop to the range (seconds or bars), then mode punch turns on time selection auto-punch and puts the cursor lead_in_seconds before it, mode loop sets the normal record mode, repeat on and the cursor at the start. Returns what was set, the armed tracks and a warning when none is armed. Start with transport record."
    )]
    async fn set_record_range(
        &self,
        Parameters(args): Parameters<SetRecordRangeArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_record_range", to_args(&args)).await
    }
}
