//! Mixer snapshot tools (#159): save, restore, compare, list and delete the mixer state.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool};

#[tool_router(router = mixer_snapshots_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "List mixer snapshots saved in the current project's ExtState, sorted by name."
    )]
    async fn list_mixer_snapshots(
        &self,
        Parameters(args): Parameters<ListMixerSnapshotsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "list_mixer_snapshots", to_args(&args)).await
    }

    #[tool(
        description = "Delete a mixer snapshot from the current project. Fails when the name is invalid or no snapshot has that name."
    )]
    async fn delete_mixer_snapshot(
        &self,
        Parameters(args): Parameters<MixerSnapshotNameArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "delete_mixer_snapshot", to_args(&args)).await
    }

    #[tool(
        description = "Save the mixer under a name in the project (ExtState, saved with the project): per track and the master the fader, pan, mute, solo, phase, FX chain enable and each FX's enabled state. Not media, sends or FX parameters. The same name replaces the snapshot. For a safe A/B of a mix: save, change, restore_mixer_snapshot or diff_mixer_snapshots."
    )]
    async fn save_mixer_snapshot(
        &self,
        Parameters(args): Parameters<MixerSnapshotNameArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "save_mixer_snapshot", to_args(&args)).await
    }

    #[tool(
        description = "Put the mixer back as a snapshot saved it, in one undo step. Tracks are found by their GUID, so a moved or renamed track is still found; a deleted track is listed in missing_tracks. An FX is restored only when the plugin at the same place has the saved name; others are listed in skipped_fx."
    )]
    async fn restore_mixer_snapshot(
        &self,
        Parameters(args): Parameters<MixerSnapshotNameArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "restore_mixer_snapshot", to_args(&args)).await
    }

    #[tool(
        description = "Compare mixer snapshot a with snapshot b, or with the mixer as it is now when b is omitted. Returns changes (track, field, from, to; volume_db, pan, mute, solo, phase_inverted, fx_enabled, fx_enabled:<name>, fx when the chain changed), added_tracks and removed_tracks. Changes nothing."
    )]
    async fn diff_mixer_snapshots(
        &self,
        Parameters(args): Parameters<DiffMixerSnapshotsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "diff_mixer_snapshots", to_args(&args)).await
    }
}
