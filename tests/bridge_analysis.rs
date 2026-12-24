//! Analysis of an item or a track read through REAPER's audio accessors, without rendering (#53).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use reaper_mcp_rs::{reaper_audio, sections::SectionBy};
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
fn read_audio_of_a_track_leaves_out_fixed_lanes_that_do_not_play() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let path = reaper.dir.join("vox2.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "add_take",
        json!({"track": 0, "item": 0, "path": path.to_str().unwrap()}),
    );
    reaper.ok(
        "explode_takes",
        json!({"track": 0, "item": 0, "mode": "lanes"}),
    );
    reaper.ok("select_comp_lane", json!({"track": 0, "lane": 1}));
    let file = reaper.dir.join("lanes.f32");
    reaper.ok(
        "read_audio",
        json!({"track": 0, "file": file.to_str().unwrap(), "sample_rate": 8000}),
    );
    let peak = std::fs::read(&file)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b).abs())
        .fold(0.0f32, f32::max);
    // One lane at half scale; both together would reach full scale.
    assert!((peak - 0.5).abs() < 0.01, "peak {peak}");
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert!(items.as_array().unwrap().iter().all(|i| i["mute"] == false));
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

/// The peak of item 0 of track 0, read through the bridge.
fn item_peak(reaper: &FakeReaper) -> f32 {
    let file = reaper.dir.join("peak.f32");
    reaper.ok(
        "read_audio",
        json!({"track": 0, "item": 0, "file": file.to_str().unwrap(), "sample_rate": 8000}),
    );
    std::fs::read(&file)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b).abs())
        .fold(0.0f32, f32::max)
}

#[test]
fn read_audio_of_an_item_hears_its_take_fx() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    reaper.ok("add_fx", json!({"track": 0, "item": 0, "name": "ReaEQ"}));
    let peak = item_peak(&reaper);
    assert!((peak - 0.25).abs() < 0.01, "peak {peak}");
}

#[test]
fn read_audio_of_an_item_leaves_out_overlapping_items_and_unmutes_them_after() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let path = reaper.dir.join("other.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 2.0}),
    );
    let peak = item_peak(&reaper);
    assert!((peak - 0.5).abs() < 0.01, "peak {peak}");
    // The neighbour still plays: the track at 3 s holds both items.
    let file = reaper.dir.join("both.f32");
    reaper.ok(
        "read_audio",
        json!({"track": 0, "file": file.to_str().unwrap(), "sample_rate": 8000,
               "start_seconds": 2.5, "end_seconds": 3.0}),
    );
    let peak = std::fs::read(&file)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b).abs())
        .fold(0.0f32, f32::max);
    assert!((peak - 1.0).abs() < 0.02, "peak {peak}");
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
fn analyze_track_by_regions_returns_named_region_bounds_and_metrics() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    reaper.ok(
        "add_markers",
        json!({"markers": [
            {"name": "Opening", "position_seconds": 0.0, "end_seconds": 1.0},
            {"name": "", "position_seconds": 1.0, "end_seconds": 2.0},
            {"name": "Main", "position_seconds": 1.0, "end_seconds": 3.5},
            {"name": "Cue", "position_seconds": 2.0}
        ]}),
    );

    let result = reaper_audio::analyze_track(
        &reaper.client,
        json!({"track": 0}),
        4,
        Some(SectionBy::Regions),
    )
    .unwrap();
    let regions = result["regions"].as_array().unwrap();
    assert_eq!(regions.len(), 2, "{result}");
    assert_eq!(regions[0]["name"], "Opening");
    assert_eq!(regions[0]["start_seconds"], 0.0);
    assert_eq!(regions[0]["end_seconds"], 1.0);
    assert_eq!(regions[1]["name"], "Main");
    assert_eq!(regions[1]["start_seconds"], 1.0);
    assert_eq!(regions[1]["end_seconds"], 3.5);
    assert!(regions[1]["integrated_lufs"].is_number(), "{result}");
    assert_eq!(regions[1]["source"], "track");
}

#[test]
fn analyze_track_by_regions_keeps_other_regions_when_one_cannot_be_read() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    reaper.ok(
        "add_markers",
        json!({"markers": [
            {"name": "Past", "position_seconds": 10.0, "end_seconds": 12.0},
            {"name": "Huge", "position_seconds": 0.0, "end_seconds": 4000.0},
            {"name": "Main", "position_seconds": 1.0, "end_seconds": 3.5}
        ]}),
    );

    let result = reaper_audio::analyze_track(
        &reaper.client,
        json!({"track": 0}),
        4,
        Some(SectionBy::Regions),
    )
    .unwrap();
    let regions = result["regions"].as_array().unwrap();
    assert_eq!(regions.len(), 3, "{result}");
    assert_eq!(regions[0]["name"], "Huge");
    assert!(regions[0]["error"].is_string(), "{result}");
    assert_eq!(regions[0]["start_seconds"], 0.0);
    assert_eq!(regions[0]["end_seconds"], 4000.0);
    assert_eq!(regions[1]["name"], "Main");
    assert!(regions[1]["integrated_lufs"].is_number(), "{result}");
    assert_eq!(regions[2]["name"], "Past");
    assert!(regions[2].get("error").is_none(), "{result}");
    assert_eq!(regions[2]["peaks"][0]["silent"], true);
}

#[test]
fn analyze_track_by_markers_measures_each_section_and_the_delta_to_the_previous_one() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    reaper.ok(
        "add_markers",
        json!({"markers": [
            {"name": "Intro", "position_seconds": 0.0},
            {"name": "Verse", "position_seconds": 1.0},
            {"name": "End", "position_seconds": 2.0}
        ]}),
    );

    let result = reaper_audio::analyze_track(
        &reaper.client,
        json!({"track": 0}),
        4,
        Some(SectionBy::Markers),
    )
    .unwrap();
    let rows = result["sections"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{result}");
    assert_eq!(rows[1]["name"], "Verse");
    assert_eq!(rows[1]["start_seconds"], 1.0);
    assert_eq!(rows[1]["end_seconds"], 2.0);
    // The last section runs to the end of the track's audio.
    assert_eq!(rows[2]["end_seconds"], 3.5);
    assert!(
        rows[2]["delta_previous"]["peak_dbfs"]
            .as_f64()
            .unwrap()
            .abs()
            < 0.2,
        "{result}"
    );
}

#[test]
fn analyze_item_by_markers_cuts_the_sections_to_the_item() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    reaper.ok(
        "add_markers",
        json!({"markers": [
            {"name": "Intro", "position_seconds": 0.0},
            {"name": "Verse", "position_seconds": 2.0},
            {"name": "After", "position_seconds": 9.0}
        ]}),
    );

    let result = reaper_audio::analyze_item_sections(
        &reaper.client,
        json!({"track": 0, "item": 0}),
        4,
        SectionBy::Markers,
    )
    .unwrap();
    let rows = result["sections"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{result}");
    assert_eq!(rows[0]["start_seconds"], 1.0);
    assert_eq!(rows[0]["end_seconds"], 2.0);
    assert_eq!(rows[1]["name"], "Verse");
    assert_eq!(rows[1]["end_seconds"], 3.5);
    assert!(rows[1]["integrated_lufs"].is_number(), "{result}");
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

/// The fake's "gap" sources are silent from 1 s to 2 s of the item: an item at 1 s has a gap at 2..3 s.
fn gapped_item(reaper: &FakeReaper) {
    reaper.tracks(&["Vox"]);
    let path = reaper.dir.join("gap-vox.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 1.0}),
    );
}

fn strip(reaper: &FakeReaper, fade: f64, dry_run: bool) -> Value {
    reaper_audio::strip_silence(
        &reaper.client,
        json!({"track": 0, "item": 0}),
        (-50.0, 0.25, 0.0),
        fade,
        dry_run,
    )
    .unwrap()
}

#[test]
fn strip_silence_dry_run_reports_the_cuts_and_changes_nothing() {
    let reaper = reaper!();
    gapped_item(&reaper);
    let result = strip(&reaper, 0.01, true);
    assert_eq!(result["applied"], false);
    let cuts = result["cuts"].as_array().unwrap();
    assert_eq!(cuts.len(), 1, "{result}");
    assert!((number(&cuts[0]["start_seconds"]) - 2.01).abs() < 0.01);
    assert!((number(&cuts[0]["end_seconds"]) - 2.99).abs() < 0.01);
    assert!((number(&result["removed_seconds"]) - 0.98).abs() < 0.02);
    assert_eq!(
        reaper
            .ok("list_items", json!({"track": 0}))
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn strip_silence_splits_deletes_the_silence_and_sets_the_fades() {
    let reaper = reaper!();
    gapped_item(&reaper);
    let result = strip(&reaper, 0.01, false);
    assert_eq!(result["applied"], true, "{result}");
    let items = reaper.ok("list_items", json!({"track": 0}));
    let items = items.as_array().unwrap();
    assert_eq!(items.len(), 2, "{items:?}");
    // The sound before the gap keeps its start and fades out into the silence left on it.
    assert!((number(&items[0]["position"]) - 1.0).abs() < 1e-6);
    assert!((number(&items[0]["length"]) - 1.01).abs() < 0.01);
    assert!((number(&items[0]["fade_out"]) - 0.01).abs() < 1e-6);
    // The sound after it fades in from the silence and ends where the item ended.
    assert!((number(&items[1]["position"]) - 2.99).abs() < 0.01);
    assert!((number(&items[1]["position"]) + number(&items[1]["length"]) - 3.5).abs() < 1e-6);
    assert!((number(&items[1]["fade_in"]) - 0.01).abs() < 1e-6);
}

#[test]
fn strip_silence_of_an_item_with_sound_throughout_changes_nothing() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let result = strip(&reaper, 0.01, false);
    assert_eq!(result["applied"], false);
    assert_eq!(result["cuts"], json!([]));
}

#[test]
fn cut_item_rejects_cuts_out_of_order_or_outside_the_item() {
    let reaper = reaper!();
    gapped_item(&reaper);
    let cut = |a: f64, b: f64| json!({"start_seconds": a, "end_seconds": b});
    for cuts in [
        json!([]),
        json!([cut(0.0, 1.5)]),
        json!([cut(2.0, 9.0)]),
        json!([cut(2.0, 3.0), cut(2.5, 3.2)]),
    ] {
        let error = reaper.call_err("cut_item", json!({"track": 0, "item": 0, "cuts": cuts}));
        assert!(error.contains("cuts must be"), "{error}");
    }
}

#[test]
fn cut_item_tolerates_rounding_at_the_item_ends_and_snaps_to_them() {
    let reaper = reaper!();
    gapped_item(&reaper);
    // The item runs 1.0..3.5; a flush cut off the decoded length can overshoot by a hair.
    let cuts = json!([{"start_seconds": 2.0, "end_seconds": 3.5 + 1e-5, "fade_out_seconds": 0.0}]);
    reaper.ok("cut_item", json!({"track": 0, "item": 0, "cuts": cuts}));
    let items = reaper.ok("list_items", json!({"track": 0}));
    let items = items.as_array().unwrap();
    assert_eq!(items.len(), 1, "{items:?}");
    assert!((number(&items[0]["length"]) - 1.0).abs() < 1e-6);
}

#[test]
fn cut_item_tolerates_a_start_a_hair_before_the_item() {
    let reaper = reaper!();
    gapped_item(&reaper);
    let cuts = json!([{"start_seconds": 1.0 - 1e-5, "end_seconds": 2.0}]);
    reaper.ok("cut_item", json!({"track": 0, "item": 0, "cuts": cuts}));
    let items = reaper.ok("list_items", json!({"track": 0}));
    let items = items.as_array().unwrap();
    assert_eq!(items.len(), 1, "{items:?}");
    assert!((number(&items[0]["position"]) - 2.0).abs() < 1e-6);
}

#[test]
fn read_audio_of_an_item_reports_the_items_position_and_length() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let file = reaper.dir.join("bounds.f32");
    let read = reaper.ok(
        "read_audio",
        json!({"track": 0, "item": 0, "file": file.to_str().unwrap(), "sample_rate": 8000, "end_seconds": 1.0}),
    );
    assert!((number(&read["item_position"]) - 1.0).abs() < 1e-9);
    assert!((number(&read["item_length"]) - 2.5).abs() < 1e-9);
}

#[test]
fn strip_silence_refuses_when_the_read_covers_less_than_the_item() {
    let reaper = reaper!();
    gapped_item(&reaper);
    let error = reaper_audio::strip_silence(
        &reaper.client,
        json!({"track": 0, "item": 0, "end_seconds": 2.0}),
        (-50.0, 0.25, 0.0),
        0.01,
        false,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("does not cover the whole item"), "{error}");
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().unwrap().len(), 1);
}

/// A "hits" source plays 0.2 s hits every 0.5 s from 0.5 s; at 1 s the item's hits are at
/// 1.5, 2.0, 2.5 and 3.0 s in project time.
fn hits_item(reaper: &FakeReaper) {
    reaper.tracks(&["Drums"]);
    let path = reaper.dir.join("hits-drums.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 1.0}),
    );
}

#[test]
fn split_at_transients_dry_run_reports_the_positions_in_project_time() {
    let reaper = reaper!();
    hits_item(&reaper);
    let result = reaper_audio::split_at_transients(
        &reaper.client,
        json!({"track": 0, "item": 0}),
        0.5,
        0.05,
        true,
    )
    .unwrap();
    assert_eq!(result["source"], "item");
    assert_eq!(result["applied"], false);
    assert_eq!(result["sensitivity"], 0.5);
    assert_eq!(result["min_gap_seconds"], 0.05);
    let positions = result["positions"].as_array().unwrap();
    assert_eq!(positions.len(), 4, "{result}");
    for (found, expected) in positions.iter().zip([1.5, 2.0, 2.5, 3.0]) {
        assert!((number(found) - expected).abs() < 0.01, "{result}");
    }
    assert_eq!(
        reaper
            .ok("list_items", json!({"track": 0}))
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn split_at_transients_splits_the_item_at_every_position() {
    let reaper = reaper!();
    hits_item(&reaper);
    let result = reaper_audio::split_at_transients(
        &reaper.client,
        json!({"track": 0, "item": 0}),
        0.5,
        0.05,
        false,
    )
    .unwrap();
    assert_eq!(result["applied"], true, "{result}");
    let items = reaper.ok("list_items", json!({"track": 0}));
    let items = items.as_array().unwrap();
    assert_eq!(items.len(), 5, "{items:?}");
    // The pieces are adjacent and cover the original item 1.0..3.5.
    assert!((number(&items[0]["position"]) - 1.0).abs() < 1e-6);
    for (i, item) in items.iter().enumerate() {
        let start = number(&item["position"]);
        let length = number(&item["length"]);
        let expected = 1.5 + i as f64 * 0.5;
        if i < items.len() - 1 {
            assert!((start + length - expected).abs() < 0.01, "{items:?}");
        }
        if i > 0 {
            assert!(
                (start - (1.5 + (i - 1) as f64 * 0.5)).abs() < 0.01,
                "{items:?}"
            );
        }
    }
    assert!((number(&items[4]["position"]) + number(&items[4]["length"]) - 3.5).abs() < 1e-6);
}

fn to_midi(pitch: u8) -> reaper_audio::DrumNotes {
    reaper_audio::DrumNotes {
        to_track: 1,
        pitch,
        channel: 9,
        note_seconds: 0.05,
        settings: Default::default(),
    }
}

#[test]
fn transients_to_midi_dry_run_reports_the_notes_and_writes_nothing() {
    let reaper = reaper!();
    hits_item(&reaper);
    reaper.ok("create_track", json!({"name": "Notes"}));
    let result = reaper_audio::transients_to_midi(
        &reaper.client,
        json!({"track": 0, "item": 0}),
        &to_midi(36),
        true,
    )
    .unwrap();
    assert_eq!(result["applied"], false, "{result}");
    assert_eq!(result["count"], 4);
    assert_eq!(
        result["columns"],
        json!(["time_seconds", "peak_dbfs", "velocity"])
    );
    let notes = result["notes"].as_array().unwrap();
    for (note, expected) in notes.iter().zip([1.5, 2.0, 2.5, 3.0]) {
        assert!((number(&note[0]) - expected).abs() < 0.005, "{result}");
        assert!((number(&note[1]) + 6.0).abs() < 0.1, "{result}");
    }
    let items = reaper.ok("list_items", json!({"track": 1}));
    assert!(items.as_array().is_none_or(Vec::is_empty), "{items}");
}

#[test]
fn transients_to_midi_writes_one_note_per_attack_on_the_destination_track() {
    let reaper = reaper!();
    hits_item(&reaper);
    reaper.ok("create_track", json!({"name": "Notes"}));
    let result = reaper_audio::transients_to_midi(
        &reaper.client,
        json!({"track": 0, "item": 0}),
        &to_midi(36),
        false,
    )
    .unwrap();
    assert_eq!(result["applied"], true, "{result}");
    assert_eq!(result["midi_item"], 0);
    let items = reaper.ok("list_items", json!({"track": 1}));
    assert!(
        (number(&items[0]["position"]) - 1.0).abs() < 1e-6,
        "{items}"
    );
    assert!((number(&items[0]["length"]) - 2.5).abs() < 1e-6, "{items}");
    let notes = reaper.ok("list_midi_notes", json!({"track": 1, "item": 0}));
    let notes = notes["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 4, "{notes:?}");
    for (note, expected) in notes.iter().zip([1.5, 2.0, 2.5, 3.0]) {
        assert!((number(&note["start_seconds"]) - expected).abs() < 0.005);
        assert!((number(&note["end_seconds"]) - expected - 0.05).abs() < 0.005);
        assert_eq!(note["pitch"], 36);
        assert_eq!(note["channel"], 9);
    }
}

#[test]
fn transients_to_midi_refuses_a_missing_destination_before_writing() {
    let reaper = reaper!();
    hits_item(&reaper);
    for dry_run in [true, false] {
        let error = reaper_audio::transients_to_midi(
            &reaper.client,
            json!({"track": 0, "item": 0}),
            &to_midi(36),
            dry_run,
        )
        .unwrap_err();
        assert!(error.to_string().contains("to_track"), "{error}");
    }
}

#[test]
fn split_at_transients_of_continuous_sound_reports_no_positions() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let result = reaper_audio::split_at_transients(
        &reaper.client,
        json!({"track": 0, "item": 0}),
        0.5,
        0.05,
        false,
    )
    .unwrap();
    assert_eq!(result["applied"], false);
    assert_eq!(result["positions"], json!([]));
    assert_eq!(
        reaper
            .ok("list_items", json!({"track": 0}))
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn split_item_rejects_positions_out_of_order_or_outside_the_item() {
    let reaper = reaper!();
    hits_item(&reaper);
    for positions in [
        json!([]),
        json!([0.5]),
        json!([4.5]),
        json!([2.0, 2.0]),
        json!([2.5, 2.0]),
    ] {
        let error = reaper.call_err(
            "split_item",
            json!({"track": 0, "item": 0, "positions": positions}),
        );
        assert!(error.contains("positions must be"), "{error}");
    }
}

/// The fake's accessors play the same sine whatever is edited, so the loudness stays put: the
/// range decides whether the edit (a rename) is kept or undone through the real batch and undo.
fn measure_rename(reaper: &FakeReaper, min: f64, max: f64) -> Value {
    use reaper_mcp_rs::measure_change::{self, Require};
    let port = reaper_audio::Measured {
        bridge: &reaper.client,
        target: json!({"track": 0, "start_seconds": 0, "end_seconds": 2}),
    };
    let calls = [json!({"tool": "rename_track", "args": {"index": 0, "name": "Lead"}})];
    let require = Require {
        metric: "integrated_lufs".into(),
        min: Some(min),
        max: Some(max),
    };
    measure_change::run(&port, &calls, Some(&require)).unwrap()
}

fn track_name(reaper: &FakeReaper) -> String {
    reaper.ok("list_tracks", json!({}))["tracks"][0]["name"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The fake's loudness does not follow parameters: the current level is reached at the first
/// trial, any other level is out of reach and leaves the parameter as it was.
#[test]
fn tune_param_writes_through_the_bridge_only_when_the_target_is_reached() {
    use reaper_mcp_rs::tune_param::{self, Search};
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    reaper.ok("add_fx", json!({"track": 0, "item": 0, "name": "ReaEQ"}));
    let fx = json!({"track": 0, "item": 0, "fx": 0});
    let port = reaper_audio::Measured {
        bridge: &reaper.client,
        target: json!({"track": 0, "start_seconds": 0, "end_seconds": 1}),
    };
    let mut param = fx.clone();
    param["param"] = 0.into();
    let level = reaper_audio::analyze(&reaper.client, port.target.clone(), 1).unwrap();
    let level = level["rms_dbfs"].as_f64().unwrap();
    let search = |target: f64| Search {
        param: param.clone(),
        metric: "rms_dbfs".into(),
        target,
        tolerance: 0.5,
        min: 0.25,
        max: 1.0,
        max_steps: 8,
    };
    let missed = tune_param::run(&port, &search(level + 20.0)).unwrap();
    assert_eq!(missed["reached"], false, "{missed}");
    // The fake keeps the step names only: the last step is no longer a trial.
    let history = reaper.ok("undo", json!({}));
    assert_ne!(history["undone"], json!(["MCP: set FX parameter"]));
    let reached = tune_param::run(&port, &search(level)).unwrap();
    assert_eq!(reached["reached"], true, "{reached}");
    let params = reaper.ok("list_fx_params", fx.clone());
    assert_eq!(params["params"][0]["normalized"], 0.25);
}

#[test]
fn measure_change_keeps_an_edit_that_meets_the_range() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let result = measure_rename(&reaper, -100.0, 0.0);
    assert_eq!(result["kept"], true);
    assert_eq!(result["delta"]["integrated_lufs"], 0.0);
    assert_eq!(track_name(&reaper), "Lead");
}

#[test]
fn measure_change_undoes_an_edit_that_misses_the_range() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let result = measure_rename(&reaper, 0.0, 10.0);
    assert_eq!(result["met"], false);
    assert_eq!(result["undone"], json!(["MCP: rename track"]));
    // The fake keeps the step names only: the history is back to the track's creation.
    let history = reaper.ok("undo", json!({}));
    assert_eq!(history["undone"], json!(["MCP: insert media"]));
}

#[test]
fn a_sectioned_analysis_lists_the_media_it_brought_online_once() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let path = reaper.dir.join("vox.wav");
    let path = path.to_str().unwrap();
    reaper.ok("set_media_offline", json!({"offline": true}));
    reaper.ok(
        "add_markers",
        json!({"markers": [
            {"name": "One", "position_seconds": 0.0, "end_seconds": 1.0},
            {"name": "Two", "position_seconds": 1.0, "end_seconds": 2.0}
        ]}),
    );
    let result = reaper_audio::analyze_track(
        &reaper.client,
        json!({"track": 0}),
        4,
        Some(SectionBy::Regions),
    )
    .unwrap();
    assert_eq!(result["brought_online"], json!([path]), "{result}");
    assert!(
        result["regions"][0].get("brought_online").is_none(),
        "{result}"
    );
}
