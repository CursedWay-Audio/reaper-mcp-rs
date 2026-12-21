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

fn lanes(reaper: &common::FakeReaper) {
    reaper.tracks(&["Vox"]);
    reaper.ok(
        "create_midi_item",
        json!({"track": 0, "start_seconds": 0.0, "end_seconds": 2.0}),
    );
    reaper.ok(
        "add_take",
        json!({"track": 0, "item": 0, "path": concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")}),
    );
    reaper.ok(
        "explode_takes",
        json!({"track": 0, "item": 0, "mode": "lanes"}),
    );
}

#[test]
fn select_comp_lane_plays_only_that_lane() {
    let reaper = reaper!();
    lanes(&reaper);
    let listed = reaper.ok("list_track_lanes", json!({"track": 0}));
    assert_eq!(listed["lanes"].as_array().unwrap().len(), 2, "{listed}");
    assert_eq!(listed["lanes"][0]["plays"], true);
    assert_eq!(listed["lanes"][1]["plays"], false);
    let selected = reaper.ok("select_comp_lane", json!({"track": 0, "lane": 1}));
    assert_eq!(selected["lanes"][0]["plays"], false, "{selected}");
    assert_eq!(selected["lanes"][1]["plays"], true);
    assert_eq!(selected["lanes"][1]["items"], json!([1]));
    let error = reaper.call_err("select_comp_lane", json!({"track": 0, "lane": 2}));
    assert!(error.contains("lane"), "{error}");
}

#[test]
fn lanes_of_a_track_without_fixed_lanes_are_refused() {
    let reaper = reaper!();
    reaper.tracks(&["Vox"]);
    let error = reaper.call_err("list_track_lanes", json!({"track": 0}));
    assert!(error.contains("fixed item lanes"), "{error}");
}

#[test]
fn set_record_range_sets_a_punch_range_and_starts_nothing() {
    let reaper = reaper!();
    reaper.tracks(&["Vox"]);
    reaper.ok("set_track", json!({"track": 0, "record_arm": true}));
    let set = reaper.ok(
        "set_record_range",
        json!({"mode": "punch", "start_seconds": 4.0, "end_seconds": 8.0, "lead_in_seconds": 2.0}),
    );
    assert_eq!(set["start_seconds"], 4.0, "{set}");
    assert_eq!(set["end_seconds"], 8.0);
    assert_eq!(set["cursor_seconds"], 2.0);
    assert_eq!(set["record_mode"], "time_selection_punch");
    assert_eq!(set["repeat"], false);
    assert_eq!(set["armed_tracks"], json!(["Vox"]));
    assert_eq!(reaper.ok("get_transport", json!({}))["state"], "stopped");
}

#[test]
fn set_record_range_loops_over_bars_and_warns_when_nothing_is_armed() {
    let reaper = reaper!();
    reaper.tracks(&["Vox"]);
    let set = reaper.ok(
        "set_record_range",
        json!({"mode": "loop", "start_bar": 2, "end_bar": 4}),
    );
    // Bars 2 to 4 at 120 BPM in 4/4.
    assert_eq!(set["start_seconds"], 2.0, "{set}");
    assert_eq!(set["end_seconds"], 6.0);
    assert_eq!(set["record_mode"], "normal");
    assert_eq!(set["repeat"], true);
    assert!(
        set["warnings"][0].as_str().unwrap().contains("armed"),
        "{set}"
    );
    let error = reaper.call_err("set_record_range", json!({"mode": "punch"}));
    assert!(error.contains("start"), "{error}");
}
