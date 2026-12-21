use serde_json::json;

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
