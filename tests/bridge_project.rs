//! Project, tempo, marker and batch tools through the real Lua bridge.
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
fn list_plugins_installed_lists_what_reaper_has_with_filters() {
    let reaper = reaper!();
    let all = reaper.ok("list_plugins", json!({"scope": "installed"}));
    assert_eq!(all["count"], 4);
    let synth = &all["plugins"][0];
    assert_eq!(synth["plugin"], "ReaSynth");
    assert_eq!(synth["type"], "VST");
    assert_eq!(synth["vendor"], "Cockos");
    assert_eq!(synth["instrument"], true);
    let drums = reaper.ok(
        "list_plugins",
        json!({"scope": "installed", "filter": "reasyndr"}),
    );
    assert_eq!(drums["count"], 1);
    let effects = reaper.ok(
        "list_plugins",
        json!({"scope": "installed", "kind": "effect"}),
    );
    assert_eq!(effects["count"], 2);
    let instruments = reaper.ok(
        "list_plugins",
        json!({"scope": "installed", "kind": "instrument"}),
    );
    assert_eq!(instruments["count"], 2);
}

#[test]
fn list_plugins_rejects_a_kind_without_installed_scope() {
    let reaper = reaper!();
    assert!(reaper
        .call_err("list_plugins", json!({"kind": "effect"}))
        .contains("scope installed"));
}

#[test]
fn get_project_info_reports_name_path_and_defaults() {
    let reaper = reaper!();
    let info = reaper.ok("get_project_info", json!({}));
    assert_eq!(info["project_name"], "fake-project.rpp");
    assert_eq!(info["path"], "/fake/project.rpp");
    assert_eq!(info["track_count"], 0);
    assert_eq!(info["tempo_bpm"], 120);
    assert_eq!(
        info["time_signature"],
        json!({"numerator": 4, "denominator": 4})
    );
    assert_eq!(info["reaper_version"], "7.0/fake");
}

#[test]
fn get_project_info_counts_tracks_and_the_end_of_the_last_item() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B"]);
    let clip = reaper.dir.join("clip.wav");
    std::fs::write(&clip, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 1, "path": clip.to_str().unwrap(), "position": 10.0}),
    );
    let info = reaper.ok("get_project_info", json!({}));
    assert_eq!(info["track_count"], 2);
    approx(&info["length_seconds"], 12.5);
}

#[test]
fn a_parameter_change_marks_the_project_dirty_explicitly() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    assert_eq!(reaper.ok("get_project_info", json!({}))["dirty"], false);
    reaper.ok("set_track", json!({"track": 0, "mute": true}));
    assert_eq!(reaper.ok("get_project_info", json!({}))["dirty"], true);
}

#[test]
fn set_project_sample_rate_stores_the_rate() {
    let reaper = reaper!();
    let result = reaper.ok("set_project_sample_rate", json!({"sample_rate": 96000}));
    assert_eq!(result["sample_rate"], 96000);
    assert_eq!(
        reaper.ok("get_project_info", json!({}))["sample_rate"],
        96000
    );
}

#[test]
fn set_project_sample_rate_rejects_rates_outside_the_range() {
    let reaper = reaper!();
    for rate in [
        json!(7999),
        json!(768001),
        json!(44100.5),
        json!("48000"),
        Value::Null,
    ] {
        let error = reaper.call_err("set_project_sample_rate", json!({"sample_rate": rate}));
        assert!(
            error.contains("sample_rate must be a whole number of Hz between 8000 and 768000"),
            "{rate}: {error}"
        );
    }
}

#[test]
fn set_project_sample_rate_accepts_the_limits() {
    let reaper = reaper!();
    assert_eq!(
        reaper.ok("set_project_sample_rate", json!({"sample_rate": 8000}))["sample_rate"],
        8000
    );
    assert_eq!(
        reaper.ok("set_project_sample_rate", json!({"sample_rate": 768000}))["sample_rate"],
        768000
    );
}

#[test]
fn set_tempo_map_places_markers_in_seconds_from_the_quarter_notes() {
    let reaper = reaper!();
    let map = reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 120}, {"quarter_notes": 4, "bpm": 60}]}),
    );
    assert_eq!(map["marker_count"], 2);
    approx(&map["markers"][0]["time_seconds"], 0.0);
    // Four quarter notes at 120 BPM take two seconds.
    approx(&map["markers"][1]["time_seconds"], 2.0);
    assert_eq!(map["markers"][1]["bpm"], 60);
}

#[test]
fn set_tempo_map_passes_the_time_signature_through() {
    let reaper = reaper!();
    let map = reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 90, "numerator": 3, "denominator": 4}]}),
    );
    assert_eq!(map["markers"][0]["numerator"], 3);
    assert_eq!(map["markers"][0]["denominator"], 4);
    assert_eq!(
        reaper.ok("get_project_info", json!({}))["time_signature"],
        json!({"numerator": 3, "denominator": 4})
    );
}

#[test]
fn set_tempo_map_replaces_the_existing_markers_by_default() {
    let reaper = reaper!();
    reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 100}]}),
    );
    let map = reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 140}]}),
    );
    assert_eq!(map["marker_count"], 1);
    assert_eq!(map["markers"][0]["bpm"], 140);
}

#[test]
fn set_tempo_map_keeps_the_existing_markers_when_clear_is_false() {
    let reaper = reaper!();
    reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 100}]}),
    );
    let map = reaper.ok(
        "set_tempo_map",
        json!({"clear": false, "markers": [{"quarter_notes": 0, "bpm": 140}]}),
    );
    assert_eq!(map["marker_count"], 2);
}

#[test]
fn set_tempo_map_rejects_an_empty_list() {
    let reaper = reaper!();
    let error = reaper.call_err("set_tempo_map", json!({"markers": []}));
    assert!(
        error.contains("markers must be a non-empty list"),
        "{error}"
    );
}

#[test]
fn set_tempo_map_requires_the_first_marker_at_quarter_note_zero() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 4, "bpm": 120}]}),
    );
    assert!(
        error.contains("the first marker must be at quarter note 0"),
        "{error}"
    );
}

#[test]
fn set_tempo_map_rejects_a_tempo_outside_10_to_960() {
    let reaper = reaper!();
    for bpm in [9.9, 961.0] {
        let error = reaper.call_err(
            "set_tempo_map",
            json!({"markers": [{"quarter_notes": 0, "bpm": bpm}]}),
        );
        assert!(
            error.contains("marker 1: bpm must be a number between 10 and 960"),
            "{bpm}: {error}"
        );
    }
}

#[test]
fn set_tempo_map_rejects_markers_that_do_not_increase() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 120}, {"quarter_notes": 0, "bpm": 130}]}),
    );
    assert!(
        error.contains("markers must be in increasing quarter_notes order"),
        "{error}"
    );
}

#[test]
fn set_tempo_map_rejects_a_negative_quarter_note() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": -1, "bpm": 120}]}),
    );
    assert!(
        error.contains("marker 1: quarter_notes must be a number >= 0"),
        "{error}"
    );
}

#[test]
fn set_tempo_map_leaves_the_project_alone_when_a_later_marker_is_invalid() {
    let reaper = reaper!();
    reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 100}]}),
    );
    reaper.call_err(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 140}, {"quarter_notes": 4, "bpm": 5}]}),
    );
    assert_eq!(reaper.ok("get_project_info", json!({}))["tempo_bpm"], 100);
}

#[test]
fn get_grid_reports_tempo_bar_length_and_grid_step() {
    let reaper = reaper!();
    let grid = reaper.ok("get_grid", json!({}));
    approx(&grid["grid_division"], 0.25);
    approx(&grid["grid_quarter_notes"], 1.0);
    assert_eq!(grid["tempo_bpm"], 120);
    // One 4/4 bar at 120 BPM.
    approx(&grid["bar_seconds"], 2.0);
    assert_eq!(grid["project_length_bbt"], "1.1.00");
}

#[test]
fn get_grid_follows_the_tempo_map() {
    let reaper = reaper!();
    reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0, "bpm": 60}]}),
    );
    approx(&reaper.ok("get_grid", json!({}))["bar_seconds"], 4.0);
}

// Markers ----------------------------------------------------------------------------------------

#[test]
fn list_markers_is_empty_in_a_new_project() {
    let reaper = reaper!();
    assert_eq!(
        reaper
            .ok("list_markers", json!({}))
            .as_array()
            .map_or(usize::MAX, Vec::len),
        0
    );
}

#[test]
fn add_markers_without_end_seconds_makes_a_marker_not_a_region() {
    let reaper = reaper!();
    reaper.ok(
        "add_markers",
        json!({"markers": [{"name": "Verse", "position_seconds": 12.0}]}),
    );
    let marker = &reaper.ok("list_markers", json!({}))[0];
    assert_eq!(marker["is_region"], false);
    assert_eq!(marker["name"], "Verse");
    approx(&marker["position"], 12.0);
    assert_eq!(marker["color"], 0);
}

#[test]
fn add_markers_keeps_existing_markers_unless_clear_is_true() {
    let reaper = reaper!();
    reaper.ok(
        "add_markers",
        json!({"markers": [{"name": "A", "position_seconds": 1.0}]}),
    );
    let added = reaper.ok(
        "add_markers",
        json!({"markers": [{"name": "B", "position_seconds": 2.0}]}),
    );
    assert_eq!(added["added"], 1);
    assert_eq!(added["total"], 2);
}

#[test]
fn add_markers_accepts_a_color_without_a_hash() {
    let reaper = reaper!();
    reaper.ok(
        "add_markers",
        json!({"markers": [{"name": "A", "position_seconds": 1.0, "color": "00ff00"}]}),
    );
    let marker = &reaper.ok("list_markers", json!({}))[0];
    assert_eq!(marker["color"], (0x00ff << 8) | 0x0100_0000);
}

#[test]
fn add_markers_rejects_a_three_digit_color() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "add_markers",
        json!({"markers": [{"name": "A", "position_seconds": 1.0, "color": "#f80"}]}),
    );
    assert!(
        error.contains("color must be a hex string like #ff8800"),
        "{error}"
    );
}

#[test]
fn add_markers_rejects_a_negative_position() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "add_markers",
        json!({"markers": [{"name": "A", "position_seconds": -1.0}]}),
    );
    assert!(
        error.contains("marker 1: position_seconds must be a number >= 0"),
        "{error}"
    );
}

#[test]
fn add_markers_rejects_a_region_that_ends_before_it_starts() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "add_markers",
        json!({"markers": [{"name": "A", "position_seconds": 5.0, "end_seconds": 5.0}]}),
    );
    assert!(
        error.contains("marker 1: end_seconds must be a number greater than position_seconds"),
        "{error}"
    );
}

#[test]
fn add_markers_rejects_a_name_that_is_not_a_string() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "add_markers",
        json!({"markers": [{"name": 1, "position_seconds": 0.0}]}),
    );
    assert!(error.contains("marker 1: name must be a string"), "{error}");
}

#[test]
fn add_markers_rejects_an_empty_list() {
    let reaper = reaper!();
    let error = reaper.call_err("add_markers", json!({"markers": []}));
    assert!(
        error.contains("markers must be a non-empty list"),
        "{error}"
    );
}

#[test]
fn add_markers_adds_nothing_when_a_later_marker_is_invalid() {
    let reaper = reaper!();
    reaper.call_err(
        "add_markers",
        json!({"markers": [{"name": "Good", "position_seconds": 1.0}, {"name": "Bad", "position_seconds": -2.0}]}),
    );
    assert_eq!(
        reaper
            .ok("list_markers", json!({}))
            .as_array()
            .map_or(usize::MAX, Vec::len),
        0
    );
}

// Batch ------------------------------------------------------------------------------------------

#[test]
fn batch_runs_every_call_and_returns_each_result() {
    let reaper = reaper!();
    let result = reaper.ok(
        "batch",
        json!({"calls": [
            {"tool": "create_track", "args": {"name": "A"}},
            {"tool": "create_track", "args": {"name": "B"}}]}),
    );
    assert_eq!(result["completed"], 2);
    assert_eq!(result["total"], 2);
    assert_eq!(result["results"][1]["ok"], true);
    assert_eq!(result["results"][1]["result"]["name"], "B");
}

#[test]
fn batch_stops_at_the_first_error_by_default() {
    let reaper = reaper!();
    let result = reaper.ok(
        "batch",
        json!({"calls": [
            {"tool": "create_track", "args": {"name": "A"}},
            {"tool": "rename_track", "args": {"index": 9, "name": "x"}},
            {"tool": "create_track", "args": {"name": "C"}}]}),
    );
    assert_eq!(result["completed"], 2);
    assert_eq!(result["total"], 3);
    assert_eq!(result["results"][1]["ok"], false);
    assert!(result["results"][1]["error"]
        .as_str()
        .unwrap()
        .contains("track index is out of range"));
    assert_eq!(
        reaper.ok("list_tracks", json!({}))["tracks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn batch_continues_after_an_error_when_asked_to() {
    let reaper = reaper!();
    let result = reaper.ok(
        "batch",
        json!({"continue_on_error": true, "calls": [
            {"tool": "rename_track", "args": {"index": 9, "name": "x"}},
            {"tool": "create_track", "args": {"name": "C"}}]}),
    );
    assert_eq!(result["completed"], 2);
    assert_eq!(result["results"][0]["ok"], false);
    assert_eq!(result["results"][1]["ok"], true);
}

#[test]
fn batch_reports_an_unknown_tool_by_name() {
    let reaper = reaper!();
    let result = reaper.ok("batch", json!({"calls": [{"tool": "no_such_tool"}]}));
    assert_eq!(result["results"][0]["ok"], false);
    assert_eq!(
        result["results"][0]["error"],
        "unknown tool in batch: no_such_tool"
    );
}

#[test]
fn batch_cannot_call_itself() {
    let reaper = reaper!();
    let result = reaper.ok(
        "batch",
        json!({"calls": [{"tool": "batch", "args": {"calls": []}}]}),
    );
    assert_eq!(
        result["results"][0]["error"],
        "unknown tool in batch: batch"
    );
}

#[test]
fn batch_rejects_an_empty_call_list() {
    let reaper = reaper!();
    let error = reaper.call_err("batch", json!({"calls": []}));
    assert!(error.contains("calls must be a non-empty list"), "{error}");
}

#[test]
fn batch_runs_a_call_without_args_with_empty_args() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let result = reaper.ok("batch", json!({"calls": [{"tool": "list_tracks"}]}));
    assert_eq!(result["results"][0]["result"]["tracks"][0]["name"], "A");
}

#[test]
fn save_project_in_place_reports_the_project_path() {
    let reaper = reaper!();
    let saved = reaper.ok("save_project", json!({}));
    assert_eq!(saved["path"], "/fake/project.rpp");
    assert_eq!(saved["project_path"], "/fake/project.rpp");
}

#[test]
fn save_project_to_a_path_reports_the_copy_it_wrote() {
    let reaper = reaper!();
    let copy = reaper.dir.join("copy.rpp");
    let copy = copy.to_str().unwrap();
    let saved = reaper.ok("save_project", json!({ "path": copy }));
    assert_eq!(saved["path"], copy);
    assert_eq!(saved["project_path"], "/fake/project.rpp");
}

#[test]
fn save_project_with_switch_makes_the_saved_file_the_open_project() {
    let reaper = reaper!();
    let target = reaper.dir.join("saved-as.rpp");
    let target = target.to_str().unwrap();
    let saved = reaper.ok("save_project", json!({ "path": target, "switch": true }));
    assert_eq!(saved["path"], target);
    assert_eq!(saved["project_path"], target);
    let info = reaper.ok("get_project_info", json!({}));
    assert_eq!(info["path"], target);
}

#[test]
fn save_project_switch_needs_a_path() {
    let reaper = reaper!();
    let error = reaper.call_err("save_project", json!({ "switch": true }));
    assert!(error.contains("needs a path"), "{error}");
}

#[test]
fn save_project_fails_when_the_copy_was_not_written() {
    let reaper = reaper!();
    let copy = reaper.dir.join("reaper-refuses.rpp");
    let copy = copy.to_str().unwrap();
    let error = reaper.call_err("save_project", json!({ "path": copy }));
    assert!(
        error.ends_with(&format!("REAPER did not write {copy}")),
        "{error}"
    );
}

#[test]
fn save_project_creates_the_missing_folder() {
    let reaper = reaper!();
    let copy = reaper.dir.join("scratch").join("agent").join("copy.rpp");
    let saved = reaper.ok("save_project", json!({ "path": copy.to_str().unwrap() }));
    assert_eq!(saved["path"], copy.to_str().unwrap());
    assert!(copy.is_file());
}

#[test]
fn save_project_refuses_a_path_it_cannot_write_before_asking_reaper() {
    let reaper = reaper!();
    let file = reaper.dir.join("not-a-folder");
    std::fs::write(&file, "keep").unwrap();
    let copy = file.join("copy.rpp");
    let error = reaper.call_err("save_project", json!({ "path": copy.to_str().unwrap() }));
    assert!(error.contains("cannot save to"), "{error}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep");
}

#[test]
fn get_project_info_reports_the_play_rate() {
    let reaper = reaper!();
    // A project can play faster or slower than its timeline; a render then lasts length / play_rate.
    let info = reaper.ok("get_project_info", json!({}));
    approx(&info["play_rate"], 1.0);
}

#[test]
fn batch_past_its_deadline_returns_the_done_results_and_an_error_for_the_rest() {
    let reaper = reaper!();
    let result = reaper.ok(
        "batch",
        json!({"deadline_seconds": 0, "calls": [
            {"tool": "create_track", "args": {"name": "A"}},
            {"tool": "create_track", "args": {"name": "B"}}]}),
    );
    // The first call always runs; the deadline is checked before each later one.
    assert_eq!(result["completed"], 1);
    assert_eq!(result["total"], 2);
    assert_eq!(result["deadline_exceeded"], true);
    let results = result["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["ok"], true);
    assert_eq!(results[1]["ok"], false);
    assert!(results[1]["error"].as_str().unwrap().contains("deadline"));
}
