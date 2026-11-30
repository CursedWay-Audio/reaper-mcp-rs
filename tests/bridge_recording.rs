//! Track color, record arm, record input, monitoring and record mode (#18).
#![cfg(unix)]

mod common;

use serde_json::{json, Value};

#[test]
fn a_new_track_reports_no_color_and_reapers_default_recording_state() {
    let reaper = reaper!();
    reaper.tracks(&["Vox"]);
    let track = reaper.ok("get_track", json!({"track": 0}));
    assert_eq!(track["color"], Value::Null);
    assert_eq!(track["record_arm"], false);
    // REAPER's defaults for a new track: mono input 1, monitoring on, record the input.
    assert_eq!(
        track["record_input"],
        json!({"kind": "audio", "channel": 1, "channels": "mono"})
    );
    assert_eq!(track["monitor"], "on");
    assert_eq!(track["record_mode"], "input");
}

#[test]
fn set_track_sets_and_clears_the_color() {
    let reaper = reaper!();
    reaper.tracks(&["Vox"]);
    let track = reaper.ok("set_track", json!({"track": 0, "color": "#FF8800"}));
    assert_eq!(track["color"], "#ff8800");
    let track = reaper.ok("set_track", json!({"track": 0, "color": "none"}));
    assert_eq!(track["color"], Value::Null);
    let error = reaper.call_err("set_track", json!({"track": 0, "color": "orange"}));
    assert!(
        error.ends_with("color must be a hex string like #ff8800, or none"),
        "{error}"
    );
}

#[test]
fn set_track_arms_and_sets_a_stereo_audio_input_with_monitoring() {
    let reaper = reaper!();
    reaper.tracks(&["Gtr"]);
    let track = reaper.ok(
        "set_track",
        json!({
            "track": 0, "record_arm": true, "monitor": "tape", "record_mode": "output_stereo",
            "record_input": {"kind": "audio", "channel": 3, "channels": "stereo"}
        }),
    );
    assert_eq!(track["record_arm"], true);
    assert_eq!(track["monitor"], "tape");
    assert_eq!(track["record_mode"], "output_stereo");
    assert_eq!(
        track["record_input"],
        json!({"kind": "audio", "channel": 3, "channels": "stereo"})
    );
}

#[test]
fn set_track_sets_a_midi_input_by_device_and_channel() {
    let reaper = reaper!();
    reaper.tracks(&["Keys"]);
    let track = reaper.ok(
        "set_track",
        json!({"track": 0, "record_input": {"kind": "midi", "device": 2, "channel": 10}}),
    );
    assert_eq!(
        track["record_input"],
        json!({"kind": "midi", "device": 2, "channel": 10})
    );
    let track = reaper.ok(
        "set_track",
        json!({"track": 0, "record_input": {"kind": "midi", "device": "all"}}),
    );
    assert_eq!(
        track["record_input"],
        json!({"kind": "midi", "device": "all", "channel": 0})
    );
    let track = reaper.ok(
        "set_track",
        json!({"track": 0, "record_input": {"kind": "none"}}),
    );
    assert_eq!(track["record_input"], json!({"kind": "none"}));
}

#[test]
fn set_track_rejects_bad_recording_values() {
    let reaper = reaper!();
    reaper.tracks(&["X"]);
    let error = reaper.call_err("set_track", json!({"track": 0, "monitor": "loud"}));
    assert!(
        error.ends_with("monitor must be off, on or tape"),
        "{error}"
    );
    let error = reaper.call_err("set_track", json!({"track": 0, "record_mode": "loop"}));
    assert!(error.contains("record_mode must be one of"), "{error}");
    let error = reaper.call_err(
        "set_track",
        json!({"track": 0, "record_input": {"kind": "midi", "channel": 17}}),
    );
    assert!(
        error.ends_with("channel must be from 0 (all) to 16"),
        "{error}"
    );
    let error = reaper.call_err(
        "set_track",
        json!({"track": 0, "record_input": {"kind": "audio", "channel": 0}}),
    );
    assert!(
        error.ends_with("channel must be an integer >= 1"),
        "{error}"
    );
}

#[test]
fn list_inputs_names_the_audio_and_midi_inputs() {
    let reaper = reaper!();
    let inputs = reaper.ok("list_inputs", json!({}));
    assert_eq!(
        inputs["audio"],
        json!([{"channel": 1, "name": "In 1"}, {"channel": 2, "name": "In 2"}])
    );
    assert_eq!(
        inputs["midi"],
        json!([{"device": 0, "name": "Fake MIDI In"}])
    );
}
