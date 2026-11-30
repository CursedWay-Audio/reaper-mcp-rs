//! FX presets: names, choosing one, and listing without changing the plugin (#49).
#![cfg(unix)]

mod common;

use serde_json::json;

fn with_comp(reaper: &common::FakeReaper) {
    reaper.tracks(&["Vox"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
}

#[test]
fn list_fx_presets_names_every_preset() {
    let reaper = reaper!();
    with_comp(&reaper);
    let presets = reaper.ok("list_fx_presets", json!({"track": 0, "fx": 0}));
    assert_eq!(presets["count"], 2);
    assert_eq!(presets["presets"], json!(["Default", "Vocal"]));
    assert_eq!(presets["current"], "");
}

#[test]
fn listing_presets_leaves_the_plugin_as_it_was() {
    let reaper = reaper!();
    with_comp(&reaper);
    reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "Threshold", "value": 0.42}),
    );
    reaper.ok("list_fx_presets", json!({"track": 0, "fx": 0}));
    let params = reaper.ok("list_fx_params", json!({"track": 0, "fx": 0}));
    let threshold = params["params"][0]["normalized"].as_f64().unwrap();
    assert!((threshold - 0.42).abs() < 1e-9, "{threshold}");
}

#[test]
fn set_fx_preset_applies_a_preset_by_name() {
    let reaper = reaper!();
    with_comp(&reaper);
    let result = reaper.ok(
        "set_fx_preset",
        json!({"track": 0, "fx": 0, "preset": "Vocal"}),
    );
    assert_eq!(result["preset"], "Vocal");
    let params = reaper.ok("list_fx_params", json!({"track": 0, "fx": 0}));
    assert!((params["params"][0]["normalized"].as_f64().unwrap() - 0.7).abs() < 1e-9);
    assert_eq!(
        reaper.ok("list_fx_presets", json!({"track": 0, "fx": 0}))["current"],
        "Vocal"
    );
    let error = reaper.call_err(
        "set_fx_preset",
        json!({"track": 0, "fx": 0, "preset": "Drums"}),
    );
    assert!(error.ends_with("preset not found: Drums"), "{error}");
}
