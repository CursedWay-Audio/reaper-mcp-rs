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

/// Names of a tree level from list_fx_tree or move results.
fn names(level: &Value) -> Vec<String> {
    level
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["name"].as_str().unwrap().to_string())
        .collect()
}

/// Track 0 with ReaComp, then Outer holding Inner, with ReaEQ inside Inner.
fn nested(reaper: &FakeReaper) -> Value {
    with_fx(reaper);
    reaper.ok("create_fx_container", json!({"track": 0, "name": "Outer"}));
    let inner = reaper.ok(
        "create_fx_container",
        json!({"track": 0, "name": "Inner", "container": 2}),
    );
    // Top level ReaComp, ReaEQ, Outer (3 FX): Inner is item 1 of Outer, 0x2000000 + 3 + 4 * 1.
    assert_eq!(inner["address"], 0x200_0007);
    assert_eq!(inner["name"], "Inner");
    reaper.ok(
        "move_fx_to_container",
        json!({"track": 0, "fx": 1, "container": inner["address"]}),
    )
}

#[test]
fn containers_nest_and_fx_inside_them_stay_addressable() {
    let reaper = reaper!();
    let tree = nested(&reaper);
    let top = &tree["fx"];
    assert_eq!(names(top), ["ReaComp", "Outer"]);
    let inner = &top[1]["children"][0];
    assert_eq!(inner["name"], "Inner");
    assert_eq!(names(&inner["children"]), ["ReaEQ"]);
    // Two levels down: 0x2000000 + 2 + 3 * (1 + 2 * 1).
    let eq = inner["children"][0]["address"].clone();
    assert_eq!(eq, 0x200_000B);
    let set = reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": eq, "param": "Gain", "display_value": -6.0}),
    );
    assert_eq!(set["formatted"], "-6.0 dB");
    let listed = reaper.ok("list_fx_tree", json!({"track": 0}));
    assert_eq!(listed["fx"], tree["fx"]);

    // A third level: a container created inside Inner.
    let deep = reaper.ok(
        "create_fx_container",
        json!({"track": 0, "name": "Deep", "container": inner["address"]}),
    );
    assert_eq!(deep["name"], "Deep");
    let listed = reaper.ok("list_fx_tree", json!({"track": 0}));
    let inner = &listed["fx"][1]["children"][0];
    assert_eq!(names(&inner["children"]), ["ReaEQ", "Deep"]);
    assert_eq!(inner["children"][1]["address"], deep["address"]);
}

#[test]
fn an_fx_moves_between_nested_containers_and_out_of_them() {
    let reaper = reaper!();
    let tree = nested(&reaper);
    let outer = tree["fx"][1]["address"].clone();
    let eq = tree["fx"][1]["children"][0]["children"][0]["address"].clone();
    // From Inner up into Outer, before Inner.
    let tree = reaper.ok(
        "move_fx_to_container",
        json!({"track": 0, "fx": eq, "container": outer, "position": 0}),
    );
    assert_eq!(names(&tree["fx"][1]["children"]), ["ReaEQ", "Inner"]);
    // And out to the top level, first in the chain.
    let eq = tree["fx"][1]["children"][0]["address"].clone();
    let tree = reaper.ok(
        "move_fx_out_of_container",
        json!({"track": 0, "fx": eq, "position": 0}),
    );
    assert_eq!(names(&tree["fx"]), ["ReaEQ", "ReaComp", "Outer"]);
    assert_eq!(names(&tree["fx"][2]["children"]), ["Inner"]);
    // Without a position it goes to the end.
    let inner = tree["fx"][2]["children"][0]["address"].clone();
    let tree = reaper.ok("move_fx_out_of_container", json!({"track": 0, "fx": inner}));
    assert_eq!(names(&tree["fx"]), ["ReaEQ", "ReaComp", "Outer", "Inner"]);
}

#[test]
fn nested_moves_refuse_what_cannot_work() {
    let reaper = reaper!();
    let tree = nested(&reaper);
    let outer = tree["fx"][1]["address"].clone();
    let inner = tree["fx"][1]["children"][0]["address"].clone();
    let eq = tree["fx"][1]["children"][0]["children"][0]["address"].clone();
    let error = reaper.call_err(
        "move_fx_to_container",
        json!({"track": 0, "fx": outer, "container": inner}),
    );
    assert!(error.contains("inside itself"), "{error}");
    let error = reaper.call_err(
        "move_fx_to_container",
        json!({"track": 0, "fx": 0, "container": eq}),
    );
    assert!(error.contains("not a container"), "{error}");
    let error = reaper.call_err("move_fx_out_of_container", json!({"track": 0, "fx": 0}));
    assert!(error.contains("not inside a container"), "{error}");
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

/// Envelope tools resolve the address against the track itself, which in REAPER is userdata (#266).
#[test]
fn envelope_tools_take_an_fx_address_inside_a_container() {
    let reaper = reaper!();
    let tree = nested(&reaper);
    let eq = tree["fx"][1]["children"][0]["children"][0]["address"].clone();
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "fx": eq, "envelope": "Gain", "points": [{"time": 1.0, "value": 0.5}]}),
    );
    let set = reaper.ok(
        "set_envelope_active",
        json!({"track": 0, "fx": eq, "envelope": "Gain", "active": false}),
    );
    assert_eq!(set["active"], false);
}
