//! MIDI editing: notes, CC and other events, text and sysex, quantize (#20).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use reaper_mcp_rs::{
    chords,
    drum_pattern::{drum_pattern, DrumPatternArgs},
    reaper_chords,
};
use serde_json::{json, Value};

fn approx(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

/// A 4 s MIDI item at 0 on track 0 with four notes, one per beat (120 BPM: 0.5 s per beat).
fn with_notes(reaper: &FakeReaper) {
    reaper.tracks(&["Keys"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0.0, "end_seconds": 4.0}),
    );
    reaper.ok(
        "add_midi_notes",
        json!({"track": 0, "item": 0, "notes": [
            {"start_seconds": 0.0, "end_seconds": 0.4, "pitch": 60, "velocity": 100},
            {"start_seconds": 0.5, "end_seconds": 0.9, "pitch": 62, "velocity": 90},
            {"start_seconds": 1.0, "end_seconds": 1.4, "pitch": 64, "velocity": 80},
            {"start_seconds": 1.5, "end_seconds": 1.9, "pitch": 60, "velocity": 70}
        ]}),
    );
}

#[test]
fn create_click_track_builds_a_playable_midi_item_from_bars() {
    let reaper = reaper!();
    reaper.tracks(&["Click"]);
    let created = reaper.ok(
        "create_click_track",
        json!({"track": 0, "start_bar": 2, "bars": 1}),
    );
    assert_eq!(created["start_bar"], 2);
    assert_eq!(created["bars"], 1);
    assert_eq!(created["note_count"], 4);
    approx(&created["start_seconds"], 2.0);
    approx(&created["end_seconds"], 4.0);
    let notes = reaper.ok("list_midi_notes", json!({"track": 0, "item": 0}));
    assert_eq!(notes["note_count"], 4);
    let rows = notes["notes"].as_array().unwrap();
    assert_eq!(rows[0]["pitch"], 76);
    assert_eq!(rows[0]["channel"], 9);
    assert_eq!(rows[1]["pitch"], 37);
    approx(&rows[0]["start_seconds"], 2.0);
    approx(&rows[1]["start_seconds"], 2.5);
}

#[test]
fn create_click_track_uses_the_project_time_signature() {
    let reaper = reaper!();
    reaper.tracks(&["Click"]);
    reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 120, "numerator": 6, "denominator": 8}]}),
    );
    let created = reaper.ok("create_click_track", json!({"track": 0, "bars": 1}));
    assert_eq!(created["note_count"], 6);
    approx(&created["end_seconds"], 1.5);
}

fn list_notes(reaper: &FakeReaper) -> Vec<Value> {
    reaper.ok("list_midi_notes", json!({"track": 0, "item": 0}))["notes"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn list_midi_notes_pages_a_large_item_and_can_be_compact() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0.0, "end_seconds": 600.0}),
    );
    let notes: Vec<Value> = (0..5200)
        .map(|i| {
            let start = f64::from(i) * 0.1;
            json!({"start_seconds": start, "end_seconds": start + 0.05, "pitch": 36 + i % 12})
        })
        .collect();
    reaper.ok(
        "add_midi_notes",
        json!({"track": 0, "item": 0, "notes": notes}),
    );
    let first = reaper.ok("list_midi_notes", json!({"track": 0, "item": 0}));
    assert_eq!(first["note_count"], 5200);
    assert_eq!(first["returned"], 500);
    assert_eq!(first["next_offset"], 500);
    let rows = reaper.ok(
        "list_midi_notes",
        json!({"track": 0, "item": 0, "compact": true}),
    );
    assert_eq!(rows["columns"][3], "pitch");
    assert_eq!(rows["notes"][1][0], 1);
    assert!(
        rows.to_string().len() * 3 < first.to_string().len() * 2,
        "compact is not smaller"
    );
    assert!(first.to_string().len() < 150_000);
    let last = reaper.ok(
        "list_midi_notes",
        json!({"track": 0, "item": 0, "offset": 5000, "limit": 500}),
    );
    assert_eq!(last["returned"], 200);
    assert!(last["next_offset"].is_null());
}

#[test]
fn set_midi_notes_changes_only_the_given_fields() {
    let reaper = reaper!();
    with_notes(&reaper);
    let result = reaper.ok(
        "set_midi_notes",
        json!({"track": 0, "item": 0, "notes": [
            {"index": 1, "pitch": 67, "velocity": 127},
            {"index": 2, "start_seconds": 1.1, "end_seconds": 1.8, "muted": true}
        ]}),
    );
    assert_eq!(result["changed"], 2);
    let notes = list_notes(&reaper);
    assert_eq!(notes[1]["pitch"], 67);
    assert_eq!(notes[1]["velocity"], 127);
    approx(&notes[1]["start_seconds"], 0.5);
    approx(&notes[2]["start_seconds"], 1.1);
    approx(&notes[2]["end_seconds"], 1.8);
    assert_eq!(notes[2]["muted"], true);
    assert_eq!(notes[2]["pitch"], 64);
}

#[test]
fn set_midi_notes_rejects_an_unknown_index_and_a_bad_velocity() {
    let reaper = reaper!();
    with_notes(&reaper);
    let error = reaper.call_err(
        "set_midi_notes",
        json!({"track": 0, "item": 0, "notes": [{"index": 9, "pitch": 60}]}),
    );
    assert!(error.ends_with("note 1: no note with index 9"), "{error}");
    let error = reaper.call_err(
        "set_midi_notes",
        json!({"track": 0, "item": 0, "notes": [{"index": 0, "velocity": 200}]}),
    );
    assert!(
        error.ends_with("note 1: velocity must be from 1 to 127"),
        "{error}"
    );
}

#[test]
fn delete_midi_notes_by_index_or_by_pitch_and_time() {
    let reaper = reaper!();
    with_notes(&reaper);
    let result = reaper.ok(
        "delete_midi_notes",
        json!({"track": 0, "item": 0, "indexes": [1]}),
    );
    assert_eq!(result["deleted"], 1);
    assert_eq!(result["note_count"], 3);
    let result = reaper.ok(
        "delete_midi_notes",
        json!({"track": 0, "item": 0, "pitch": 60, "start_seconds": 1.0}),
    );
    assert_eq!(result["deleted"], 1);
    let pitches: Vec<_> = list_notes(&reaper)
        .iter()
        .map(|n| n["pitch"].clone())
        .collect();
    assert_eq!(pitches, [json!(60), json!(64)]);
    let error = reaper.call_err("delete_midi_notes", json!({"track": 0, "item": 0}));
    assert!(
        error.ends_with("give indexes, a filter (pitch, start_seconds, end_seconds) or all"),
        "{error}"
    );
}

#[test]
fn midi_events_are_added_listed_and_decoded() {
    let reaper = reaper!();
    with_notes(&reaper);
    let result = reaper.ok(
        "add_midi_events",
        json!({"track": 0, "item": 0, "events": [
            {"kind": "cc", "time_seconds": 0.0, "channel": 0, "controller": 1, "value": 64, "shape": "linear"},
            {"kind": "pitch_bend", "time_seconds": 0.5, "channel": 0, "value": -8192},
            {"kind": "program", "time_seconds": 0.0, "channel": 9, "program": 25},
            {"kind": "channel_pressure", "time_seconds": 1.0, "channel": 0, "value": 50},
            {"kind": "aftertouch", "time_seconds": 1.0, "channel": 0, "pitch": 64, "value": 30},
            {"kind": "lyric", "time_seconds": 0.0, "text": "la"},
            {"kind": "sysex", "time_seconds": 0.0, "data": "7E 7F 09 01"}
        ]}),
    );
    assert_eq!(result["added"], 7);
    let events = reaper.ok("list_midi_events", json!({"track": 0, "item": 0}));
    let events = events["events"].as_array().unwrap();
    let find = |kind: &str| {
        events
            .iter()
            .find(|e| e["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} in {events:?}"))
            .clone()
    };
    let cc = find("cc");
    assert_eq!(
        (
            cc["controller"].clone(),
            cc["value"].clone(),
            cc["shape"].clone()
        ),
        (json!(1), json!(64), json!("linear"))
    );
    assert_eq!(find("pitch_bend")["value"], -8192);
    assert_eq!(find("program")["program"], 25);
    assert_eq!(find("program")["channel"], 9);
    assert_eq!(find("channel_pressure")["value"], 50);
    assert_eq!(find("aftertouch")["pitch"], 64);
    assert_eq!(find("lyric")["text"], "la");
    assert_eq!(find("sysex")["data"], "7E 7F 09 01");
    approx(&find("pitch_bend")["time_seconds"], 0.5);

    let only_cc = reaper.ok(
        "list_midi_events",
        json!({"track": 0, "item": 0, "kinds": ["cc"]}),
    );
    assert_eq!(only_cc["events"].as_array().unwrap().len(), 1);
}

#[test]
fn add_midi_events_validates_values() {
    let reaper = reaper!();
    with_notes(&reaper);
    let error = reaper.call_err(
        "add_midi_events",
        json!({"track": 0, "item": 0, "events": [{"kind": "cc", "time_seconds": 0, "controller": 128, "value": 1}]}),
    );
    assert!(
        error.ends_with("event 1: controller must be from 0 to 127"),
        "{error}"
    );
    let error = reaper.call_err(
        "add_midi_events",
        json!({"track": 0, "item": 0, "events": [{"kind": "pitch_bend", "time_seconds": 0, "value": 9000}]}),
    );
    assert!(
        error.ends_with("event 1: value must be from -8192 to 8191"),
        "{error}"
    );
    let error = reaper.call_err(
        "add_midi_events",
        json!({"track": 0, "item": 0, "events": [{"kind": "sysex", "time_seconds": 0, "data": "zz"}]}),
    );
    assert!(
        error.ends_with("event 1: data must be hex bytes like \"7E 7F 09 01\""),
        "{error}"
    );
}

#[test]
fn delete_midi_events_by_kind_controller_and_time() {
    let reaper = reaper!();
    with_notes(&reaper);
    reaper.ok(
        "add_midi_events",
        json!({"track": 0, "item": 0, "events": [
            {"kind": "cc", "time_seconds": 0.0, "controller": 1, "value": 10},
            {"kind": "cc", "time_seconds": 1.0, "controller": 1, "value": 20},
            {"kind": "cc", "time_seconds": 1.0, "controller": 7, "value": 100},
            {"kind": "text", "time_seconds": 0.0, "text": "hello"}
        ]}),
    );
    let result = reaper.ok(
        "delete_midi_events",
        json!({"track": 0, "item": 0, "kind": "cc", "controller": 1, "start_seconds": 0.5}),
    );
    assert_eq!(result["deleted"], 1);
    let events = reaper.ok("list_midi_events", json!({"track": 0, "item": 0}));
    assert_eq!(events["events"].as_array().unwrap().len(), 3);
    let result = reaper.ok(
        "delete_midi_events",
        json!({"track": 0, "item": 0, "all": true}),
    );
    assert_eq!(result["deleted"], 3);
}

#[test]
fn quantize_midi_moves_note_starts_to_the_grid_with_strength() {
    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0.0, "end_seconds": 4.0}),
    );
    // 1/8 at 120 BPM is 0.25 s; 0.3 is 0.05 late, 0.7 is 0.05 early.
    reaper.ok(
        "add_midi_notes",
        json!({"track": 0, "item": 0, "notes": [
            {"start_seconds": 0.3, "end_seconds": 0.5, "pitch": 60},
            {"start_seconds": 0.7, "end_seconds": 0.9, "pitch": 62}
        ]}),
    );
    let result = reaper.ok(
        "quantize_midi",
        json!({"track": 0, "item": 0, "grid": "1/8", "strength": 50}),
    );
    assert_eq!(result["quantized"], 2);
    let notes = list_notes(&reaper);
    approx(&notes[0]["start_seconds"], 0.275);
    approx(&notes[0]["end_seconds"], 0.475);
    approx(&notes[1]["start_seconds"], 0.725);
    reaper.ok(
        "quantize_midi",
        json!({"track": 0, "item": 0, "grid": "1/8"}),
    );
    let notes = list_notes(&reaper);
    approx(&notes[0]["start_seconds"], 0.25);
    approx(&notes[1]["start_seconds"], 0.75);
}

fn f(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

#[test]
fn humanize_midi_moves_notes_within_the_ranges() {
    let reaper = reaper!();
    with_notes(&reaper);
    let before = list_notes(&reaper);
    let result = reaper.ok(
        "humanize_midi",
        json!({"track": 0, "item": 0, "timing_ms": 20, "length_percent": 10, "velocity": 15,
               "seed": 7}),
    );
    assert_eq!(result["humanized"], 4);
    assert_eq!(result["seed"], 7);
    let after = list_notes(&reaper);
    let mut moved = 0;
    for (old, new) in before.iter().zip(&after) {
        let shift = f(&new["start_seconds"]) - f(&old["start_seconds"]);
        assert!(shift.abs() <= 0.020 + 1e-6, "start moved {shift}");
        let (old_len, new_len) = (
            f(&old["end_seconds"]) - f(&old["start_seconds"]),
            f(&new["end_seconds"]) - f(&new["start_seconds"]),
        );
        assert!(
            (new_len / old_len - 1.0).abs() <= 0.10 + 1e-3,
            "length {old_len} -> {new_len}"
        );
        let velocity = new["velocity"].as_i64().unwrap() - old["velocity"].as_i64().unwrap();
        assert!(velocity.abs() <= 15, "velocity moved {velocity}");
        assert_eq!(new["pitch"], old["pitch"]);
        if shift.abs() > 1e-6 {
            moved += 1;
        }
    }
    assert!(moved >= 3, "only {moved} notes moved");
}

#[test]
fn humanize_midi_with_the_same_seed_gives_the_same_result() {
    let run = |seed: u64| {
        let reaper = FakeReaper::start().unwrap();
        with_notes(&reaper);
        reaper.ok(
            "humanize_midi",
            json!({"track": 0, "item": 0, "timing_ms": 30, "velocity": 20, "seed": seed}),
        );
        list_notes(&reaper)
    };
    if FakeReaper::start().is_none() {
        return;
    }
    assert_eq!(run(42), run(42));
    assert_ne!(run(42), run(43));
}

#[test]
fn humanize_midi_only_touches_the_chosen_pitch_and_time_range() {
    let reaper = reaper!();
    with_notes(&reaper);
    let before = list_notes(&reaper);
    // Pitch 60 is at 0 s and 1.5 s; the range keeps only the second.
    let result = reaper.ok(
        "humanize_midi",
        json!({"track": 0, "item": 0, "velocity": 20, "pitch": 60, "start_seconds": 1.0,
               "end_seconds": 2.0, "seed": 3}),
    );
    assert_eq!(result["humanized"], 1);
    let after = list_notes(&reaper);
    assert_eq!(&after[..3], &before[..3]);
    assert_eq!(after[3]["start_seconds"], before[3]["start_seconds"]);
    assert_ne!(after[3]["velocity"], before[3]["velocity"]);
}

#[test]
fn humanize_midi_keeps_values_valid_and_checks_its_arguments() {
    let reaper = reaper!();
    with_notes(&reaper);
    // A first note at the item start cannot move before it; velocities stay in 1-127.
    reaper.ok(
        "humanize_midi",
        json!({"track": 0, "item": 0, "timing_ms": 100, "velocity": 127, "seed": 11}),
    );
    let notes = list_notes(&reaper);
    assert!(f(&notes[0]["start_seconds"]) >= 0.0);
    for note in &notes {
        let velocity = note["velocity"].as_i64().unwrap();
        assert!((1..=127).contains(&velocity), "{velocity}");
        assert!(f(&note["end_seconds"]) > f(&note["start_seconds"]));
    }
    let error = reaper.call_err("humanize_midi", json!({"track": 0, "item": 0}));
    assert!(
        error.contains("timing_ms, length_percent or velocity"),
        "{error}"
    );
    let error = reaper.call_err(
        "humanize_midi",
        json!({"track": 0, "item": 0, "length_percent": 150}),
    );
    assert!(error.contains("length_percent"), "{error}");
}

#[test]
fn transpose_midi_shifts_every_pitch_and_rejects_out_of_range_results() {
    let reaper = reaper!();
    with_notes(&reaper);
    let result = reaper.ok(
        "transpose_midi",
        json!({"track": 0, "item": 0, "semitones": 2}),
    );
    assert_eq!(result["transposed"], 4);
    let pitches: Vec<_> = list_notes(&reaper)
        .iter()
        .map(|n| n["pitch"].clone())
        .collect();
    assert_eq!(pitches, [json!(62), json!(64), json!(66), json!(62)]);

    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0.0, "end_seconds": 1.0}),
    );
    reaper.ok(
        "add_midi_notes",
        json!({"track": 0, "item": 0, "notes": [
            {"start_seconds": 0.0, "end_seconds": 0.5, "pitch": 127}
        ]}),
    );
    let error = reaper.call_err(
        "transpose_midi",
        json!({"track": 0, "item": 0, "semitones": 1}),
    );
    assert!(error.contains("pitch would be outside 0-127"), "{error}");
    assert_eq!(list_notes(&reaper)[0]["pitch"], 127);
}

#[test]
fn edit_midi_legato_extends_notes_to_the_next_onset_and_keeps_last_note() {
    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0.0, "end_seconds": 4.0}),
    );
    reaper.ok(
        "add_midi_notes",
        json!({"track": 0, "item": 0, "notes": [
            {"start_seconds": 0.0, "end_seconds": 0.7, "pitch": 60},
            {"start_seconds": 0.0, "end_seconds": 0.3, "pitch": 64},
            {"start_seconds": 0.5, "end_seconds": 0.8, "pitch": 62},
            {"start_seconds": 1.0, "end_seconds": 1.4, "pitch": 65}
        ]}),
    );

    let result = reaper.ok(
        "edit_midi",
        json!({"track": 0, "item": 0, "operation": "legato"}),
    );

    assert_eq!(result["edited"], 3);
    let notes = list_notes(&reaper);
    approx(&notes[0]["end_seconds"], 0.5);
    approx(&notes[1]["end_seconds"], 0.5);
    approx(&notes[2]["end_seconds"], 1.0);
    approx(&notes[3]["end_seconds"], 1.4);
}

fn velocities(reaper: &FakeReaper) -> Vec<i64> {
    list_notes(reaper)
        .iter()
        .map(|n| n["velocity"].as_i64().unwrap())
        .collect()
}

fn item_with_velocities(reaper: &FakeReaper, notes: Value) {
    reaper.tracks(&["Guitar"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0.0, "end_seconds": 4.0}),
    );
    reaper.ok(
        "add_midi_notes",
        json!({"track": 0, "item": 0, "notes": notes}),
    );
}

#[test]
fn edit_midi_scale_velocity_scales_and_clamps_to_1_127() {
    let reaper = reaper!();
    item_with_velocities(
        &reaper,
        json!([
            {"start_seconds": 0.0, "end_seconds": 0.4, "pitch": 40, "velocity": 100},
            {"start_seconds": 0.5, "end_seconds": 0.9, "pitch": 43, "velocity": 60},
            {"start_seconds": 1.0, "end_seconds": 1.4, "pitch": 45, "velocity": 2}
        ]),
    );
    let result = reaper.ok(
        "edit_midi",
        json!({"track": 0, "item": 0, "operation": "scale_velocity", "percent": 150}),
    );
    assert_eq!(result["edited"], 3);
    assert_eq!(velocities(&reaper), vec![127, 90, 3]);
    reaper.ok(
        "edit_midi",
        json!({"track": 0, "item": 0, "operation": "scale_velocity", "percent": 1}),
    );
    assert_eq!(velocities(&reaper), vec![1, 1, 1]);
}

#[test]
fn edit_midi_scale_velocity_needs_a_positive_percent() {
    let reaper = reaper!();
    item_with_velocities(
        &reaper,
        json!([{"start_seconds": 0.0, "end_seconds": 0.4, "pitch": 40, "velocity": 100}]),
    );
    for args in [
        json!({"track": 0, "item": 0, "operation": "scale_velocity"}),
        json!({"track": 0, "item": 0, "operation": "scale_velocity", "percent": 0}),
    ] {
        let error = reaper.call_err("edit_midi", args);
        assert!(error.contains("percent"), "{error}");
    }
    assert_eq!(velocities(&reaper), vec![100]);
}

#[test]
fn edit_midi_ramp_velocity_interpolates_by_note_start() {
    let reaper = reaper!();
    item_with_velocities(
        &reaper,
        json!([
            {"start_seconds": 0.0, "end_seconds": 0.4, "pitch": 40, "velocity": 90},
            {"start_seconds": 0.0, "end_seconds": 0.4, "pitch": 47, "velocity": 90},
            {"start_seconds": 1.0, "end_seconds": 1.4, "pitch": 45, "velocity": 90},
            {"start_seconds": 2.0, "end_seconds": 2.4, "pitch": 43, "velocity": 90},
            {"start_seconds": 4.0, "end_seconds": 4.4, "pitch": 40, "velocity": 90}
        ]),
    );
    let result = reaper.ok(
        "edit_midi",
        json!({"track": 0, "item": 0, "operation": "ramp_velocity",
               "from_velocity": 20, "to_velocity": 100}),
    );
    assert_eq!(result["edited"], 5);
    assert_eq!(velocities(&reaper), vec![20, 20, 40, 60, 100]);
}

#[test]
fn edit_midi_ramp_velocity_needs_both_ends_in_range() {
    let reaper = reaper!();
    item_with_velocities(
        &reaper,
        json!([{"start_seconds": 0.0, "end_seconds": 0.4, "pitch": 40, "velocity": 90}]),
    );
    for args in [
        json!({"track": 0, "item": 0, "operation": "ramp_velocity", "from_velocity": 20}),
        json!({"track": 0, "item": 0, "operation": "ramp_velocity",
               "from_velocity": 0, "to_velocity": 50}),
        json!({"track": 0, "item": 0, "operation": "ramp_velocity",
               "from_velocity": 20, "to_velocity": 128}),
    ] {
        let error = reaper.call_err("edit_midi", args);
        assert!(error.contains("velocity"), "{error}");
    }
    assert_eq!(velocities(&reaper), vec![90]);
}

#[test]
fn edit_midi_remove_overlaps_trims_a_note_at_the_next_same_pitch_onset() {
    let reaper = reaper!();
    item_with_velocities(
        &reaper,
        json!([
            {"start_seconds": 0.0, "end_seconds": 1.2, "pitch": 40},
            {"start_seconds": 0.5, "end_seconds": 1.5, "pitch": 40},
            {"start_seconds": 1.0, "end_seconds": 1.8, "pitch": 40},
            {"start_seconds": 0.2, "end_seconds": 2.0, "pitch": 52},
            {"start_seconds": 3.0, "end_seconds": 3.5, "pitch": 40}
        ]),
    );
    let result = reaper.ok(
        "edit_midi",
        json!({"track": 0, "item": 0, "operation": "remove_overlaps"}),
    );
    assert_eq!(result["edited"], 2);
    let notes = list_notes(&reaper);
    let ends: Vec<(f64, f64)> = notes
        .iter()
        .map(|n| {
            (
                n["start_seconds"].as_f64().unwrap(),
                n["end_seconds"].as_f64().unwrap(),
            )
        })
        .collect();
    let end_of = |start: f64, pitch: i64| {
        let i = notes
            .iter()
            .position(|n| {
                (n["start_seconds"].as_f64().unwrap() - start).abs() < 1e-6 && n["pitch"] == pitch
            })
            .unwrap();
        ends[i].1
    };
    approx(&json!(end_of(0.0, 40)), 0.5);
    approx(&json!(end_of(0.5, 40)), 1.0);
    approx(&json!(end_of(1.0, 40)), 1.8);
    approx(&json!(end_of(0.2, 52)), 2.0);
    approx(&json!(end_of(3.0, 40)), 3.5);
}

#[test]
fn snap_midi_to_scale_uses_nearest_pitch_and_lower_pitch_on_ties() {
    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0.0, "end_seconds": 4.0}),
    );
    reaper.ok(
        "add_midi_notes",
        json!({"track": 0, "item": 0, "notes": [
            {"start_seconds": 0.0, "end_seconds": 0.4, "pitch": 61},
            {"start_seconds": 0.5, "end_seconds": 0.9, "pitch": 63},
            {"start_seconds": 1.0, "end_seconds": 1.4, "pitch": 65},
            {"start_seconds": 1.5, "end_seconds": 1.9, "pitch": 66}
        ]}),
    );
    let result = reaper.ok(
        "snap_midi_to_scale",
        json!({"track": 0, "item": 0, "root": 0, "scale": "major"}),
    );
    assert_eq!(result["snapped"], 4);
    let pitches: Vec<_> = list_notes(&reaper)
        .iter()
        .map(|n| n["pitch"].clone())
        .collect();
    assert_eq!(pitches, [json!(60), json!(62), json!(65), json!(65)]);
}

fn progression(reaper: &FakeReaper, chords: &[&str]) -> anyhow::Result<Value> {
    let chords: Vec<String> = chords.iter().map(ToString::to_string).collect();
    // 120 BPM in 4/4: a chord lasts 2 s.
    reaper_chords::chord_progression(&reaper.client, 0, &chords, &chords::Params::new(120.0))
}

#[test]
fn chord_progression_creates_an_item_over_the_whole_span_and_adds_the_notes() {
    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    let result = progression(&reaper, &["C", "Am7", "F/C"]).unwrap();
    assert_eq!(result["item"], 0);
    assert_eq!(result["notes"], 11);
    let items = reaper.ok("list_items", json!({"track": 0}));
    let items = items.as_array().unwrap();
    assert_eq!(items.len(), 1);
    approx(&items[0]["position"], 0.0);
    approx(&items[0]["length"], 6.0);
    let notes = list_notes(&reaper);
    assert_eq!(notes.len(), 11);
    let first: Vec<_> = notes.iter().filter(|n| n["start_seconds"] == 0.0).collect();
    assert_eq!(first.len(), 3);
    let mut pitches = notes.iter().map(|n| n["pitch"].as_i64().unwrap());
    assert_eq!(pitches.next_back(), Some(60));
}

#[test]
fn chord_progression_with_a_bad_chord_creates_no_item() {
    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    let error = progression(&reaper, &["C", "Hm7", "F"]).unwrap_err();
    assert!(error.to_string().contains("Hm7"), "{error}");
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().unwrap().len(), 0, "{items}");
}

#[test]
fn drum_pattern_notes_round_trip_through_the_fake_bridge() {
    let reaper = reaper!();
    reaper.tracks(&["Grid"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 4.0, "end_seconds": 6.0}),
    );
    let args: DrumPatternArgs = serde_json::from_value(json!({
        "track": 0,
        "item": 0,
        "start_seconds": 4.0,
        "tempo_bpm": 120.0,
        "step_beats": 0.5,
        "note_length_beats": 0.25,
        "rows": [
            {"pitch": 36, "grid": "x--x"},
            {"pitch": 42, "grid": "-x-x"}
        ]
    }))
    .unwrap();

    let result = drum_pattern(&reaper.client, &args).unwrap();

    assert_eq!(result["added"], 4);
    let notes = list_notes(&reaper);
    assert_eq!(notes.len(), 4);
    assert_eq!(
        notes
            .iter()
            .map(|note| note["pitch"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [36, 42, 36, 42]
    );
    approx(&notes[0]["start_seconds"], 4.0);
    approx(&notes[1]["start_seconds"], 4.25);
    approx(&notes[2]["start_seconds"], 4.75);
    approx(&notes[3]["start_seconds"], 4.75);
}

#[test]
fn drum_pattern_applies_shuffle_groove_through_the_fake_bridge() {
    let reaper = reaper!();
    reaper.tracks(&["Grid"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 4.0, "end_seconds": 6.0}),
    );
    let args: DrumPatternArgs = serde_json::from_value(json!({
        "track": 0,
        "item": 0,
        "start_seconds": 4.0,
        "tempo_bpm": 120.0,
        "step_beats": 0.5,
        "note_length_beats": 0.25,
        "groove": "shuffle",
        "rows": [{"pitch": 42, "grid": "xxxx"}]
    }))
    .unwrap();

    let result = drum_pattern(&reaper.client, &args).unwrap();

    assert_eq!(result["added"], 4);
    let notes = list_notes(&reaper);
    assert_eq!(notes.len(), 4);
    for (note, expected) in notes.iter().zip([4.0, 4.3335, 4.5, 4.8335]) {
        approx(&note["start_seconds"], expected);
    }
}

#[test]
fn drum_pattern_rejects_invalid_grid_without_writing_to_the_fake_bridge() {
    let reaper = reaper!();
    reaper.tracks(&["Grid"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 4.0, "end_seconds": 6.0}),
    );
    let args: DrumPatternArgs = serde_json::from_value(json!({
        "track": 0,
        "item": 0,
        "start_seconds": 4.0,
        "tempo_bpm": 120.0,
        "step_beats": 0.5,
        "note_length_beats": 0.25,
        "rows": [{"pitch": 36, "grid": "x?"}]
    }))
    .unwrap();

    assert!(drum_pattern(&reaper.client, &args).is_err());
    assert!(list_notes(&reaper).is_empty());
}

fn track_with_note_names(reaper: &FakeReaper, name: &str, lines: &str) {
    let chunk = format!("<TRACK\n  NAME \"{name}\"\n  <MIDINOTENAMES\n{lines}\n  >\n>\n");
    reaper.ok("set_track_state_chunk", json!({"track": 0, "chunk": chunk}));
}

#[test]
fn discover_drum_map_reads_all_channel_and_channel_note_names() {
    let reaper = reaper!();
    reaper.tracks(&["Kit"]);
    track_with_note_names(
        &reaper,
        "Kit",
        "    -1 36 \"Kick\" 0 36\n    -1 38 \"Snare\" 0 38\n    9 42 \"Closed Hat\" 0 42\n    9 38 \"Rim\" 0 38",
    );

    let map = reaper.ok("discover_drum_map", json!({"track": 0}));

    assert_eq!(
        map,
        json!({
            "track": 0,
            "count": 4,
            "notes": [
                {"pitch": 36, "name": "Kick", "channel": -1},
                {"pitch": 38, "name": "Snare", "channel": -1},
                {"pitch": 38, "name": "Rim", "channel": 9},
                {"pitch": 42, "name": "Closed Hat", "channel": 9}
            ]
        })
    );
}

#[test]
fn discover_drum_map_keeps_equal_names_on_different_channels() {
    let reaper = reaper!();
    reaper.tracks(&["Kit"]);
    track_with_note_names(
        &reaper,
        "Kit",
        "    0 36 \"Kick\" 0 36\n    9 36 \"Kick\" 0 36\n    2 40 \"Tom\" 0 40\n    3 40 \"Tom\" 0 40",
    );

    let map = reaper.ok("discover_drum_map", json!({"track": 0}));

    assert_eq!(
        map,
        json!({
            "track": 0,
            "count": 4,
            "notes": [
                {"pitch": 36, "name": "Kick", "channel": 0},
                {"pitch": 36, "name": "Kick", "channel": 9},
                {"pitch": 40, "name": "Tom", "channel": 2},
                {"pitch": 40, "name": "Tom", "channel": 3}
            ]
        })
    );
}

#[test]
fn discover_drum_map_omits_a_channel_name_equal_to_the_all_channel_name() {
    let reaper = reaper!();
    reaper.tracks(&["Kit"]);
    track_with_note_names(
        &reaper,
        "Kit",
        "    -1 36 \"Kick\" 0 36\n    9 36 \"Kick\" 0 36\n    5 36 \"Boom\" 0 36",
    );

    let map = reaper.ok("discover_drum_map", json!({"track": 0}));

    assert_eq!(
        map,
        json!({
            "track": 0,
            "count": 2,
            "notes": [
                {"pitch": 36, "name": "Kick", "channel": -1},
                {"pitch": 36, "name": "Boom", "channel": 5}
            ]
        })
    );
}

#[test]
fn discover_drum_map_returns_an_empty_map_when_no_plugin_exposes_names() {
    let reaper = reaper!();
    reaper.tracks(&["Audio"]);

    let map = reaper.ok("discover_drum_map", json!({"track": 0}));

    assert_eq!(map, json!({"track": 0, "count": 0, "notes": []}));
    assert_eq!(
        reaper.ok("discover_drum_map", json!({"track": -1})),
        json!({"track": -1, "count": 0, "notes": []})
    );
}

#[test]
fn discover_drum_map_rejects_an_out_of_range_track() {
    let reaper = reaper!();
    reaper.tracks(&["Kit"]);

    let error = reaper.call_err("discover_drum_map", json!({"track": 1}));

    assert!(error.contains("track index is out of range"), "{error}");
}
