//! Project notes and ExtState tools.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};
use serde_json::json;

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = notes_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Read the project notes, title and author (Project Settings / Notes), and show_on_load: whether the saved project file opens the notes window on load, which blocks REAPER until it is closed (null for a project never saved). REAPER's API cannot change show_on_load."
    )]
    async fn get_project_notes(&self) -> CallToolResult {
        bridge_tool(&self.bridge, "get_project_notes", json!({})).await
    }

    #[tool(
        description = "Set the project notes, title or author; only the given fields change. The notes are saved with the project, a place to leave notes for the next session. Returns them."
    )]
    async fn set_project_notes(
        &self,
        Parameters(args): Parameters<SetProjectNotesArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_project_notes", to_args(&args)).await
    }

    #[tool(
        description = "Read ExtState: named values scripts keep by section and key. Scope project (default) is saved in the project file; without a key it lists every key of the section. REAPER keeps project keys in upper case and finds them in any case. Scope global is kept by REAPER for every project and needs a key. A missing key reads as value null."
    )]
    async fn get_ext_state(&self, Parameters(args): Parameters<GetExtStateArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "get_ext_state", to_args(&args)).await
    }

    #[tool(
        description = "Set an ExtState value, for state an agent keeps for the next session: scope project (default) is saved with the project, scope global is kept by REAPER for every project (until REAPER quits, or for good with persist)."
    )]
    async fn set_ext_state(&self, Parameters(args): Parameters<SetExtStateArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "set_ext_state", to_args(&args)).await
    }

    #[tool(description = "Delete an ExtState key, in the project (default) or global scope.")]
    async fn delete_ext_state(
        &self,
        Parameters(args): Parameters<DeleteExtStateArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "delete_ext_state", to_args(&args)).await
    }
}
