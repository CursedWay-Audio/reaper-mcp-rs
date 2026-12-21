//! Chord progressions written as MIDI items (#156).

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{run_blocking, ReaperMcp};
use crate::{
    args::*,
    chords::{Params, Style},
    reaper_chords,
};

#[tool_router(router = chords_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Write a chord progression as a new MIDI item on a track: chord names (root A-G with # or b; maj, m, 7, maj7, m7, dim, dim7, aug, sus2, sus4, 6, m6, 9, add9, 5; slash bass such as F/C) become root-position notes, one chord after another, each lasting beats_per_chord (default beats_per_bar, default 4). style is block (default), strum (strum_ms apart, default 25) or arpeggio (arpeggio_step_beats per note, default 0.5, cycling up through the chord). octave sets the root register (default 3, root C3 = 48) and velocity the loudness (default 90). The tempo is constant: times come from bpm, not from the project's tempo map. The item spans the whole progression from start_seconds (default 0). Every chord and parameter is checked before anything is written, so a bad chord is rejected and no item is created. Returns the new item index, so list_midi_notes can read it back."
    )]
    async fn chord_progression(
        &self,
        Parameters(args): Parameters<ChordProgressionArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        let defaults = Params::new(args.bpm);
        let params = Params {
            beats_per_bar: args.beats_per_bar.unwrap_or(defaults.beats_per_bar),
            beats_per_chord: args.beats_per_chord,
            start_seconds: args.start_seconds.unwrap_or(defaults.start_seconds),
            style: match args.style.unwrap_or(ChordStyle::Block) {
                ChordStyle::Block => Style::Block,
                ChordStyle::Strum => Style::Strum,
                ChordStyle::Arpeggio => Style::Arpeggio,
            },
            octave: args.octave.unwrap_or(defaults.octave),
            velocity: args.velocity.unwrap_or(defaults.velocity),
            strum_ms: args.strum_ms.unwrap_or(defaults.strum_ms),
            arpeggio_step_beats: args
                .arpeggio_step_beats
                .unwrap_or(defaults.arpeggio_step_beats),
            ..defaults
        };
        run_blocking(move || {
            reaper_chords::chord_progression(&bridge, args.track, &args.chords, &params)
        })
        .await
    }
}
