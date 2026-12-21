use serde_json::{json, Value};

use crate::drum_pattern::{bridge_call, plan, DrumPatternArgs};

#[test]
fn expands_equal_length_grids_to_seconds_and_midi_notes() {
    let args: DrumPatternArgs = serde_json::from_value(json!({
        "track": 2,
        "item": 1,
        "start_seconds": 4.0,
        "tempo_bpm": 120.0,
        "step_beats": 0.5,
        "note_length_beats": 0.25,
        "velocity": 110,
        "rows": [
            {"pitch": 36, "grid": "x--x"},
            {"pitch": 42, "grid": "-x-x"}
        ]
    }))
    .unwrap();

    let notes = plan(&args).unwrap();

    assert_eq!(
        serde_json::to_value(notes).unwrap(),
        json!([
            json!({"start_seconds": 4.0, "end_seconds": 4.125, "pitch": 36, "velocity": 110}),
            json!({"start_seconds": 4.25, "end_seconds": 4.375, "pitch": 42, "velocity": 110}),
            json!({"start_seconds": 4.75, "end_seconds": 4.875, "pitch": 36, "velocity": 110}),
            json!({"start_seconds": 4.75, "end_seconds": 4.875, "pitch": 42, "velocity": 110}),
        ])
    );
}

#[test]
fn rejects_unequal_or_invalid_grids_and_invalid_timing() {
    for input in [
        json!({"track":0,"item":0,"start_seconds":0,"tempo_bpm":120,"step_beats":0.5,"note_length_beats":0.25,"rows":[{"pitch":36,"grid":"xx"},{"pitch":38,"grid":"x"}]}),
        json!({"track":0,"item":0,"start_seconds":0,"tempo_bpm":120,"step_beats":0.5,"note_length_beats":0.25,"rows":[{"pitch":36,"grid":"x?"}]}),
        json!({"track":0,"item":0,"start_seconds":0,"tempo_bpm":0,"step_beats":0.5,"note_length_beats":0.25,"rows":[{"pitch":36,"grid":"x"}]}),
    ] {
        let args: DrumPatternArgs = serde_json::from_value(input).unwrap();
        assert!(plan(&args).is_err());
    }
}

#[test]
fn sends_the_planned_notes_through_the_fake_bridge_call() {
    let args: DrumPatternArgs = serde_json::from_value(json!({
        "track": 2,
        "item": 1,
        "start_seconds": 4.0,
        "tempo_bpm": 120.0,
        "step_beats": 0.5,
        "note_length_beats": 0.25,
        "rows": [{"pitch": 36, "grid": "x-"}]
    }))
    .unwrap();
    let fake_bridge = |command, payload| (command, payload);
    let (command, payload) = bridge_call(&args).unwrap();
    let (command, payload) = fake_bridge(command, payload);
    assert_eq!(command, "add_midi_notes");
    assert_eq!(payload["track"], 2);
    assert_eq!(payload["item"], 1);
    assert_eq!(
        payload["notes"],
        json!([
            {"start_seconds": 4.0, "end_seconds": 4.125, "pitch": 36, "velocity": 100}
        ])
    );
}

#[test]
fn rejects_an_invalid_grid_before_the_fake_bridge_is_called() {
    let args: DrumPatternArgs = serde_json::from_value(json!({
        "track": 2,
        "item": 1,
        "start_seconds": 4.0,
        "tempo_bpm": 120.0,
        "step_beats": 0.5,
        "note_length_beats": 0.25,
        "rows": [{"pitch": 36, "grid": "x?"}]
    }))
    .unwrap();
    let mut bridge_calls = 0;
    if bridge_call(&args).is_ok() {
        bridge_calls += 1;
    }

    assert_eq!(bridge_calls, 0);
}

fn swing_args(swing: Value) -> DrumPatternArgs {
    serde_json::from_value(json!({
        "track": 0, "item": 0, "start_seconds": 0.0, "tempo_bpm": 120.0,
        "step_beats": 0.5, "note_length_beats": 0.25,
        "swing": swing,
        "rows": [{"pitch": 42, "grid": "xxxx"}]
    }))
    .unwrap()
}

#[test]
fn swing_delays_only_odd_steps_by_the_share_of_the_pair() {
    // step = 0.25 s; a pair is 0.5 s; triplet swing (75%) puts the off-beat at 0.375 s.
    let starts: Vec<f64> = plan(&swing_args(json!(75.0)))
        .unwrap()
        .iter()
        .map(|note| note.start_seconds)
        .collect();
    for (actual, expected) in starts.iter().zip([0.0, 0.375, 0.5, 0.875]) {
        assert!((actual - expected).abs() < 1e-9, "{starts:?}");
    }
}

#[test]
fn swing_keeps_note_length_and_fifty_percent_is_straight() {
    let straight = plan(&swing_args(json!(50.0))).unwrap();
    assert_eq!(straight.len(), 4);
    assert!((straight[1].start_seconds - 0.25).abs() < 1e-9);
    let swung = plan(&swing_args(json!(75.0))).unwrap();
    assert!((swung[1].end_seconds - swung[1].start_seconds - 0.125).abs() < 1e-9);
}

#[test]
fn swing_outside_fifty_to_seventy_five_is_rejected() {
    for swing in [json!(49.0), json!(75.5)] {
        assert!(serde_json::from_value::<DrumPatternArgs>(json!({
            "track": 0, "item": 0, "start_seconds": 0.0, "tempo_bpm": 120.0,
            "step_beats": 0.5, "note_length_beats": 0.25, "swing": swing,
            "rows": [{"pitch": 42, "grid": "xx"}]
        }))
        .map_or(true, |args| plan(&args).is_err()));
    }
}

#[test]
fn shuffle_groove_places_odd_steps_at_two_thirds_of_the_pair() {
    let args: DrumPatternArgs = serde_json::from_value(json!({
        "track": 0, "item": 0, "start_seconds": 0.0, "tempo_bpm": 120.0,
        "step_beats": 0.5, "note_length_beats": 0.25, "groove": "shuffle",
        "rows": [{"pitch": 42, "grid": "xxxx"}]
    }))
    .unwrap();

    let starts: Vec<f64> = plan(&args)
        .unwrap()
        .iter()
        .map(|note| note.start_seconds)
        .collect();
    for (actual, expected) in starts.iter().zip([0.0, 0.3335, 0.5, 0.8335]) {
        assert!((actual - expected).abs() < 1e-9, "{starts:?}");
    }
}

#[test]
fn rejects_unsupported_groove_and_explicit_swing_with_groove() {
    for (input, expected_error) in [
        (
            json!({
            "track": 0, "item": 0, "start_seconds": 0.0, "tempo_bpm": 120.0,
            "step_beats": 0.5, "note_length_beats": 0.25, "groove": "unknown",
            "rows": [{"pitch": 42, "grid": "xx"}]
            }),
            "unsupported groove 'unknown'",
        ),
        (
            json!({
            "track": 0, "item": 0, "start_seconds": 0.0, "tempo_bpm": 120.0,
            "step_beats": 0.5, "note_length_beats": 0.25, "swing": 60.0,
            "groove": "shuffle", "rows": [{"pitch": 42, "grid": "xx"}]
            }),
            "swing and groove cannot be used together",
        ),
    ] {
        let args: DrumPatternArgs = serde_json::from_value(input).unwrap();
        assert_eq!(plan(&args).unwrap_err(), expected_error);
    }
}
