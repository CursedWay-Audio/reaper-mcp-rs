//! Offline FX and the record-input FX chain through the real Lua bridge.
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

/// Track 0 with a ReaComp in its FX chain.
fn compressor(reaper: &FakeReaper) {
    reaper.tracks(&["A"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
}

fn names(list: &Value) -> Vec<&str> {
    let list = list.as_array().expect("a list");
    list.iter().map(|fx| fx["name"].as_str().unwrap()).collect()
}

#[test]
fn set_fx_enabled_takes_an_fx_offline_and_online() {
    let reaper = reaper!();
    compressor(&reaper);
    let off = reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "fx": 0, "offline": true}),
    );
    assert_eq!(off["offline"], true);
    assert_eq!(off["enabled"], true);
    assert_eq!(
        reaper.ok("list_fx", json!({"track": 0}))[0]["offline"],
        true
    );
    let on = reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "fx": 0, "offline": false, "enabled": false}),
    );
    assert_eq!(on["offline"], false);
    assert_eq!(on["enabled"], false);
}

#[test]
fn set_fx_enabled_needs_enabled_or_offline() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err("set_fx_enabled", json!({"track": 0, "fx": 0}));
    assert!(error.contains("enabled, offline or both"), "{error}");
}

#[test]
fn input_fx_are_a_chain_of_their_own() {
    let reaper = reaper!();
    compressor(&reaper);
    let input = json!({"track": 0, "input": true});
    let added = reaper.ok(
        "add_fx",
        json!({"track": 0, "input": true, "name": "ReaEQ"}),
    );
    assert_eq!(added["index"], 0);
    assert_eq!(added["name"], "ReaEQ");
    reaper.ok(
        "add_fx",
        json!({"track": 0, "input": true, "name": "ReaComp"}),
    );
    assert_eq!(
        names(&reaper.ok("list_fx", input.clone())),
        ["ReaEQ", "ReaComp"]
    );
    assert_eq!(
        names(&reaper.ok("list_fx", json!({"track": 0}))),
        ["ReaComp"]
    );

    let set = reaper.ok(
        "set_fx_param",
        json!({"track": 0, "input": true, "fx": 0, "param": "Gain", "value": 0.75}),
    );
    assert_eq!(set["formatted"], "12.0 dB");
    let params = reaper.ok(
        "list_fx_params",
        json!({"track": 0, "input": true, "fx": 0}),
    );
    assert_eq!(params["params"][0]["normalized"], 0.75);
    reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "input": true, "fx": 0, "offline": true}),
    );
    assert_eq!(reaper.ok("list_fx", input.clone())[0]["offline"], true);
    assert_eq!(
        reaper.ok("list_fx", json!({"track": 0}))[0]["offline"],
        false
    );

    let moved = reaper.ok(
        "move_fx",
        json!({"track": 0, "input": true, "fx": 1, "to_index": 0}),
    );
    assert_eq!(moved["fx"], json!(["ReaComp", "ReaEQ"]));
    let removed = reaper.ok("remove_fx", json!({"track": 0, "input": true, "fx": 0}));
    assert_eq!(removed["removed"], "ReaComp");
    assert_eq!(names(&reaper.ok("list_fx", input)), ["ReaEQ"]);
    assert_eq!(
        names(&reaper.ok("list_fx", json!({"track": 0}))),
        ["ReaComp"]
    );
}

#[test]
fn input_fx_are_refused_where_there_is_no_input_chain() {
    let reaper = reaper!();
    compressor(&reaper);
    let master = reaper.call_err("list_fx", json!({"track": -1, "input": true}));
    assert!(master.contains("monitoring"), "{master}");
    let take = reaper.call_err("list_fx", json!({"track": 0, "item": 0, "input": true}));
    assert!(take.contains("item and input"), "{take}");
    let range = reaper.call_err("remove_fx", json!({"track": 0, "input": true, "fx": 0}));
    assert!(range.contains("out of range"), "{range}");
    reaper.ok(
        "add_fx",
        json!({"track": 0, "input": true, "name": "ReaComp"}),
    );
    let envelope = reaper.call_err(
        "set_fx_envelope",
        json!({"track": 0, "input": true, "fx": 0, "param": "Ratio", "points": []}),
    );
    assert!(envelope.contains("no automation envelopes"), "{envelope}");
}

fn offline_warnings(result: &Value) -> Vec<String> {
    result["warnings"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|w| w.as_str())
                .filter(|w| w.contains("is offline"))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn renders_warn_about_offline_fx_on_rendered_tracks() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok("add_fx", json!({"track": -1, "name": "ReaEQ"}));
    let dir = reaper.dir.to_str().unwrap().to_string();
    let mix = json!({"directory": dir, "name": "mix"});
    let stems = |track: i32| json!({"directory": dir, "tracks": [track]});
    assert!(offline_warnings(&reaper.ok("render_project", mix.clone())).is_empty());

    reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "fx": 0, "offline": true}),
    );
    reaper.ok(
        "set_fx_enabled",
        json!({"track": -1, "fx": 0, "offline": true}),
    );
    let warnings = offline_warnings(&reaper.ok("render_project", mix));
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("ReaEQ") && warnings[0].contains("track -1"));
    assert!(warnings[1].contains("ReaComp") && warnings[1].contains("track 0 'A'"));
    // Stems do not go through the master chain.
    let warnings = offline_warnings(&reaper.ok("render_stems", stems(0)));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(offline_warnings(&reaper.ok("render_stems", stems(1))).is_empty());
}

#[test]
fn matrix_renders_warn_about_offline_fx_on_every_track() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok("add_fx", json!({"track": 1, "name": "ReaComp"}));
    reaper.ok("add_fx", json!({"track": -1, "name": "ReaEQ"}));
    for track in [-1, 0, 1] {
        reaper.ok(
            "set_fx_enabled",
            json!({"track": track, "fx": 0, "offline": true}),
        );
    }
    reaper.ok("set_track", json!({"track": 0, "mute": true}));
    reaper.ok("set_track", json!({"track": 1, "master_send": false}));
    let markers = reaper.ok(
        "add_markers",
        json!({"markers": [{"name": "Verse", "position_seconds": 0.0, "end_seconds": 4.0}]}),
    );
    reaper.ok(
        "set_region_render_matrix",
        json!({"region": markers["markers"][0]["number"], "tracks": [0]}),
    );
    let dir = reaper.dir.to_str().unwrap().to_string();
    let result = reaper.ok(
        "render_regions",
        json!({"directory": dir, "use_matrix": true}),
    );
    let warnings = offline_warnings(&result);
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert!(warnings[0].contains("ReaEQ") && warnings[0].contains("track -1"));
    assert!(warnings[1].contains("track 0 'A'") && warnings[2].contains("track 1 'B'"));
}
