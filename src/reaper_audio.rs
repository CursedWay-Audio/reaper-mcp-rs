//! Analysis of an item or a track without rendering: the bridge reads the audio through REAPER's
//! audio accessors into a file of 32-bit floats in the IPC directory, the server analyses it.

use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};

use crate::audio::{self, Audio};
use crate::bridge::{BridgeClient, LONG_TIMEOUT};
use crate::drum_notes;
use crate::measure_change;
use crate::sections::{self, SectionBy};
use crate::silence;
use crate::transients;

/// A window quieter than this counts as silent in the peak overview.
pub const SILENT_DBFS: f64 = -60.0;

/// The peak level of one stretch of the audio, in project time.
#[derive(Debug, Serialize)]
pub struct Peak {
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub peak_dbfs: f64,
    pub silent: bool,
}

/// Audio from little-endian 32-bit floats with the channels interleaved.
pub fn from_f32le(bytes: &[u8], rate: u32, channels: usize) -> Audio {
    let channels = channels.max(1);
    let mut split = vec![Vec::with_capacity(bytes.len() / 4 / channels); channels];
    for (i, sample) in bytes.as_chunks::<4>().0.iter().enumerate() {
        split[i % channels].push(f32::from_le_bytes(*sample));
    }
    let frames = split.iter().map(Vec::len).min().unwrap_or(0);
    split.iter_mut().for_each(|c| c.truncate(frames));
    Audio {
        rate,
        channels: split,
        integer: false,
    }
}

/// The peak of each of `windows` equal stretches of the audio, which starts at `start` seconds.
pub fn peaks(audio: &Audio, windows: usize, start: f64) -> Vec<Peak> {
    let frames = audio.frames();
    let windows = windows.clamp(1, frames.max(1));
    let rate = f64::from(audio.rate);
    (0..windows)
        .map(|w| {
            let (from, to) = (w * frames / windows, (w + 1) * frames / windows);
            let peak = audio
                .channels
                .iter()
                .flat_map(|c| &c[from..to])
                .fold(0.0f32, |m, v| m.max(v.abs()));
            let peak_dbfs = 20.0 * f64::from(peak).max(1e-12).log10();
            Peak {
                start_seconds: start + from as f64 / rate,
                end_seconds: start + to as f64 / rate,
                peak_dbfs,
                silent: peak_dbfs < SILENT_DBFS,
            }
        })
        .collect()
}

/// Reads the audio the arguments name (`track`, optional `item`, `start_seconds`, `end_seconds`)
/// through the bridge. The second value is what the bridge reported about it, without the file.
fn read(bridge: &BridgeClient, mut args: Value) -> Result<(Audio, Value, f64)> {
    let file = bridge
        .dir()
        .join(format!("audio-{}.f32", uuid::Uuid::new_v4()));
    args["file"] = json!(file.to_string_lossy());
    let read = bridge.call("read_audio", args, LONG_TIMEOUT);
    let bytes = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    let mut read = read?;
    let bytes = bytes.with_context(|| format!("cannot read {}", file.display()))?;
    let number = |key: &str| {
        read.get(key)
            .and_then(Value::as_f64)
            .ok_or_else(|| anyhow!("the bridge did not report {key}"))
    };
    let rate = number("sample_rate")? as u32;
    let channels = number("channels")? as usize;
    let start = number("start_seconds")?;
    let audio = from_f32le(&bytes, rate, channels);
    if let Some(read) = read.as_object_mut() {
        read.remove("file");
        read.remove("frames");
    }
    Ok((audio, read, start))
}

/// Reads the audio the arguments name and returns where it came from, its analysis and a peak
/// overview.
pub fn analyze(bridge: &BridgeClient, args: Value, peak_windows: usize) -> Result<Value> {
    let (audio, mut read, start) = read(bridge, args)?;
    let mut result = serde_json::to_value(audio::analyze(&audio))?;
    let fields = result
        .as_object_mut()
        .ok_or_else(|| anyhow!("analysis is not an object"))?;
    if let Some(read) = read.as_object_mut() {
        fields.extend(std::mem::take(read));
    }
    fields.insert(
        "peaks".into(),
        serde_json::to_value(peaks(&audio, peak_windows, start))?,
    );
    Ok(result)
}

/// Analyse a track whole, or once per section of the song.
pub fn analyze_track(
    bridge: &BridgeClient,
    args: Value,
    peak_windows: usize,
    by: Option<SectionBy>,
) -> Result<Value> {
    let Some(by) = by else {
        return analyze(bridge, args, peak_windows);
    };
    let markers = bridge.call("list_markers", json!({}), LONG_TIMEOUT)?;
    let spans = sections::clip(
        sections::sections(&markers, by),
        args["start_seconds"].as_f64(),
        args["end_seconds"].as_f64(),
    );
    let rows = measure_sections(bridge, &args, peak_windows, spans, 0.0);
    Ok(sectioned("track", &args, by, rows))
}

/// Analyse an item once per section of the song, each cut to the item. `start_seconds` and
/// `end_seconds` in `args` count from the item start; the rows are in project time.
pub fn analyze_item_sections(
    bridge: &BridgeClient,
    args: Value,
    peak_windows: usize,
    by: SectionBy,
) -> Result<Value> {
    let items = bridge.call("list_items", json!({"track": args["track"]}), LONG_TIMEOUT)?;
    let item = args["item"]
        .as_u64()
        .and_then(|i| items["items"].get(i as usize))
        .ok_or_else(|| anyhow!("item index is out of range"))?;
    let (position, length) = item["position"]
        .as_f64()
        .zip(item["length"].as_f64())
        .ok_or_else(|| anyhow!("the bridge did not report the item's position and length"))?;
    let from = position + args["start_seconds"].as_f64().unwrap_or(0.0).max(0.0);
    let to = position
        + args["end_seconds"]
            .as_f64()
            .map_or(length, |e| e.min(length));
    let markers = bridge.call("list_markers", json!({}), LONG_TIMEOUT)?;
    let spans = sections::clip(sections::sections(&markers, by), Some(from), Some(to));
    let rows = measure_sections(bridge, &args, peak_windows, spans, position);
    Ok(sectioned("item", &args, by, rows))
}

/// One analysis per span; `offset` is where the read's zero lies in project time. A span that
/// cannot be read carries an error instead of its metrics.
fn measure_sections(
    bridge: &BridgeClient,
    args: &Value,
    peak_windows: usize,
    spans: Vec<sections::Section>,
    offset: f64,
) -> Vec<Value> {
    let mut rows: Vec<Value> = spans
        .into_iter()
        .map(|span| {
            let mut span_args = args.clone();
            span_args["start_seconds"] = json!(span.start - offset);
            match span.end {
                Some(end) => span_args["end_seconds"] = json!(end - offset),
                None => {
                    if let Some(args) = span_args.as_object_mut() {
                        args.remove("end_seconds");
                    }
                }
            }
            let mut row = analyze(bridge, span_args, peak_windows)
                .unwrap_or_else(|error| json!({"error": error.to_string()}));
            if let Some(fields) = row.as_object_mut() {
                fields.insert("name".into(), json!(span.name));
                fields.insert("start_seconds".into(), json!(span.start));
                if let Some(end) = span.end {
                    fields.insert("end_seconds".into(), json!(end));
                }
            }
            row
        })
        .collect();
    sections::add_deltas(&mut rows);
    rows
}

fn sectioned(source: &str, args: &Value, by: SectionBy, mut rows: Vec<Value>) -> Value {
    // The first read brings the media online, so the list belongs to the whole result.
    let brought: Vec<Value> = rows
        .iter_mut()
        .filter_map(|row| row.as_object_mut()?.remove("brought_online"))
        .filter_map(|list| list.as_array().cloned())
        .flatten()
        .collect();
    // `by_regions` callers read the rows as `regions`.
    let key = match by {
        SectionBy::Regions => "regions",
        SectionBy::Markers => "sections",
    };
    let mut result = json!({"source": source, "track": args["track"]});
    if !args["item"].is_null() {
        result["item"] = args["item"].clone();
    }
    result[key] = Value::Array(rows);
    result["brought_online"] = Value::Array(brought);
    result
}

/// Reads the audio the arguments name and lists its silent stretches in project time (see
/// [`silence::find_silence`]), with where it came from.
pub fn find_silence(
    bridge: &BridgeClient,
    args: Value,
    threshold_dbfs: f64,
    min_seconds: f64,
    pad_seconds: f64,
) -> Result<Value> {
    let (audio, mut read, start) = read(bridge, args)?;
    let spans: Vec<_> = silence::find_silence(&audio, threshold_dbfs, min_seconds, pad_seconds)
        .into_iter()
        .map(|s| silence::Span {
            start_seconds: start + s.start_seconds,
            end_seconds: start + s.end_seconds,
            ..s
        })
        .collect();
    let fields = read
        .as_object_mut()
        .ok_or_else(|| anyhow!("the bridge did not report an object"))?;
    fields.insert("threshold_dbfs".into(), json!(threshold_dbfs));
    fields.insert("min_seconds".into(), json!(min_seconds));
    fields.insert("pad_seconds".into(), json!(pad_seconds));
    fields.insert("spans".into(), serde_json::to_value(spans)?);
    Ok(read)
}

/// How far the decoded audio may fall short of the item (rounding to a frame) before a read
/// counts as partial.
const READ_TOLERANCE: f64 = 1e-3;

/// The item's real `(start, end)` in project seconds, from what the bridge reported, if the read
/// audio `start..audio_end` covers all of it. A read cut short (the 30 minute cap, or a range)
/// is refused: cutting from it could delete sound that was never analysed.
fn item_bounds(read: &Value, start: f64, audio_end: f64) -> Result<(f64, f64)> {
    let number = |key: &str| {
        read.get(key)
            .and_then(Value::as_f64)
            .ok_or_else(|| anyhow!("the bridge did not report {key}"))
    };
    let (position, length) = (number("item_position")?, number("item_length")?);
    let end = position + length;
    if start > position + READ_TOLERANCE || audio_end < end - READ_TOLERANCE {
        bail!(
            "the audio read ({start:.3}..{audio_end:.3} s) does not cover the whole item \
             ({position:.3}..{end:.3} s), so it cannot be stripped safely: pass no \
             start_seconds/end_seconds, and note a single read is capped at 30 minutes"
        );
    }
    Ok((position, end))
}

/// Plans the removal of the silent stretches of an item (see [`silence::plan_cuts`]) and, unless
/// `dry_run`, splits the item at them and deletes them through the bridge. The result lists the
/// cuts in project seconds, what they remove and whether they were applied.
pub fn strip_silence(
    bridge: &BridgeClient,
    args: Value,
    find: (f64, f64, f64),
    fade_seconds: f64,
    dry_run: bool,
) -> Result<Value> {
    let (audio, mut result, start) = read(bridge, args.clone())?;
    let (start, end) = item_bounds(
        &result,
        start,
        start + audio.frames() as f64 / f64::from(audio.rate),
    )?;
    let spans: Vec<_> = silence::find_silence(&audio, find.0, find.1, find.2)
        .into_iter()
        .map(|s| silence::Span {
            start_seconds: start + s.start_seconds,
            end_seconds: start + s.end_seconds,
            ..s
        })
        .collect();
    let cuts = silence::plan_cuts(&spans, start, end, fade_seconds);
    let removed: f64 = cuts.iter().map(|c| c.end_seconds - c.start_seconds).sum();
    let apply = !dry_run && !cuts.is_empty();
    if apply {
        let cut = json!({"track": args["track"], "item": args["item"], "cuts": cuts});
        bridge.call("cut_item", cut, LONG_TIMEOUT)?;
    }
    let fields = result
        .as_object_mut()
        .ok_or_else(|| anyhow!("the bridge did not report an object"))?;
    fields.insert("applied".into(), json!(apply));
    fields.insert("removed_seconds".into(), json!(removed));
    fields.insert("kept_seconds".into(), json!(end - start - removed));
    fields.insert("cuts".into(), serde_json::to_value(&cuts)?);
    Ok(result)
}

/// Finds the transients of an item (see [`transients::find_transients`]) and, unless `dry_run`,
/// splits the item at them through the bridge. The result lists the split positions in project
/// seconds and whether they were applied.
pub fn split_at_transients(
    bridge: &BridgeClient,
    args: Value,
    sensitivity: f64,
    min_gap_seconds: f64,
    dry_run: bool,
) -> Result<Value> {
    let (audio, mut result, start) = read(bridge, args.clone())?;
    let (item_start, item_end) = item_bounds(
        &result,
        start,
        start + audio.frames() as f64 / f64::from(audio.rate),
    )?;
    let positions: Vec<f64> = transients::find_transients(&audio, sensitivity, min_gap_seconds)
        .into_iter()
        .map(|p| start + p)
        .filter(|p| *p > item_start + 1e-6 && *p < item_end - 1e-6)
        .collect();
    let apply = !dry_run && !positions.is_empty();
    if apply {
        let split = json!({"track": args["track"], "item": args["item"], "positions": positions});
        bridge.call("split_item", split, LONG_TIMEOUT)?;
    }
    let fields = result
        .as_object_mut()
        .ok_or_else(|| anyhow!("the bridge did not report an object"))?;
    fields.insert("sensitivity".into(), json!(sensitivity));
    fields.insert("min_gap_seconds".into(), json!(min_gap_seconds));
    fields.insert("applied".into(), json!(apply));
    fields.insert("positions".into(), serde_json::to_value(&positions)?);
    Ok(result)
}

/// Which notes [`transients_to_midi`] writes, and where.
pub struct DrumNotes {
    pub to_track: i32,
    pub pitch: u8,
    pub channel: u8,
    pub note_seconds: f64,
    pub settings: drum_notes::Settings,
}

/// Finds the hits of a single-drum item (see [`drum_notes::find_hits`]) and, unless `dry_run`,
/// writes one note per hit into a new MIDI item on the destination track, over the item's span.
pub fn transients_to_midi(
    bridge: &BridgeClient,
    args: Value,
    notes: &DrumNotes,
    dry_run: bool,
) -> Result<Value> {
    if notes.pitch > 127 || notes.channel > 15 {
        bail!("pitch must be from 0 to 127 and channel from 0 to 15");
    }
    if notes.note_seconds <= 0.0 || notes.settings.quiet_dbfs >= notes.settings.loud_dbfs {
        bail!("note_seconds must be above 0 and quiet_dbfs below loud_dbfs");
    }
    // Refuse a missing destination before the audio is read, also in a dry run.
    bridge
        .call("list_items", json!({"track": notes.to_track}), LONG_TIMEOUT)
        .with_context(|| format!("to_track {}", notes.to_track))?;
    let (audio, mut result, start) = read(bridge, args)?;
    let (item_start, item_end) = item_bounds(
        &result,
        start,
        start + audio.frames() as f64 / f64::from(audio.rate),
    )?;
    let hits: Vec<drum_notes::Hit> = drum_notes::find_hits(&audio, &notes.settings)
        .into_iter()
        .map(|hit| drum_notes::Hit {
            time_seconds: start + hit.time_seconds,
            ..hit
        })
        .filter(|hit| hit.time_seconds < item_end - 1e-6)
        .collect();
    let apply = !dry_run && !hits.is_empty();
    let mut midi_item = None;
    if apply {
        let written: Vec<Value> = hits
            .iter()
            .enumerate()
            .map(|(i, hit)| {
                let next = hits.get(i + 1).map_or(item_end, |h| h.time_seconds);
                json!({
                    "start_seconds": hit.time_seconds,
                    "end_seconds": (hit.time_seconds + notes.note_seconds).min(next),
                    "pitch": notes.pitch,
                    "velocity": hit.velocity,
                    "channel": notes.channel,
                })
            })
            .collect();
        let created = bridge.call(
            "write_midi_item",
            json!({"track": notes.to_track, "start_seconds": item_start,
                   "end_seconds": item_end, "notes": written}),
            LONG_TIMEOUT,
        )?;
        midi_item = created.get("index").cloned();
    }
    let fields = result
        .as_object_mut()
        .ok_or_else(|| anyhow!("the bridge did not report an object"))?;
    fields.insert("applied".into(), json!(apply));
    fields.insert("count".into(), json!(hits.len()));
    if let Some(index) = midi_item {
        fields.insert("midi_item".into(), index);
    }
    fields.insert(
        "columns".into(),
        json!(["time_seconds", "peak_dbfs", "velocity"]),
    );
    let rows: Vec<Value> = hits
        .iter()
        .map(|h| json!([h.time_seconds, h.peak_dbfs, h.velocity]))
        .collect();
    fields.insert("notes".into(), Value::Array(rows));
    Ok(result)
}

/// What `measure_change` measures: the analysis of a track, or of one item of it.
pub struct Measured<'a> {
    pub bridge: &'a BridgeClient,
    /// The arguments of `read_audio`: `track`, optional `item`, `start_seconds`, `end_seconds`.
    pub target: Value,
}

impl measure_change::Port for Measured<'_> {
    fn measure(&self) -> Result<Value> {
        let mut analysis = analyze(self.bridge, self.target.clone(), 1)?;
        if let Some(fields) = analysis.as_object_mut() {
            fields.remove("peaks");
        }
        Ok(analysis)
    }

    fn apply(&self, calls: &[Value]) -> Result<Value> {
        let args = json!({"calls": calls, "deadline_seconds": 3600});
        self.bridge.call("batch", args, LONG_TIMEOUT)
    }

    fn undo(&self, steps: usize) -> Result<Value> {
        self.bridge
            .call("undo", json!({"steps": steps}), LONG_TIMEOUT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(values: &[f32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    #[test]
    fn interleaved_floats_are_split_into_channels() {
        let audio = from_f32le(&bytes(&[0.1, -0.1, 0.2, -0.2, 0.3]), 8000, 2);
        assert_eq!(audio.channels, vec![vec![0.1, 0.2], vec![-0.1, -0.2]]);
        assert!(!audio.integer);
    }

    #[test]
    fn item_bounds_come_from_the_item_and_refuse_a_partial_read() {
        let read = json!({"item_position": 1.0, "item_length": 2.5});
        // Decoded audio rounded up past the item end: the item's own bounds win.
        assert_eq!(item_bounds(&read, 1.0, 3.5000004).unwrap(), (1.0, 3.5));
        assert_eq!(item_bounds(&read, 1.0, 3.5).unwrap(), (1.0, 3.5));
        // Read capped or ranged short of the item end or start.
        assert!(item_bounds(&read, 1.0, 3.0).is_err());
        assert!(item_bounds(&read, 1.5, 3.5).is_err());
        // The bridge reported no item: not an item read.
        assert!(item_bounds(&json!({}), 0.0, 1.0).is_err());
    }

    #[test]
    fn peaks_cover_the_audio_in_equal_windows_and_mark_silence() {
        let mut left = vec![0.0f32; 400];
        left[300] = 0.5;
        let audio = Audio {
            rate: 100,
            channels: vec![left.clone(), left],
            integer: false,
        };
        let peaks = peaks(&audio, 4, 10.0);
        assert_eq!(peaks.len(), 4);
        assert_eq!(peaks[0].start_seconds, 10.0);
        assert_eq!(peaks[3].end_seconds, 14.0);
        assert!(peaks[0].silent && peaks[1].silent && peaks[2].silent);
        assert!((peaks[3].peak_dbfs + 6.02).abs() < 0.01 && !peaks[3].silent);
    }

    #[test]
    fn peaks_of_short_audio_use_at_most_one_window_per_frame() {
        let audio = Audio {
            rate: 100,
            channels: vec![vec![0.1, 0.2]],
            integer: false,
        };
        assert_eq!(peaks(&audio, 10, 0.0).len(), 2);
    }
}
