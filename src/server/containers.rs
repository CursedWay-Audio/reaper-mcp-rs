//! FX container, parameter modulation and parameter link tools.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = containers_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "List a track's FX as a tree: containers with the FX inside them, each with its address. An address inside a container works as `fx` in the other FX tools."
    )]
    async fn list_fx_tree(&self, Parameters(args): Parameters<TrackRef>) -> CallToolResult {
        bridge_tool(&self.bridge, "list_fx_tree", to_args(&args)).await
    }

    #[tool(
        description = "Add an empty FX container at the end of a track's FX chain (REAPER 7+). Returns it with its address."
    )]
    async fn create_fx_container(
        &self,
        Parameters(args): Parameters<CreateFxContainerArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "create_fx_container", to_args(&args)).await
    }

    #[tool(
        description = "Move a top-level FX into a top-level container, at a position inside it (default: the end). Returns the FX tree."
    )]
    async fn move_fx_to_container(
        &self,
        Parameters(args): Parameters<MoveFxToContainerArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "move_fx_to_container", to_args(&args)).await
    }

    #[tool(
        description = "Read the modulation of an FX parameter: on/off and baseline, the LFO (shape, speed, strength, phase, tempo sync), the audio control signal (attack, release, dB range, channel) and a parameter link."
    )]
    async fn get_param_modulation(
        &self,
        Parameters(args): Parameters<ParamTargetArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "get_param_modulation", to_args(&args)).await
    }

    #[tool(
        description = "Modulate an FX parameter with an LFO and/or an audio control signal (an envelope follower, for example from a sidechain), or turn modulation off. Fields that are not given keep their value."
    )]
    async fn set_param_modulation(
        &self,
        Parameters(args): Parameters<SetParamModulationArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_param_modulation", to_args(&args)).await
    }

    #[tool(
        description = "Link an FX parameter to another FX parameter on the same track (it follows with a scale and offset), or remove the link with active=false."
    )]
    async fn set_param_link(
        &self,
        Parameters(args): Parameters<SetParamLinkArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_param_link", to_args(&args)).await
    }
}
