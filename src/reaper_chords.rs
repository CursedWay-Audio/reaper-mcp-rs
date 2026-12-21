//! Writes a chord progression into REAPER as a MIDI item (#156).

use anyhow::{anyhow, Result};
use serde_json::{json, Value};

use crate::bridge::{BridgeClient, LONG_TIMEOUT};
use crate::chords::{self, Params};

/// Parses and plans the progression, and only then creates a MIDI item over its whole span on
/// `track` and adds the notes, so a bad chord or parameter leaves the project untouched.
pub fn chord_progression(
    bridge: &BridgeClient,
    track: i32,
    names: &[String],
    params: &Params,
) -> Result<Value> {
    let parsed = names
        .iter()
        .map(|name| chords::parse_chord(name))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| anyhow!(e))?;
    let notes = chords::plan_notes(&parsed, params).map_err(|e| anyhow!(e))?;
    let (start, end) = chords::span_seconds(parsed.len(), params).map_err(|e| anyhow!(e))?;
    let created = bridge.call(
        "create_midi_item",
        json!({"track": track, "start_seconds": start, "end_seconds": end}),
        LONG_TIMEOUT,
    )?;
    let item = created
        .get("index")
        .and_then(Value::as_i64)
        .ok_or_else(|| anyhow!("the bridge did not report the new item's index"))?;
    bridge.call(
        "add_midi_notes",
        json!({"track": track, "item": item, "notes": notes}),
        LONG_TIMEOUT,
    )?;
    Ok(json!({
        "track": track,
        "item": item,
        "start_seconds": start,
        "end_seconds": end,
        "chords": parsed.len(),
        "notes": notes.len(),
    }))
}
