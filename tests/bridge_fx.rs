//! FX, FX parameter and automation envelope tools through the real Lua bridge.
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

fn approx(value: &Value, expected: f64, tolerance: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}

/// Track 0 with a ReaComp (Threshold, Ratio, Mode) on it.
fn compressor(reaper: &FakeReaper) {
    reaper.tracks(&["A"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
}

#[test]
fn add_fx_returns_the_index_and_parameter_count() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let fx = reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    assert_eq!(fx["index"], 0);
    assert_eq!(fx["name"], "ReaComp");
    assert_eq!(fx["param_count"], 3);
}

#[test]
fn add_fx_appends_after_the_existing_chain() {
    let reaper = reaper!();
    compressor(&reaper);
    let eq = reaper.ok("add_fx", json!({"track": 0, "name": "ReaEQ"}));
    assert_eq!(eq["index"], 1);
}

#[test]
fn add_fx_reports_a_plugin_that_cannot_be_found() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("add_fx", json!({"track": 0, "name": "NoSuchPlugin"}));
    assert!(
        error.contains("FX not found or could not be loaded: NoSuchPlugin"),
        "{error}"
    );
}

#[test]
fn add_fx_miss_lists_the_closest_installed_names() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("add_fx", json!({"track": 0, "name": "reasyn"}));
    assert!(error.contains("Closest installed names"), "{error}");
    assert!(error.contains("VSTi: ReaSynth (Cockos)"), "{error}");
    assert!(error.contains("VSTi: ReaSynDr (Cockos)"), "{error}");
    assert!(!error.contains("Volume Adjustment"), "{error}");
    let typo = reaper.call_err("add_fx", json!({"track": 0, "name": "ReaCmop"}));
    assert!(typo.contains("VST: ReaComp (Cockos)"), "{typo}");
}

#[test]
fn add_fx_miss_says_when_the_plugin_is_installed_but_did_not_load() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err(
        "add_fx",
        json!({"track": 0, "name": "VSTi: ReaSynDr (Cockos)"}),
    );
    assert!(
        error.contains("installed as VSTi: ReaSynDr (Cockos) but REAPER failed to load"),
        "{error}"
    );
}

#[test]
fn add_fx_rejects_an_empty_name() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("add_fx", json!({"track": 0, "name": ""}));
    assert!(error.contains("name must be a non-empty string"), "{error}");
}

#[test]
fn add_fx_rejects_a_track_out_of_range() {
    let reaper = reaper!();
    let error = reaper.call_err("add_fx", json!({"track": 0, "name": "ReaComp"}));
    assert!(error.contains("track index is out of range"), "{error}");
}

#[test]
fn list_fx_describes_each_plugin_in_chain_order() {
    let reaper = reaper!();
    compressor(&reaper);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaEQ"}));
    let chain = reaper.ok("list_fx", json!({"track": 0}));
    assert_eq!(chain[0]["name"], "ReaComp");
    assert_eq!(chain[0]["param_count"], 3);
    assert_eq!(chain[1]["name"], "ReaEQ");
    assert_eq!(chain[1]["enabled"], true);
}

#[test]
fn set_fx_enabled_bypasses_and_restores_a_plugin() {
    let reaper = reaper!();
    compressor(&reaper);
    let off = reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "fx": 0, "enabled": false}),
    );
    assert_eq!(off["enabled"], false);
    assert_eq!(
        reaper.ok("list_fx", json!({"track": 0}))[0]["enabled"],
        false
    );
    let on = reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "fx": 0, "enabled": true}),
    );
    assert_eq!(on["enabled"], true);
}

#[test]
fn set_fx_enabled_rejects_a_value_that_is_not_a_boolean() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err("set_fx_enabled", json!({"track": 0, "fx": 0, "enabled": 1}));
    assert!(error.contains("enabled must be a boolean"), "{error}");
}

#[test]
fn set_fx_enabled_rejects_an_fx_index_out_of_range() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err(
        "set_fx_enabled",
        json!({"track": 0, "fx": 1, "enabled": false}),
    );
    assert!(error.contains("fx index is out of range"), "{error}");
}

#[test]
fn remove_fx_deletes_the_plugin_and_names_it() {
    let reaper = reaper!();
    compressor(&reaper);
    let removed = reaper.ok("remove_fx", json!({"track": 0, "fx": 0}));
    assert_eq!(removed["removed"], "ReaComp");
    assert_eq!(reaper.ok("get_track", json!({"track": 0}))["fx_count"], 0);
}

#[test]
fn remove_fx_rejects_a_negative_fx_index() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err("remove_fx", json!({"track": 0, "fx": -1}));
    assert!(error.contains("fx must be an integer >= 0"), "{error}");
}

#[test]
fn list_fx_params_shows_names_and_formatted_default_values() {
    let reaper = reaper!();
    compressor(&reaper);
    let listed = reaper.ok("list_fx_params", json!({"track": 0, "fx": 0}));
    assert_eq!(listed["fx"], "ReaComp");
    assert_eq!(listed["params"][0]["name"], "Threshold");
    assert_eq!(listed["params"][0]["formatted"], "0.0 dB");
    assert_eq!(listed["params"][1]["formatted"], "1.0:1");
    assert_eq!(listed["params"][2]["formatted"], "Stereo");
}

#[test]
fn set_fx_param_with_a_normalized_value_stores_it() {
    let reaper = reaper!();
    compressor(&reaper);
    let param = reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": 1, "value": 0.25}),
    );
    approx(&param["normalized"], 0.25, 1e-9);
    assert_eq!(param["formatted"], "5.8:1");
}

#[test]
fn set_fx_param_solves_a_displayed_number_by_name() {
    let reaper = reaper!();
    compressor(&reaper);
    let param = reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "threshold", "display_value": -18.0}),
    );
    // The fake prints -60 + 60 * value dB, so -18 dB is a normalized 0.7.
    approx(&param["normalized"], 0.7, 1e-3);
    assert_eq!(param["formatted"], "-18.0 dB");
}

#[test]
fn set_fx_param_finds_a_parameter_by_substring_of_its_name() {
    let reaper = reaper!();
    compressor(&reaper);
    let param = reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "rat", "value": 1.0}),
    );
    assert_eq!(param["name"], "Ratio");
}

#[test]
fn set_fx_param_picks_a_choice_by_its_displayed_text() {
    let reaper = reaper!();
    compressor(&reaper);
    let param = reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "Mode", "display_text": "mono"}),
    );
    assert_eq!(param["formatted"], "Mono");
    assert!(param["normalized"].as_f64().unwrap() >= 0.5);
}

#[test]
fn set_fx_param_rejects_display_text_no_value_shows() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "Mode", "display_text": "Surround"}),
    );
    assert!(
        error.contains("no value of the parameter displays 'Surround'"),
        "{error}"
    );
}

#[test]
fn set_fx_param_rejects_a_display_value_outside_the_range() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "Threshold", "display_value": -500.0}),
    );
    assert!(error.contains("outside the parameter range"), "{error}");
}

#[test]
fn set_fx_param_requires_exactly_one_way_to_say_the_value() {
    let reaper = reaper!();
    compressor(&reaper);
    let none = reaper.call_err("set_fx_param", json!({"track": 0, "fx": 0, "param": 0}));
    assert!(
        none.contains("pass exactly one of value, display_value or display_text"),
        "{none}"
    );
    let two = reaper.call_err(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": 0, "value": 0.5, "display_value": -10.0}),
    );
    assert!(
        two.contains("pass exactly one of value, display_value or display_text"),
        "{two}"
    );
}

#[test]
fn set_fx_param_rejects_a_value_the_plugin_refuses() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": 0, "value": 2.0}),
    );
    assert!(error.contains("FX rejected the parameter value"), "{error}");
}

#[test]
fn set_fx_param_rejects_an_unknown_parameter_name() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "Bogus", "value": 0.5}),
    );
    assert!(error.contains("no FX parameter matches 'Bogus'"), "{error}");
}

#[test]
fn set_fx_param_rejects_a_parameter_index_out_of_range() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": 3, "value": 0.5}),
    );
    assert!(error.contains("param index is out of range"), "{error}");
}

#[test]
fn set_fx_param_rejects_a_non_numeric_value() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": 0, "value": "loud"}),
    );
    assert!(error.contains("value must be a number"), "{error}");
}

#[test]
fn set_fx_params_reports_each_entry_and_continues_after_a_failure() {
    let reaper = reaper!();
    compressor(&reaper);
    let result = reaper.ok(
        "set_fx_params",
        json!({"track": 0, "fx": 0, "params": [
            {"param": "Threshold", "value": 0.5},
            {"param": "Bogus", "value": 0.1},
            {"param": "Ratio", "value": 1.0}]}),
    );
    let results = result["results"].as_array().unwrap();
    assert_eq!(results[0]["ok"], true);
    assert_eq!(results[0]["formatted"], "-30.0 dB");
    assert_eq!(results[1]["ok"], false);
    assert!(results[1]["error"]
        .as_str()
        .unwrap()
        .contains("no FX parameter matches 'Bogus'"));
    assert_eq!(results[2]["ok"], true);
    assert_eq!(results[2]["formatted"], "20.0:1");
}

#[test]
fn set_fx_params_rejects_params_that_are_not_a_list() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err(
        "set_fx_params",
        json!({"track": 0, "fx": 0, "params": "all"}),
    );
    assert!(error.contains("params must be a list"), "{error}");
}

#[test]
fn move_fx_forward_changes_the_chain_order() {
    let reaper = reaper!();
    compressor(&reaper);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaEQ"}));
    let moved = reaper.ok("move_fx", json!({"track": 0, "fx": 0, "to_index": 1}));
    assert_eq!(moved["fx"], json!(["ReaEQ", "ReaComp"]));
}

#[test]
fn move_fx_backward_changes_the_chain_order() {
    let reaper = reaper!();
    compressor(&reaper);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaEQ"}));
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    let moved = reaper.ok("move_fx", json!({"track": 0, "fx": 2, "to_index": 0}));
    assert_eq!(moved["fx"], json!(["ReaComp", "ReaComp", "ReaEQ"]));
}

#[test]
fn move_fx_to_the_same_position_changes_nothing() {
    let reaper = reaper!();
    compressor(&reaper);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaEQ"}));
    let moved = reaper.ok("move_fx", json!({"track": 0, "fx": 1, "to_index": 1}));
    assert_eq!(moved["fx"], json!(["ReaComp", "ReaEQ"]));
}

#[test]
fn move_fx_rejects_a_target_past_the_end_of_the_chain() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err("move_fx", json!({"track": 0, "fx": 0, "to_index": 1}));
    assert!(error.contains("to_index is out of range"), "{error}");
}

// Automation envelopes ---------------------------------------------------------------------------

#[test]
fn set_envelope_points_creates_the_volume_envelope_and_stores_points() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let result = reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume",
               "points": [{"time": 0.0, "value_db": -6.0}, {"time": 4.0, "value_db": 0.0}]}),
    );
    assert_eq!(result["points"], 2);
    let report = reaper.ok("list_track_envelopes", json!({"track": 0}));
    let volume = &report["envelopes"][0];
    assert_eq!(volume["name"], "Volume");
    assert_eq!(volume["points"], 2);
    assert_eq!(volume["unit"], "dB");
    approx(&volume["min"], -6.0, 1e-6);
    approx(&volume["max"], 0.0, 1e-6);
    approx(&volume["last_point_seconds"], 4.0, 1e-9);
}

#[test]
fn set_envelope_points_replaces_the_points_unless_clear_is_false() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let first = json!({"track": 0, "envelope": "Pan", "points": [{"time": 0.0, "value": -1.0}]});
    reaper.ok("set_envelope_points", first.clone());
    let replaced = reaper.ok("set_envelope_points", first);
    assert_eq!(replaced["points"], 1);
    let appended = reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Pan", "clear": false, "points": [{"time": 2.0, "value": 1.0}]}),
    );
    assert_eq!(appended["points"], 2);
}

#[test]
fn set_envelope_points_sorts_points_by_time() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Pan",
               "points": [{"time": 8.0, "value": 1.0}, {"time": 1.0, "value": -1.0}]}),
    );
    let pan = &reaper.ok("list_track_envelopes", json!({"track": 0}))["envelopes"][0];
    approx(&pan["first_point_seconds"], 1.0, 1e-9);
    approx(&pan["last_point_seconds"], 8.0, 1e-9);
}

#[test]
fn set_envelope_points_rejects_an_envelope_that_cannot_be_created() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Reverb Send", "points": []}),
    );
    assert!(
        error.contains("no such envelope on this track: Reverb Send"),
        "{error}"
    );
}

#[test]
fn set_envelope_points_rejects_points_that_are_not_a_list() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "points": 3}),
    );
    assert!(error.contains("points must be a list"), "{error}");
}

#[test]
fn set_envelope_points_rejects_a_point_without_a_value() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "points": [{"time": 1.0}]}),
    );
    assert!(
        error.contains("each point needs time and value (or value_db)"),
        "{error}"
    );
}

#[test]
fn set_envelope_points_rejects_a_missing_envelope_name() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("set_envelope_points", json!({"track": 0, "points": []}));
    assert!(
        error.contains("envelope must be a name such as Volume or Pan"),
        "{error}"
    );
}

#[test]
fn a_new_fx_parameter_envelope_is_listed_with_its_fx_and_parameter() {
    let reaper = reaper!();
    compressor(&reaper);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "fx": 0, "envelope": "Threshold", "points": [{"time": 0.0, "value": 0.5}]}),
    );
    let report = reaper.ok("list_track_envelopes", json!({"track": 0}));
    let entry = &report["fx_envelopes"][0];
    assert_eq!(entry["fx_name"], "ReaComp");
    assert_eq!(entry["param"], 0);
    assert_eq!(entry["name"], "Threshold");
    assert_eq!(entry["unit"], "-1..1");
}

#[test]
fn set_envelope_active_switches_the_envelope_off_and_on_again() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "points": [{"time": 0.0, "value_db": -6.0}]}),
    );
    let off = reaper.ok(
        "set_envelope_active",
        json!({"track": 0, "envelope": "Volume", "active": false}),
    );
    assert_eq!(off["active"], false);
    assert_eq!(
        reaper.ok("list_track_envelopes", json!({"track": 0}))["envelopes"][0]["active"],
        false
    );
    let on = reaper.ok(
        "set_envelope_active",
        json!({"track": 0, "envelope": "Volume", "active": true}),
    );
    assert_eq!(on["active"], true);
}

#[test]
fn set_envelope_active_rejects_an_envelope_the_track_does_not_have() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err(
        "set_envelope_active",
        json!({"track": 0, "envelope": "Volume", "active": false}),
    );
    assert!(
        error.contains("no such envelope on this track: Volume"),
        "{error}"
    );
}

#[test]
fn set_envelope_active_requires_a_boolean_active_flag() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err(
        "set_envelope_active",
        json!({"track": 0, "envelope": "Volume", "active": "off"}),
    );
    assert!(
        error.contains("envelope (name) and active (boolean) are required"),
        "{error}"
    );
}

#[test]
fn describe_track_explains_an_active_volume_envelope_after_the_fx_chain() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume",
               "points": [{"time": 0.0, "value_db": -6.0}, {"time": 4.0, "value_db": 0.0}]}),
    );
    let info = reaper.ok("describe_track", json!({"track": 0}));
    let note = info["notes"][0].as_str().unwrap();
    assert!(
        note.contains("an active Volume envelope runs after the FX chain"),
        "{note}"
    );
    approx(&info["post_fx_gain_db"]["minimum"], -6.0, 1e-6);
    approx(&info["post_fx_gain_db"]["maximum"], 0.0, 1e-6);
}

#[test]
fn describe_track_ignores_an_inactive_volume_envelope() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "points": [{"time": 0.0, "value_db": -6.0}]}),
    );
    reaper.ok(
        "set_envelope_active",
        json!({"track": 0, "envelope": "Volume", "active": false}),
    );
    let info = reaper.ok("describe_track", json!({"track": 0}));
    assert_eq!(info["notes"].as_array().map_or(usize::MAX, Vec::len), 0);
}

#[test]
fn describe_track_counts_fx_parameter_envelopes() {
    let reaper = reaper!();
    compressor(&reaper);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "fx": 0, "envelope": "Ratio", "points": [{"time": 0.0, "value": 0.5}]}),
    );
    let info = reaper.ok("describe_track", json!({"track": 0}));
    let notes = info["notes"].as_array().unwrap();
    assert!(
        notes
            .iter()
            .any(|n| n.as_str().unwrap().contains("1 FX parameter envelope(s)")),
        "{notes:?}"
    );
}

fn eq(reaper: &common::FakeReaper) {
    reaper.tracks(&["A"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaEQ (bands)"}));
}

#[test]
fn get_eq_bands_groups_the_parameters_by_band() {
    let reaper = reaper!();
    eq(&reaper);
    let eq = reaper.ok("get_eq_bands", json!({"track": 0, "fx": 0}));
    let bands = eq["bands"].as_array().unwrap();
    assert_eq!(bands.len(), 2, "{eq}");
    assert_eq!(bands[0]["band"], 0);
    assert_eq!(bands[0]["name"], "Low Shelf");
    assert_eq!(bands[0]["type"], "low_shelf");
    assert_eq!(bands[0]["enabled"], true);
    assert_eq!(bands[0]["frequency"]["formatted"], "120.0 Hz");
    assert_eq!(bands[0]["frequency"]["param"], 0);
    assert_eq!(bands[0]["gain"]["formatted"], "0.0 dB");
    assert_eq!(bands[1]["name"], "Band 2");
    assert_eq!(bands[1]["type"], "band");
    assert_eq!(bands[1]["gain"]["formatted"], "12.0 dB");
    assert_eq!(bands[1]["bandwidth"]["formatted"], "2.00");
    // Q of a two-octave band.
    assert!(
        (bands[1]["q"].as_f64().unwrap() - 0.6667).abs() < 1e-3,
        "{eq}"
    );
}

#[test]
fn set_eq_band_sets_type_frequency_gain_bandwidth_and_enable_in_one_step() {
    let reaper = reaper!();
    eq(&reaper);
    let result = reaper.ok(
        "set_eq_band",
        json!({"track": 0, "fx": 0, "band": 1, "type": "high_pass", "frequency": 500.0,
               "gain_db": -6.0, "bandwidth_oct": 1.0, "enabled": false}),
    );
    let band = &result["band"];
    assert_eq!(band["type"], "high_pass", "{result}");
    assert_eq!(band["enabled"], false);
    assert_eq!(band["frequency"]["formatted"], "500.0 Hz");
    assert_eq!(band["gain"]["formatted"], "-6.0 dB");
    assert_eq!(band["bandwidth"]["formatted"], "1.00");
    assert_eq!(
        reaper.ok("undo", json!({}))["undone"],
        json!(["MCP: set EQ band"])
    );
}

#[test]
fn set_eq_band_refuses_before_changing_anything() {
    let reaper = reaper!();
    eq(&reaper);
    let error = reaper.call_err(
        "set_eq_band",
        json!({"track": 0, "fx": 0, "band": 5, "gain_db": 1.0}),
    );
    assert!(error.contains("band"), "{error}");
    let error = reaper.call_err(
        "set_eq_band",
        json!({"track": 0, "fx": 0, "band": 1, "type": "tilt"}),
    );
    assert!(error.contains("type"), "{error}");
    // The frequency is beyond the plugin's range: the type is not changed either.
    reaper.call_err(
        "set_eq_band",
        json!({"track": 0, "fx": 0, "band": 1, "type": "notch", "frequency": 90000.0}),
    );
    let bands = reaper.ok("get_eq_bands", json!({"track": 0, "fx": 0}));
    assert_eq!(bands["bands"][1]["type"], "band");
    let error = reaper.call_err("set_eq_band", json!({"track": 0, "fx": 0, "band": 1}));
    assert!(error.contains("nothing"), "{error}");
}

#[test]
fn get_eq_bands_refuses_an_fx_that_is_not_reaeq() {
    let reaper = reaper!();
    compressor(&reaper);
    let error = reaper.call_err("get_eq_bands", json!({"track": 0, "fx": 0}));
    assert!(error.contains("not a ReaEQ"), "{error}");
}

#[test]
fn a_display_value_is_found_when_one_end_shows_no_number() {
    let reaper = reaper!();
    reaper.tracks(&["master bus"]);
    // Like LoudMax: below a tenth of the range nothing is formatted for a value.
    reaper.ok("add_fx", json!({"track": 0, "name": "LoudMax"}));
    let param = reaper.ok(
        "set_fx_params",
        json!({"track": 0, "fx": 0, "params": [{"param": "Thresh", "display_value": -7.0}]}),
    );
    assert!(param.to_string().contains("-7.0 dB"), "{param}");
    // Output formats no value but its current one: it is set, read back and solved.
    let param = reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "Output", "display_value": -1.4}),
    );
    assert_eq!(param["formatted"], "-1.4 dB", "{param}");
    let error = reaper.call_err(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": "Output", "display_value": -99.0}),
    );
    assert!(error.contains("outside the parameter range"), "{error}");
    let params = reaper.ok("list_fx_params", json!({"track": 0, "fx": 0}));
    assert!(
        params.to_string().contains("-1.4 dB"),
        "a failed search moved the parameter: {params}"
    );
}
