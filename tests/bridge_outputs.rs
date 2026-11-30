//! Hardware outputs of a track (#23).
#![cfg(unix)]

mod common;

use serde_json::{json, Value};

fn approx(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

#[test]
fn hardware_outputs_are_created_listed_changed_and_removed() {
    let reaper = reaper!();
    reaper.tracks(&["Click", "Bus"]);
    assert_eq!(
        reaper.ok("list_hardware_outputs", json!({"track": 0})),
        json!([])
    );
    let output = reaper.ok(
        "create_hardware_output",
        json!({"track": 0, "output_channel": 3, "volume_db": -6.0, "mono": true}),
    );
    assert_eq!(output["output_channel"], 3);
    assert_eq!(output["output_name"], "Out 3");
    assert_eq!(output["mono"], true);
    approx(&output["volume_db"], -6.0);

    let output = reaper.ok(
        "set_hardware_output",
        json!({"track": 0, "index": 0, "output_channel": 1, "mono": false, "mute": true, "mode": 1}),
    );
    assert_eq!(output["output_channel"], 1);
    assert_eq!(output["mono"], false);
    assert_eq!(output["mute"], true);
    assert_eq!(output["mode"], 1);

    // Hardware outputs are separate from sends.
    reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    assert_eq!(
        reaper.ok("list_sends", json!({"track": 0}))["sends"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        reaper
            .ok("list_hardware_outputs", json!({"track": 0}))
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let remaining = reaper.ok("remove_hardware_output", json!({"track": 0, "index": 0}));
    assert_eq!(remaining, json!([]));
}

#[test]
fn hardware_output_tools_validate_index_and_channel() {
    let reaper = reaper!();
    reaper.tracks(&["Click"]);
    let error = reaper.call_err(
        "set_hardware_output",
        json!({"track": 0, "index": 0, "mute": true}),
    );
    assert!(
        error.ends_with("hardware output index is out of range"),
        "{error}"
    );
    let error = reaper.call_err(
        "create_hardware_output",
        json!({"track": 0, "output_channel": 0}),
    );
    assert!(
        error.ends_with("output_channel must be an integer >= 1"),
        "{error}"
    );
}

#[test]
fn list_outputs_names_the_audio_outputs() {
    let reaper = reaper!();
    let outputs = reaper.ok("list_outputs", json!({}));
    assert_eq!(outputs.as_array().unwrap().len(), 4);
    assert_eq!(outputs[0], json!({"channel": 1, "name": "Out 1"}));
}
