//! Analysis of an item or a track read through REAPER's audio accessors, without rendering (#53).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use reaper_mcp_rs::reaper_audio;
use serde_json::{json, Value};

/// The fake's accessors play a 1 kHz sine at half scale wherever a track has an audio item.
fn with_item(reaper: &FakeReaper, position: f64) {
    reaper.tracks(&["Vox"]);
    let path = reaper.dir.join("vox.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": position}),
    );
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"))
}

#[test]
fn read_audio_writes_the_items_samples_as_float_frames() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let file = reaper.dir.join("item.f32");
    let read = reaper.ok(
        "read_audio",
        json!({"track": 0, "item": 0, "file": file.to_str().unwrap(), "sample_rate": 8000}),
    );
    assert_eq!(read["source"], "item");
    assert_eq!(read["sample_rate"], 8000);
    assert_eq!(read["channels"], 2);
    // The whole 2.5 s item, placed at 1 s in the project.
    assert_eq!(read["frames"], 20000);
    assert!((number(&read["start_seconds"]) - 1.0).abs() < 1e-9);
    assert!((number(&read["end_seconds"]) - 3.5).abs() < 1e-9);
    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(bytes.len(), 20000 * 2 * 4);
    let peak = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b).abs())
        .fold(0.0f32, f32::max);
    assert!((peak - 0.5).abs() < 0.01, "peak {peak}");
}

#[test]
fn read_audio_of_an_item_takes_a_range_from_the_item_start() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let file = reaper.dir.join("part.f32");
    let read = reaper.ok(
        "read_audio",
        json!({"track": 0, "item": 0, "file": file.to_str().unwrap(), "sample_rate": 8000,
               "start_seconds": 0.5, "end_seconds": 1.5}),
    );
    assert_eq!(read["frames"], 8000);
    assert!((number(&read["start_seconds"]) - 1.5).abs() < 1e-9);
}

#[test]
fn read_audio_of_a_track_reads_project_time() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let file = reaper.dir.join("track.f32");
    let read = reaper.ok(
        "read_audio",
        json!({"track": 0, "file": file.to_str().unwrap(), "sample_rate": 8000,
               "start_seconds": 0, "end_seconds": 2}),
    );
    assert_eq!(read["source"], "track");
    assert_eq!(read["frames"], 16000);
    let bytes = std::fs::read(&file).unwrap();
    let sample = |frame: usize| {
        let at = frame * 2 * 4;
        f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
    };
    // Silent before the item at 1 s, the sine after it.
    assert!((0..8000).all(|f| sample(f) == 0.0));
    assert!((8000..16000).any(|f| sample(f).abs() > 0.4));
}

#[test]
fn read_audio_refuses_a_midi_take_and_a_missing_file_argument() {
    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0, "end_seconds": 1}),
    );
    let file = reaper.dir.join("midi.f32");
    let error = reaper.call_err(
        "read_audio",
        json!({"track": 0, "item": 0, "file": file.to_str().unwrap()}),
    );
    assert!(error.contains("MIDI"), "{error}");
    let error = reaper.call_err("read_audio", json!({"track": 0}));
    assert!(error.contains("file"), "{error}");
}

#[test]
fn analyze_reads_through_the_bridge_and_reports_loudness_and_peaks() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let result = reaper_audio::analyze(
        &reaper.client,
        json!({"track": 0, "start_seconds": 0, "end_seconds": 4}),
        4,
    )
    .unwrap();
    assert_eq!(result["source"], "track");
    // A half-scale sine peaks at -6 dBFS.
    assert!((number(&result["peak_dbfs"]) + 6.0).abs() < 0.2, "{result}");
    let peaks = result["peaks"].as_array().unwrap();
    assert_eq!(peaks.len(), 4);
    assert!((number(&peaks[0]["start_seconds"]) - 0.0).abs() < 1e-9);
    assert!((number(&peaks[1]["start_seconds"]) - 1.0).abs() < 1e-9);
    // Silent before the item at 1 s, loud while it plays (it ends at 3.5 s).
    assert_eq!(peaks[0]["silent"], true);
    assert_eq!(peaks[1]["silent"], false);
    assert_eq!(peaks[3]["silent"], false);
    // The temporary sample file is gone.
    let left: Vec<_> = std::fs::read_dir(&reaper.dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "f32"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn find_silence_reports_the_gaps_around_an_item_in_project_time() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    // The sine plays from 1 s to 3.5 s: silent before it and, in a 5 s read, after it.
    let result = reaper_audio::find_silence(
        &reaper.client,
        json!({"track": 0, "start_seconds": 0, "end_seconds": 5}),
        -50.0,
        0.25,
        0.0,
    )
    .unwrap();
    assert_eq!(result["source"], "track");
    assert_eq!(result["threshold_dbfs"], -50.0);
    let spans = result["spans"].as_array().unwrap();
    assert_eq!(spans.len(), 2, "{result}");
    assert!((number(&spans[0]["start_seconds"]) - 0.0).abs() < 0.01);
    assert!((number(&spans[0]["end_seconds"]) - 1.0).abs() < 0.01);
    assert!((number(&spans[1]["start_seconds"]) - 3.5).abs() < 0.01);
    assert!((number(&spans[1]["end_seconds"]) - 5.0).abs() < 0.01);
    assert!((number(&spans[1]["duration_seconds"]) - 1.5).abs() < 0.01);
    // A pad keeps sound next to the item; the span at the very start still begins at 0.
    let padded = reaper_audio::find_silence(
        &reaper.client,
        json!({"track": 0, "start_seconds": 0, "end_seconds": 5}),
        -50.0,
        0.25,
        0.1,
    )
    .unwrap();
    let spans = padded["spans"].as_array().unwrap();
    assert!(
        (number(&spans[0]["end_seconds"]) - 0.9).abs() < 0.01,
        "{padded}"
    );
    assert!(
        (number(&spans[1]["start_seconds"]) - 3.6).abs() < 0.01,
        "{padded}"
    );
}

#[test]
fn find_silence_of_an_item_with_sound_throughout_reports_no_spans() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let result = reaper_audio::find_silence(
        &reaper.client,
        json!({"track": 0, "item": 0}),
        -50.0,
        0.25,
        0.0,
    )
    .unwrap();
    assert_eq!(result["source"], "item");
    assert_eq!(result["spans"], json!([]));
}
