//! Hardware output tools.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};
use serde_json::json;

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = outputs_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "List a track's hardware outputs: output channel (1-based) and its name, mono, source channel, level, pan, mute, mode."
    )]
    async fn list_hardware_outputs(
        &self,
        Parameters(args): Parameters<TrackRef>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "list_hardware_outputs", to_args(&args)).await
    }

    #[tool(
        description = "Send a track straight to a hardware output (for a click track, a headphone mix or outboard gear). Returns the new hardware output."
    )]
    async fn create_hardware_output(
        &self,
        Parameters(args): Parameters<CreateHardwareOutputArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "create_hardware_output", to_args(&args)).await
    }

    #[tool(
        description = "Change a hardware output of a track: output channel, mono, source channel, level, pan, mute, mode."
    )]
    async fn set_hardware_output(
        &self,
        Parameters(args): Parameters<SetHardwareOutputArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_hardware_output", to_args(&args)).await
    }

    #[tool(
        description = "Remove a hardware output from a track. Returns the remaining hardware outputs."
    )]
    async fn remove_hardware_output(
        &self,
        Parameters(args): Parameters<HardwareOutputRefArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "remove_hardware_output", to_args(&args)).await
    }

    #[tool(
        description = "List the audio outputs of the machine (1-based channel and name), for hardware outputs."
    )]
    async fn list_outputs(&self) -> CallToolResult {
        bridge_tool(&self.bridge, "list_outputs", json!({})).await
    }
}
