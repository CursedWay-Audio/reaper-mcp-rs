//! Tools that copy between open project tabs.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::ReaperMcp;
use crate::{
    args::*,
    bridge::{bridge_tool, bridge_tool_timeout, LONG_TIMEOUT},
};

#[tool_router(router = transfer_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Copy items (MIDI and audio) from a track of one open project tab to a track of another, by tab index, without switching tabs. Keeps position, length, takes, MIDI notes and CC, fades and time base; audio files are referenced by full path. Notes are stored in quarter notes, so pass copy_tempo_map when the destination's tempo differs (the result warns about it)."
    )]
    async fn copy_items(&self, Parameters(args): Parameters<CopyItemsArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "copy_items", to_args(&args)).await
    }

    #[tool(
        description = "Copy tracks of one open project tab to the end of another, by tab index, without switching tabs: name, color, folder structure (a folder comes with its children), fader, pan, FX with their state, envelopes, items (files by full path) and the sends between the copied tracks. Hardware outputs are copied with the track. Sends to or from tracks that are not copied are listed in skipped_sends; what is not copied (automation items, automation on receives, freeze data, track groups) is named in warnings. Pass copy_tempo_map when the destination's tempo differs."
    )]
    async fn copy_tracks(&self, Parameters(args): Parameters<CopyTracksArgs>) -> CallToolResult {
        bridge_tool_timeout(&self.bridge, "copy_tracks", to_args(&args), LONG_TIMEOUT).await
    }
}
