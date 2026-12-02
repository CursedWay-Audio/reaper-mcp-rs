//! Take FX through the same tools as track FX: `item` picks the active take's chain (#52).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

/// Track 0 with one audio item; returns the arguments that address that item's take.
fn with_take(reaper: &FakeReaper) -> Value {
    reaper.tracks(&["Gtr"]);
    let path = reaper.dir.join("clip.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 0.0}),
    );
    json!({"track": 0, "item": 0})
}

/// The track's own FX chain and FX envelopes stay empty: the tools worked on the take.
fn track_untouched(reaper: &FakeReaper) {
    assert_eq!(reaper.ok("list_fx", json!({"track": 0})), json!([]));
    let envelopes = reaper.ok("list_track_envelopes", json!({"track": 0}));
    assert_eq!(envelopes["fx_envelopes"], json!([]));
}

fn with(base: &Value, extra: Value) -> Value {
    let mut merged = base.clone();
    for (key, value) in extra.as_object().unwrap() {
        merged[key] = value.clone();
    }
    merged
}

#[test]
fn take_fx_are_added_listed_and_kept_apart_from_track_fx() {
    let reaper = reaper!();
    let take = with_take(&reaper);
    let added = reaper.ok("add_fx", with(&take, json!({"name": "ReaComp"})));
    assert_eq!(added["index"], 0);
    reaper.ok("add_fx", with(&take, json!({"name": "ReaEQ"})));
    let take_fx: Vec<_> = reaper
        .ok("list_fx", take.clone())
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(take_fx, ["ReaComp", "ReaEQ"]);
    assert_eq!(reaper.ok("list_fx", json!({"track": 0})), json!([]));
}

#[test]
fn take_fx_parameters_are_set_by_displayed_value() {
    let reaper = reaper!();
    let take = with_take(&reaper);
    reaper.ok("add_fx", with(&take, json!({"name": "ReaComp"})));
    let set = reaper.ok(
        "set_fx_param",
        with(
            &take,
            json!({"fx": 0, "param": "Threshold", "display_value": -18.0}),
        ),
    );
    assert_eq!(set["formatted"], "-18.0 dB");
    let params = reaper.ok("list_fx_params", with(&take, json!({"fx": 0})));
    assert_eq!(params["params"][0]["formatted"], "-18.0 dB");
    let shown = reaper.ok(
        "format_fx_param",
        with(&take, json!({"fx": 0, "param": "Ratio", "value": 0.0})),
    );
    assert_eq!(shown["formatted"], "1.0:1");
    track_untouched(&reaper);
}

#[test]
fn take_fx_move_enable_preset_and_remove() {
    let reaper = reaper!();
    let take = with_take(&reaper);
    reaper.ok("add_fx", with(&take, json!({"name": "ReaComp"})));
    reaper.ok("add_fx", with(&take, json!({"name": "ReaEQ"})));
    let moved = reaper.ok("move_fx", with(&take, json!({"fx": 1, "to_index": 0})));
    assert_eq!(moved["fx"], json!(["ReaEQ", "ReaComp"]));
    let disabled = reaper.ok(
        "set_fx_enabled",
        with(&take, json!({"fx": 1, "enabled": false})),
    );
    assert_eq!(disabled["enabled"], false);
    let presets = reaper.ok("list_fx_presets", with(&take, json!({"fx": 1})));
    assert_eq!(presets["presets"], json!(["Default", "Vocal"]));
    let applied = reaper.ok(
        "set_fx_preset",
        with(&take, json!({"fx": 1, "preset": "Vocal"})),
    );
    assert_eq!(applied["preset"], "Vocal");
    let removed = reaper.ok("remove_fx", with(&take, json!({"fx": 0})));
    assert_eq!(removed["removed"], "ReaEQ");
    assert_eq!(reaper.ok("list_fx", take).as_array().unwrap().len(), 1);
    track_untouched(&reaper);
}

#[test]
fn take_fx_envelopes_and_modulation() {
    let reaper = reaper!();
    let take = with_take(&reaper);
    reaper.ok("add_fx", with(&take, json!({"name": "ReaComp"})));
    let envelope = reaper.ok(
        "set_fx_envelope",
        with(
            &take,
            json!({"fx": 0, "param": "Threshold", "points": [
                {"time": 0.0, "value": 0.2}, {"time": 1.0, "value": 0.8}
            ]}),
        ),
    );
    assert_eq!(envelope["points"], 2);
    let modulation = reaper.ok(
        "set_param_modulation",
        with(
            &take,
            json!({"fx": 0, "param": "Ratio", "lfo": {"active": true, "shape": "sine"}}),
        ),
    );
    assert_eq!(modulation["active"], true);
    assert_eq!(modulation["lfo"]["shape"], "sine");
    track_untouched(&reaper);
}

#[test]
fn an_item_without_a_take_is_refused() {
    let reaper = reaper!();
    reaper.tracks(&["Gtr"]);
    let error = reaper.call_err("list_fx", json!({"track": 0, "item": 0}));
    assert!(error.ends_with("item index is out of range"), "{error}");
}

#[test]
fn set_fx_pins_works_on_a_track_and_on_a_take() {
    let reaper = reaper!();
    let take = with_take(&reaper);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok("add_fx", with(&take, json!({"name": "ReaComp"})));
    for target in [json!({"track": 0}), take.clone()] {
        let pins = reaper.ok(
            "set_fx_pins",
            with(&target, json!({"fx": 0, "pins": [{"pin": 0, "mask": 3}]})),
        );
        assert!(pins["inputs"].is_array(), "{target}: {pins}");
    }
}
