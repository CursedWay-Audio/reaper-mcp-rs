//! Pure grid parsing and note planning for `drum_pattern`.

use anyhow::{anyhow, Result};
use rmcp::schemars;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    args::MidiNote,
    bridge::{BridgeClient, LONG_TIMEOUT},
};

/// One explicit MIDI pitch and its hit/rest grid.
#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub struct DrumPatternRow {
    /// MIDI pitch, 0-127.
    pub pitch: i32,
    /// Equal-length grid made of `x` hits and `-` rests.
    pub grid: String,
}

/// A grid-based MIDI pattern to add to an existing MIDI item.
#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub struct DrumPatternArgs {
    /// Zero-based track index.
    pub track: i32,
    /// Zero-based MIDI item index on the track.
    pub item: i32,
    /// Pattern start in project seconds.
    pub start_seconds: f64,
    /// Tempo used to convert beat positions to seconds.
    pub tempo_bpm: f64,
    /// Distance between grid cells in quarter-note beats.
    pub step_beats: f64,
    /// Note duration in quarter-note beats; must not exceed `step_beats`.
    pub note_length_beats: f64,
    /// MIDI velocity, 1-127 (default 100).
    #[serde(default = "default_midi_velocity")]
    pub velocity: i32,
    /// Swing as the percent of each step pair at which the off-beat (odd) step lands:
    /// 50 is straight (default), 66.7 is triplet, up to 75. Note lengths are unchanged.
    #[serde(default)]
    pub swing: Option<f64>,
    /// Named groove applied as swing. `shuffle` places off-beats at 66.7% of each pair.
    #[serde(default)]
    pub groove: Option<String>,
    /// Rows with explicit MIDI pitch and equal-length `x`/`-` grid.
    pub rows: Vec<DrumPatternRow>,
}

fn default_midi_velocity() -> i32 {
    100
}

/// Position of a grid step in steps, with odd steps moved to `swing` percent of their pair.
fn swung_step(step: usize, swing: f64) -> f64 {
    if step % 2 == 1 {
        (step - 1) as f64 + 2.0 * swing / 100.0
    } else {
        step as f64
    }
}

fn resolve_swing(swing: Option<f64>, groove: Option<&str>) -> Result<f64, String> {
    if swing.is_some() && groove.is_some() {
        return Err("swing and groove cannot be used together".into());
    }
    match groove {
        Some("shuffle") => Ok(66.7),
        Some(name) => Err(format!("unsupported groove '{name}'")),
        None => Ok(swing.unwrap_or(50.0)),
    }
}

/// Expand `x`/`-` row grids into MIDI notes in project seconds.
pub(crate) fn plan(args: &DrumPatternArgs) -> Result<Vec<MidiNote>, String> {
    if !args.start_seconds.is_finite() {
        return Err("start_seconds must be finite".into());
    }
    if !args.tempo_bpm.is_finite() || args.tempo_bpm <= 0.0 {
        return Err("tempo_bpm must be a positive number".into());
    }
    if !args.step_beats.is_finite() || args.step_beats <= 0.0 {
        return Err("step_beats must be a positive number".into());
    }
    if !args.note_length_beats.is_finite()
        || args.note_length_beats <= 0.0
        || args.note_length_beats > args.step_beats
    {
        return Err("note_length_beats must be positive and no greater than step_beats".into());
    }
    if !(1..=127).contains(&args.velocity) {
        return Err("velocity must be from 1 to 127".into());
    }
    let swing = resolve_swing(args.swing, args.groove.as_deref())?;
    if !(50.0..=75.0).contains(&swing) {
        return Err("swing must be from 50 to 75 percent".into());
    }
    if args.rows.is_empty() {
        return Err("rows must be a non-empty list".into());
    }

    let grid_len = args.rows[0].grid.len();
    if grid_len == 0 {
        return Err("grid strings must be non-empty".into());
    }

    let mut notes = Vec::new();
    for (row_index, row) in args.rows.iter().enumerate() {
        if !(0..=127).contains(&row.pitch) {
            return Err(format!(
                "row {}: pitch must be from 0 to 127",
                row_index + 1
            ));
        }
        if row.grid.len() != grid_len {
            return Err("all grid strings must have equal length".into());
        }
        for (step, cell) in row.grid.bytes().enumerate() {
            match cell {
                b'-' => {}
                b'x' => {
                    let start_seconds = args.start_seconds
                        + swung_step(step, swing) * args.step_beats * 60.0 / args.tempo_bpm;
                    let end_seconds =
                        start_seconds + args.note_length_beats * 60.0 / args.tempo_bpm;
                    if !start_seconds.is_finite() || !end_seconds.is_finite() {
                        return Err("pattern timing exceeds the supported range".into());
                    }
                    notes.push(MidiNote {
                        start_seconds,
                        end_seconds,
                        pitch: row.pitch,
                        velocity: Some(args.velocity),
                        channel: None,
                    });
                }
                _ => return Err("grid strings may contain only 'x' and '-'".into()),
            }
        }
    }
    notes.sort_by(|a, b| {
        a.start_seconds
            .total_cmp(&b.start_seconds)
            .then(a.pitch.cmp(&b.pitch))
    });
    if notes.is_empty() {
        return Err("pattern must contain at least one hit".into());
    }
    Ok(notes)
}

/// Build the existing bridge call used by the MCP tool and tests.
pub(crate) fn bridge_call(
    args: &DrumPatternArgs,
) -> Result<(&'static str, serde_json::Value), String> {
    let notes = plan(args)?;
    let add_args = crate::args::AddMidiNotesArgs {
        track: args.track,
        item: args.item,
        notes,
    };
    Ok(("add_midi_notes", crate::args::to_args(&add_args)))
}

/// Plan and write a drum pattern through the REAPER bridge.
///
/// Grid validation completes before the bridge receives a write request.
pub fn drum_pattern(bridge: &BridgeClient, args: &DrumPatternArgs) -> Result<Value> {
    let (command, payload) = bridge_call(args).map_err(|error| anyhow!(error))?;
    bridge.call(command, payload, LONG_TIMEOUT)
}
