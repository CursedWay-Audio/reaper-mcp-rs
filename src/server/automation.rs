//! Take envelope, automation item and delete envelope tools.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = automation_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "List the envelopes of an item's active take (Volume, Pan, Mute, Pitch, take FX parameters) with their state, point count and value range."
    )]
    async fn list_take_envelopes(
        &self,
        Parameters(args): Parameters<ItemRefArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "list_take_envelopes", to_args(&args)).await
    }

    #[tool(
        description = "Write the points of a take envelope of an item's active take (Volume with value_db, Pan, Mute, Pitch in semitones), creating it if missing. Times are seconds from the item start."
    )]
    async fn set_take_envelope_points(
        &self,
        Parameters(args): Parameters<SetTakeEnvelopePointsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_take_envelope_points", to_args(&args)).await
    }

    #[tool(
        description = "Read the points of a track, FX parameter or take envelope: time, value (value_db for volume), shape and tension, with a time range, limit and offset. The result can be given to set_envelope_points unchanged; a part of the envelope carries start and end so that only that part is replaced. Points inside automation items are not included."
    )]
    async fn get_envelope_points(
        &self,
        Parameters(args): Parameters<GetEnvelopePointsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "get_envelope_points", to_args(&args)).await
    }

    #[tool(
        description = "List the automation items on a track or FX parameter envelope: pool, position, length, start offset, rate, baseline, amplitude, loop."
    )]
    async fn list_automation_items(
        &self,
        Parameters(args): Parameters<EnvelopeRefArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "list_automation_items", to_args(&args)).await
    }

    #[tool(
        description = "Insert an automation item on an existing track or FX parameter envelope: from the envelope points in its range, or as a new instance of a pool. Returns the automation items."
    )]
    async fn insert_automation_item(
        &self,
        Parameters(args): Parameters<InsertAutomationItemArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "insert_automation_item", to_args(&args)).await
    }

    #[tool(
        description = "Change an automation item: position, length, start offset, rate, baseline, amplitude or loop. Returns the automation items."
    )]
    async fn set_automation_item(
        &self,
        Parameters(args): Parameters<SetAutomationItemArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_automation_item", to_args(&args)).await
    }

    #[tool(
        description = "Delete one automation item from an envelope. Returns the remaining automation items."
    )]
    async fn delete_automation_item(
        &self,
        Parameters(args): Parameters<AutomationItemRefArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "delete_automation_item", to_args(&args)).await
    }

    #[tool(
        description = "Delete a track envelope (Volume, Pan …) or an FX parameter envelope with all its points and automation items: the lane is removed from the track."
    )]
    async fn delete_envelope(
        &self,
        Parameters(args): Parameters<EnvelopeRefArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "delete_envelope", to_args(&args)).await
    }
}
