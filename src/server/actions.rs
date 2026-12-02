//! Action discovery: search REAPER's action list and read or set an action's on/off state, so that
//! run_action can be used safely.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = actions_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Search REAPER's action list (main section) for actions whose name holds every word of the query, in any order and case. Returns command_id, name, named_command for scripts and extensions, and state (on, off, or null for an action without an on/off state). truncated is true when more actions matched than the limit."
    )]
    async fn search_actions(
        &self,
        Parameters(args): Parameters<SearchActionsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "search_actions", to_args(&args)).await
    }

    #[tool(
        description = "Read an action's name and on/off state (on, off, or null for an action without one), by numeric ID or named command."
    )]
    async fn get_action_state(
        &self,
        Parameters(args): Parameters<RunActionArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "get_action_state", to_args(&args)).await
    }

    #[tool(
        description = "Switch a toggle action on or off: it runs only when its state differs from the one asked for, so calling twice is safe. Refuses an action without an on/off state (use run_action). Returns the state and whether it changed."
    )]
    async fn set_action_state(
        &self,
        Parameters(args): Parameters<SetActionStateArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_action_state", to_args(&args)).await
    }
}
