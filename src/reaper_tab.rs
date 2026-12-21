//! Writes a parsed tab or chord chart into REAPER as a MIDI item (#156).

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

use crate::bridge::{BridgeClient, LONG_TIMEOUT};
use crate::tab::{self, Note, Options};

pub struct Request {
    pub track: i32,
    pub text: String,
    /// Default: the project tempo at its start.
    pub bpm: Option<f64>,
    pub start_seconds: f64,
    pub velocity: i32,
    pub options: Options,
}

/// The pitch bend events of one note: up over its first half, back again by three quarters on a
/// release, and centred when it ends. `range` is the usual 2 semitones.
fn bend_events(note: &Note, channel: u8, at: impl Fn(f64) -> f64) -> Vec<Value> {
    let Some(bend) = note.bend else {
        return Vec::new();
    };
    let full = (i32::from(bend.semitones) * 4096).min(8191);
    let length = note.end - note.start;
    let mut points = vec![(0.0, 0), (0.25, full / 2), (0.5, full)];
    if bend.release {
        points.extend([(0.625, full / 2), (0.75, 0)]);
    }
    points.push((1.0, 0));
    points
        .into_iter()
        .map(|(share, value)| {
            json!({"kind": "pitch_bend", "channel": channel, "value": value,
                   "time_seconds": at(note.start + share * length)})
        })
        .collect()
}

/// Parses first, and only then creates an item over all bars, adds the notes and, for tab, a text
/// event "s<string> f<fret>" per note and the pitch bends.
pub fn import_tab(bridge: &BridgeClient, request: &Request) -> Result<Value> {
    if !(1..=127).contains(&request.velocity) {
        bail!("velocity must be 1-127");
    }
    if !(request.start_seconds.is_finite() && request.start_seconds >= 0.0) {
        bail!("start_seconds must be 0 or more");
    }
    let part = tab::parse(&request.text, &request.options).map_err(|e| anyhow!(e))?;
    let bpm = match request.bpm {
        Some(bpm) => bpm,
        None => bridge.call("get_project_info", json!({}), LONG_TIMEOUT)?["tempo_bpm"]
            .as_f64()
            .ok_or_else(|| anyhow!("the bridge did not report the project tempo; give bpm"))?,
    };
    if !(bpm.is_finite() && bpm > 0.0) {
        bail!("bpm must be greater than 0");
    }
    let at = |quarter_notes: f64| request.start_seconds + quarter_notes * 60.0 / bpm;
    // A bend moves every note of its channel, so a tab with bends gets one channel per string.
    let bends = part.notes.iter().any(|n| n.bend.is_some());
    let channel = |n: &Note| if bends { n.string.saturating_sub(1) } else { 0 };
    let notes: Vec<Value> = part
        .notes
        .iter()
        .map(|n| {
            json!({"start_seconds": at(n.start), "end_seconds": at(n.end), "pitch": n.pitch,
                   "velocity": request.velocity, "channel": channel(n)})
        })
        .collect();
    let events: Vec<Value> = part
        .notes
        .iter()
        .filter(|n| n.string > 0)
        .flat_map(|n| {
            let mut events = vec![json!({"kind": "text", "time_seconds": at(n.start),
                "text": format!("s{} f{}", n.string, n.fret)})];
            events.extend(bend_events(n, channel(n), at));
            events
        })
        .collect();
    let (start, end) = (at(0.0), at(part.quarter_notes));
    let created = bridge.call(
        "create_midi_item",
        json!({"track": request.track, "start_seconds": start, "end_seconds": end}),
        LONG_TIMEOUT,
    )?;
    let item = created["index"]
        .as_i64()
        .ok_or_else(|| anyhow!("the bridge did not report the new item's index"))?;
    let target = json!({"track": request.track, "item": item});
    let mut args = target.clone();
    args["notes"] = json!(notes);
    bridge.call("add_midi_notes", args, LONG_TIMEOUT)?;
    if !events.is_empty() {
        let mut args = target;
        args["events"] = json!(events);
        bridge.call("add_midi_events", args, LONG_TIMEOUT)?;
    }
    Ok(json!({
        "track": request.track,
        "item": item,
        "start_seconds": start,
        "end_seconds": end,
        "bpm": bpm,
        "bars": part.bars,
        "notes": notes.len(),
        "muted": part.muted,
        "ignored_lines": part.ignored_lines,
    }))
}
