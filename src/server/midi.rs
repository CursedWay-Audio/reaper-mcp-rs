//! MIDI editing tools: notes, channel events, text and sysex events, quantize.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool, drum_pattern::DrumPatternArgs};

#[tool_router(router = midi_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Create a MIDI click source on a track from the project's tempo map and time signatures. The MIDI notes need an instrument to produce audio. Clicks use MIDI channel 10; downbeats use a higher pitch and velocity. start_bar is 1-based (1-100000) and defaults to 1; bars must be 1-512."
    )]
    async fn create_click_track(
        &self,
        Parameters(args): Parameters<CreateClickTrackArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "create_click_track", to_args(&args)).await
    }
    #[tool(
        description = "Add a grid-based MIDI pattern to an existing item. Each row gives an explicit MIDI pitch and an equal-length grid of x hits and - rests; beat timing uses the supplied tempo, start, step and note length; optional swing (50-75 percent) delays odd steps."
    )]
    async fn drum_pattern(&self, Parameters(args): Parameters<DrumPatternArgs>) -> CallToolResult {
        super::tool_result(crate::drum_pattern::drum_pattern(&self.bridge, &args))
    }
    #[tool(
        description = "Read the track's MIDI note map (drum map) for pitches 0-127: pitch, name and channel of every note name, from an instrument that exposes them or a loaded note name file. channel -1 names all channels; 0-15 names one channel. Empty when the track has no note names."
    )]
    async fn discover_drum_map(
        &self,
        Parameters(args): Parameters<DiscoverDrumMapArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "discover_drum_map", to_args(&args)).await
    }

    #[tool(
        description = "Change MIDI notes by index (from list_midi_notes): pitch, velocity, channel, start, end, mute. Fields that are not given keep their value."
    )]
    async fn set_midi_notes(
        &self,
        Parameters(args): Parameters<SetMidiNotesArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_midi_notes", to_args(&args)).await
    }

    #[tool(
        description = "Delete MIDI notes by index, or every note matching a pitch and/or time range, or all notes. Returns how many were deleted."
    )]
    async fn delete_midi_notes(
        &self,
        Parameters(args): Parameters<DeleteMidiNotesArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "delete_midi_notes", to_args(&args)).await
    }

    #[tool(
        description = "List the non-note MIDI events of an item in time order: CC (with shape), pitch bend (-8192..8191), program change, channel pressure, poly aftertouch, text, lyric, marker, cue and sysex (hex)."
    )]
    async fn list_midi_events(
        &self,
        Parameters(args): Parameters<ListMidiEventsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "list_midi_events", to_args(&args)).await
    }

    #[tool(
        description = "Add MIDI events to an item: CC (with an optional curve shape), pitch bend, program change, channel pressure, poly aftertouch, text, lyric, marker, cue or sysex."
    )]
    async fn add_midi_events(
        &self,
        Parameters(args): Parameters<AddMidiEventsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "add_midi_events", to_args(&args)).await
    }

    #[tool(
        description = "Delete non-note MIDI events matching a kind, a CC controller and/or a time range, or all of them. Returns how many were deleted."
    )]
    async fn delete_midi_events(
        &self,
        Parameters(args): Parameters<DeleteMidiEventsArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "delete_midi_events", to_args(&args)).await
    }

    #[tool(
        description = "Quantize MIDI note starts to the project grid or a note value (1/1 to 1/64, triplets) with a strength in percent; lengths are kept unless ends is true."
    )]
    async fn quantize_midi(
        &self,
        Parameters(args): Parameters<QuantizeMidiArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "quantize_midi", to_args(&args)).await
    }

    #[tool(
        description = "Humanize MIDI notes: move starts by up to timing_ms earlier or later, change lengths by up to length_percent and velocities by up to velocity, at random but seeded (the same seed on the same notes gives the same result; the seed is returned). Optionally only one pitch or notes starting in a time range. Notes never start before the item."
    )]
    async fn humanize_midi(
        &self,
        Parameters(args): Parameters<HumanizeMidiArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "humanize_midi", to_args(&args)).await
    }

    #[tool(
        description = "Transpose every note in a MIDI item by semitones. Rejects changes that would put a pitch outside 0-127."
    )]
    async fn transpose_midi(
        &self,
        Parameters(args): Parameters<TransposeMidiArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "transpose_midi", to_args(&args)).await
    }

    #[tool(
        description = "Snap every note in a MIDI item to the nearest pitch in a major or natural minor scale. Ties choose the lower pitch."
    )]
    async fn snap_midi_to_scale(
        &self,
        Parameters(args): Parameters<SnapMidiToScaleArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "snap_midi_to_scale", to_args(&args)).await
    }

    #[tool(
        description = "Edit all notes of a MIDI item. operation=legato sets each note end to the next later note start (notes at the same start share that onset; the final onset keeps its lengths). scale_velocity multiplies velocities by percent (kept within 1-127). ramp_velocity sets velocity linearly by note start from from_velocity (first onset) to to_velocity (last onset). remove_overlaps ends a note at the next onset of the same pitch when it would still sound. Returns the number of notes changed."
    )]
    async fn edit_midi(&self, Parameters(args): Parameters<EditMidiArgs>) -> CallToolResult {
        bridge_tool(&self.bridge, "edit_midi", to_args(&args)).await
    }
}
