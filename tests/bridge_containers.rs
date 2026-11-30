//! FX containers, parameter modulation and parameter links (#25).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

fn approx(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

/// Track 0 with ReaComp (0) and ReaEQ (1).
fn with_fx(reaper: &FakeReaper) {
    reaper.tracks(&["Bus"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaEQ"}));
}

#[test]
fn fx_move_into_a_container_and_stay_addressable() {
    let reaper = reaper!();
    with_fx(&reaper);
    let container = reaper.ok(
        "create_fx_container",
        json!({"track": 0, "name": "Parallel"}),
    );
    assert_eq!(container["address"], 2);
    reaper.ok(
        "move_fx_to_container",
        json!({"track": 0, "fx": 0, "container": 2}),
    );
    // ReaEQ is now index 0 and the container index 1.
    let tree = reaper.ok(
        "move_fx_to_container",
        json!({"track": 0, "fx": 0, "container": 1, "position": 0}),
    );
    let top = tree["fx"].as_array().unwrap();
    assert_eq!(top.len(), 1);
    assert_eq!(top[0]["name"], "Parallel");
    assert_eq!(top[0]["is_container"], true);
    let children = top[0]["children"].as_array().unwrap();
    let names: Vec<_> = children
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["ReaEQ", "ReaComp"]);

    let eq = children[0]["address"].clone();
    assert!(eq.as_i64().unwrap() >= 0x200_0000);
    let set = reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": eq, "param": "Gain", "display_value": -6.0}),
    );
    assert_eq!(set["formatted"], "-6.0 dB");
}

#[test]
fn move_fx_to_container_needs_a_container() {
    let reaper = reaper!();
    with_fx(&reaper);
    let error = reaper.call_err(
        "move_fx_to_container",
        json!({"track": 0, "fx": 0, "container": 1}),
    );
    assert!(error.ends_with("fx 1 is not a container"), "{error}");
}

#[test]
fn an_lfo_and_an_audio_follower_modulate_a_parameter() {
    let reaper = reaper!();
    with_fx(&reaper);
    let modulation = reaper.ok(
        "set_param_modulation",
        json!({"track": 0, "fx": 0, "param": "Threshold", "baseline": 0.25,
               "lfo": {"active": true, "shape": "triangle", "speed": 2.0, "strength": 0.5, "tempo_sync": true},
               "acs": {"active": true, "attack": 10.0, "release": 200.0, "strength": 0.3}}),
    );
    assert_eq!(modulation["active"], true);
    approx(&modulation["baseline"], 0.25);
    assert_eq!(modulation["lfo"]["active"], true);
    assert_eq!(modulation["lfo"]["shape"], "triangle");
    approx(&modulation["lfo"]["speed"], 2.0);
    assert_eq!(modulation["lfo"]["tempo_sync"], true);
    approx(&modulation["acs"]["release"], 200.0);
    assert_eq!(
        reaper.ok(
            "get_param_modulation",
            json!({"track": 0, "fx": 0, "param": 0})
        ),
        modulation
    );

    let off = reaper.ok(
        "set_param_modulation",
        json!({"track": 0, "fx": 0, "param": "Threshold", "active": false}),
    );
    assert_eq!(off["active"], false);
}

#[test]
fn set_param_link_links_one_parameter_to_another() {
    let reaper = reaper!();
    with_fx(&reaper);
    let modulation = reaper.ok(
        "set_param_link",
        json!({"track": 0, "fx": 1, "param": "Gain", "source_fx": 0, "source_param": "Threshold",
               "scale": -1.0, "offset": 0.5}),
    );
    assert_eq!(modulation["link"]["active"], true);
    assert_eq!(modulation["link"]["source_fx"], 0);
    assert_eq!(modulation["link"]["source_param"], 0);
    approx(&modulation["link"]["scale"], -1.0);
    approx(&modulation["link"]["offset"], 0.5);
    let unlinked = reaper.ok(
        "set_param_link",
        json!({"track": 0, "fx": 1, "param": "Gain", "active": false}),
    );
    assert_eq!(unlinked["link"]["active"], false);
}
