//! Transport, edit cursor, time selection, loop and undo tools.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};
use serde_json::json;

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = transport_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Read the transport: state (stopped, playing, paused, recording), play position, edit cursor (seconds and bar.beat), time selection and loop range (null when empty) and whether repeat is on."
    )]
    async fn get_transport(&self) -> CallToolResult {
        bridge_tool(&self.bridge, "get_transport", json!({})).await
    }

    #[tool(
        description = "Read the live peak meters while the project plays or records: per track and channel (the first eight) the current peak and the held peak in dB (-150 is silence), and the loudest of each. Playback only: when the transport is stopped or paused the meters do not move and the result says so. Pick tracks (-1 is the master) or read all; reset_hold clears the held peak after reading. Read only."
    )]
    async fn get_track_meters(
        &self,
        Parameters(args): Parameters<GetTrackMetersArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "get_track_meters", to_args(&args)).await
    }

    #[tool(
        description = "Play, stop, pause or record, and/or turn repeat on or off. Record starts recording on the armed tracks. Returns the transport state afterwards."
    )]
    async fn transport(&self, Parameters(args): Parameters<TransportArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "transport", to_args(&args)).await
    }

    #[tool(
        description = "Move the edit cursor to a time in seconds or to a bar and beat. Returns the transport state."
    )]
    async fn set_edit_cursor(
        &self,
        Parameters(args): Parameters<SetEditCursorArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_edit_cursor", to_args(&args)).await
    }

    #[tool(
        description = "Set or clear the time selection, or with loop=true the loop range, by seconds or by bars and beats. With REAPER's default setting (loop points linked to time selection) the other range follows. Returns the transport state with both ranges."
    )]
    async fn set_time_selection(
        &self,
        Parameters(args): Parameters<SetTimeSelectionArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_time_selection", to_args(&args)).await
    }

    #[tool(
        description = "Undo the last steps in REAPER's undo history (default one). Returns the names of the undone steps and the next undo and redo."
    )]
    async fn undo(&self, Parameters(args): Parameters<UndoArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "undo", to_args(&args)).await
    }

    #[tool(
        description = "Redo steps undone before (default one). Returns the names of the redone steps and the next undo and redo."
    )]
    async fn redo(&self, Parameters(args): Parameters<UndoArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "redo", to_args(&args)).await
    }
}
