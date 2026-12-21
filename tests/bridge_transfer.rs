//! Moving items between project tabs and MIDI files: copy_items, export_midi_item, import_midi.
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

fn approx(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

/// A MIDI item at 3 s on track 0 with a note a beat into it, a CC and a program change.
fn with_drums(reaper: &FakeReaper) {
    reaper.tracks(&["Drums", "Copy"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 3.0, "end_seconds": 7.0}),
    );
    reaper.ok(
        "add_midi_notes",
        json!({"track": 0, "item": 0, "notes": [
            {"start_seconds": 3.5, "end_seconds": 3.9, "pitch": 36, "velocity": 100, "channel": 9},
            {"start_seconds": 4.0, "end_seconds": 4.2, "pitch": 38, "velocity": 64, "channel": 9}
        ]}),
    );
    reaper.ok(
        "add_midi_events",
        json!({"track": 0, "item": 0, "events": [
            {"kind": "cc", "time_seconds": 3.5, "controller": 7, "value": 90, "channel": 9},
            {"kind": "program", "time_seconds": 3.0, "program": 5, "channel": 9}
        ]}),
    );
}

fn notes(reaper: &FakeReaper, track: i32) -> Vec<Value> {
    reaper.ok("list_midi_notes", json!({"track": track, "item": 0}))["notes"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn copy_items_keeps_position_length_and_every_note() {
    let reaper = reaper!();
    with_drums(&reaper);
    let result = reaper.ok(
        "copy_items",
        json!({"source_project": 0, "source_track": 0, "dest_project": 0, "dest_track": 1}),
    );
    assert_eq!(result["copied"][0]["notes"], 2);
    assert_eq!(result["warnings"], json!([]));
    assert_eq!(notes(&reaper, 1), notes(&reaper, 0));
    let items = reaper.ok("list_items", json!({"track": 1}));
    approx(&items[0]["position"], 3.0);
    approx(&items[0]["length"], 4.0);
    let events = reaper.ok("list_midi_events", json!({"track": 1, "item": 0}));
    assert_eq!(events["returned"], 2);
    // The original stays where it was.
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
fn copy_items_picks_items_and_shifts_them() {
    let reaper = reaper!();
    with_drums(&reaper);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 10.0, "end_seconds": 12.0}),
    );
    let result = reaper.ok(
        "copy_items",
        json!({"source_project": 0, "source_track": 0, "dest_project": 0, "dest_track": 1,
               "items": [1], "offset_seconds": -2.5}),
    );
    assert_eq!(result["copied"].as_array().unwrap().len(), 1);
    let items = reaper.ok("list_items", json!({"track": 1}));
    assert_eq!(items.as_array().unwrap().len(), 1);
    approx(&items[0]["position"], 7.5);
    approx(&items[0]["length"], 2.0);
}

#[test]
fn copy_items_rejects_bad_indexes() {
    let reaper = reaper!();
    with_drums(&reaper);
    let base = json!({"source_project": 0, "source_track": 0, "dest_project": 0, "dest_track": 1});
    for (field, value, message) in [
        (
            "source_project",
            json!(5),
            "source_project index is out of range",
        ),
        (
            "dest_project",
            json!(5),
            "dest_project index is out of range",
        ),
        (
            "source_track",
            json!(9),
            "source_track index is out of range",
        ),
        ("dest_track", json!(9), "dest_track index is out of range"),
        ("items", json!([4]), "item 4 is out of range"),
    ] {
        let mut args = base.clone();
        args[field] = value;
        assert!(
            reaper.call_err("copy_items", args).contains(message),
            "{field}"
        );
    }
    let empty = json!({"source_project": 0, "source_track": 1, "dest_project": 0, "dest_track": 0});
    assert!(reaper.call_err("copy_items", empty).contains("no items"));
}

#[test]
fn export_then_import_returns_the_same_notes_at_the_same_place() {
    let reaper = reaper!();
    with_drums(&reaper);
    let path = reaper.dir.join("drums.mid");
    let path = path.to_str().unwrap();
    let exported = reaper.ok(
        "export_midi_item",
        json!({"track": 0, "item": 0, "path": path}),
    );
    assert_eq!(exported["ppq"], 960);
    assert_eq!(exported["notes"], 2);
    approx(&exported["tempo"], 120.0);
    let imported = reaper.ok(
        "import_midi",
        json!({"track": 1, "path": path, "position_seconds": 3.0}),
    );
    assert_eq!(imported["notes"], 2);
    assert_eq!(imported["cc_events"], 2);
    // The first note is a beat into the file and stays there; the item is as long as the original.
    assert_eq!(notes(&reaper, 1), notes(&reaper, 0));
    let items = reaper.ok("list_items", json!({"track": 1}));
    approx(&items[0]["position"], 3.0);
    approx(&items[0]["length"], 4.0);
}

#[test]
fn export_midi_item_refuses_to_replace_a_file_unless_asked() {
    let reaper = reaper!();
    with_drums(&reaper);
    let path = reaper.dir.join("drums.mid");
    let path = path.to_str().unwrap();
    reaper.ok(
        "export_midi_item",
        json!({"track": 0, "item": 0, "path": path}),
    );
    let error = reaper.call_err(
        "export_midi_item",
        json!({"track": 0, "item": 0, "path": path}),
    );
    assert!(error.contains("overwrite"), "{error}");
    reaper.ok(
        "export_midi_item",
        json!({"track": 0, "item": 0, "path": path, "overwrite": true}),
    );
    let error = reaper.call_err(
        "export_midi_item",
        json!({"track": 0, "item": 0, "path": "drums.txt"}),
    );
    assert!(error.contains(".mid"), "{error}");
}

/// A format 0 file, 480 ticks per quarter note, with 100 BPM at tick 0, 3/4 at tick 0, 200 BPM at beat 8 and a note.
fn tempo_file(reaper: &common::FakeReaper) -> String {
    let mut track = vec![
        0x00, 0xFF, 0x51, 0x03, 0x09, 0x27, 0xC0, // 100 BPM
        0x00, 0xFF, 0x58, 0x04, 0x03, 0x02, 0x18, 0x08, // 3/4
        0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0x9D, 0x20, 0xFF, 0x51, 0x03, 0x04, 0x93,
        0xE0, // 200 BPM at tick 3840 = 8 quarter notes
        0x00, 0xFF, 0x2F, 0x00,
    ];
    let mut file = b"MThd".to_vec();
    file.extend([0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xE0]);
    file.extend(b"MTrk");
    file.extend((track.len() as u32).to_be_bytes());
    file.append(&mut track);
    let path = reaper.dir.join("tempo.mid");
    std::fs::write(&path, file).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn import_midi_can_import_the_tempo_map_and_leaves_it_alone_otherwise() {
    let reaper = reaper!();
    reaper.tracks(&["Keys", "Keys 2"]);
    let path = tempo_file(&reaper);
    reaper.ok("import_midi", json!({"track": 0, "path": path}));
    let untouched = reaper.ok("get_tempo_map", json!({}));
    assert_eq!(untouched["marker_count"], 0, "{untouched}");
    let result = reaper.ok(
        "import_midi",
        json!({"track": 1, "path": path, "import_tempo_map": true}),
    );
    assert_eq!(result["tempo_markers"], 2);
    let map = reaper.ok("get_tempo_map", json!({}));
    let markers = map["markers"].as_array().unwrap();
    assert_eq!(markers.len(), 2, "{map}");
    approx(&markers[0]["bpm"], 100.0);
    assert_eq!(markers[0]["numerator"], 3);
    approx(&markers[1]["bpm"], 200.0);
    // 8 quarter notes at 100 BPM.
    approx(&markers[1]["time_seconds"], 8.0 * 60.0 / 100.0);
}

#[test]
fn import_midi_tempo_map_needs_position_zero() {
    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    let path = tempo_file(&reaper);
    let error = reaper.call_err(
        "import_midi",
        json!({"track": 0, "path": path, "position_seconds": 2.0, "import_tempo_map": true}),
    );
    assert!(error.contains("position_seconds 0"), "{error}");
}

#[test]
fn import_midi_reads_a_file_written_elsewhere() {
    let reaper = reaper!();
    reaper.tracks(&["Drums"]);
    // Format 0, 480 ticks per quarter note: running status, a note at beat 1 lasting a quarter beat, end of track at beat 4.
    let mut track = vec![
        0x83, 0x60, 0x99, 36, 100, 0x78, 36, 0, 0x8A, 0x28, 0xFF, 0x2F, 0x00,
    ];
    let mut file = b"MThd".to_vec();
    file.extend([0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xE0]);
    file.extend(b"MTrk");
    file.extend((track.len() as u32).to_be_bytes());
    file.append(&mut track);
    let path = reaper.dir.join("hand.mid");
    std::fs::write(&path, file).unwrap();
    let result = reaper.ok(
        "import_midi",
        json!({"track": 0, "path": path.to_str().unwrap(), "position_seconds": 1.0}),
    );
    assert_eq!(result["notes"], 1);
    let listed = notes(&reaper, 0);
    approx(&listed[0]["start_seconds"], 1.5);
    approx(&listed[0]["end_seconds"], 1.625);
    assert_eq!(listed[0]["channel"], 9);
    let items = reaper.ok("list_items", json!({"track": 0}));
    approx(&items[0]["position"], 1.0);
    approx(&items[0]["length"], 2.0);
}

fn sorted_positions(reaper: &FakeReaper, track: i32) -> Vec<f64> {
    let items = reaper.ok("list_items", json!({"track": track}));
    let mut positions: Vec<f64> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["position"].as_f64().unwrap())
        .collect();
    positions.sort_by(f64::total_cmp);
    positions
}

#[test]
fn duplicate_items_repeats_a_block_after_itself_by_default() {
    let reaper = reaper!();
    with_drums(&reaper);
    let result = reaper.ok(
        "duplicate_items",
        json!({"track": 0, "items": [0], "count": 2}),
    );
    assert_eq!(result["created"].as_array().unwrap().len(), 2);
    // Without an offset each copy follows the block: 3 s + 4 s, then 3 s + 8 s.
    assert_eq!(sorted_positions(&reaper, 0), vec![3.0, 7.0, 11.0]);
    assert_eq!(result["offset_seconds"], 4.0);
}

#[test]
fn duplicate_items_uses_an_explicit_offset() {
    let reaper = reaper!();
    with_drums(&reaper);
    reaper.ok(
        "duplicate_items",
        json!({"track": 0, "items": [0], "count": 1, "offset_seconds": 1.5}),
    );
    assert_eq!(sorted_positions(&reaper, 0), vec![3.0, 4.5]);
}

#[test]
fn duplicate_items_rejects_bad_arguments() {
    let reaper = reaper!();
    with_drums(&reaper);
    for (args, message) in [
        (json!({"track": 0, "items": [0], "count": 0}), "count"),
        (json!({"track": 0, "items": [0], "count": 1000}), "count"),
        (json!({"track": 0, "items": [5]}), "out of range"),
        (json!({"track": 0, "items": []}), "items"),
    ] {
        let error = reaper.call_err("duplicate_items", args.clone());
        assert!(error.contains(message), "{args}: {error}");
    }
    assert_eq!(sorted_positions(&reaper, 0), vec![3.0]);
}
