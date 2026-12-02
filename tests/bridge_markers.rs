//! Editing and deleting single markers, and the tempo map with time signatures (#19).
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

fn with_markers(reaper: &FakeReaper) {
    reaper.ok(
        "add_markers",
        json!({"markers": [
            {"name": "Intro", "position_seconds": 0.0},
            {"name": "Verse", "position_seconds": 8.0},
            {"name": "Chorus", "position_seconds": 16.0, "end_seconds": 24.0}
        ]}),
    );
}

fn find<'a>(markers: &'a Value, name: &str) -> &'a Value {
    markers
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == name)
        .unwrap_or_else(|| panic!("no marker {name} in {markers}"))
}

#[test]
fn set_marker_renames_moves_and_colors_one_marker() {
    let reaper = reaper!();
    with_markers(&reaper);
    let verse = find(&reaper.ok("list_markers", json!({})), "Verse")["number"].clone();
    let markers = reaper.ok(
        "set_marker",
        json!({"number": verse, "name": "Verse 1", "position_seconds": 9.0, "color": "#0000ff"}),
    );
    let moved = find(&markers, "Verse 1");
    approx(&moved["position"], 9.0);
    assert_ne!(moved["color"], 0);
    // The others are untouched.
    approx(&find(&markers, "Intro")["position"], 0.0);
}

#[test]
fn set_marker_changes_a_region_end_and_keeps_unset_fields() {
    let reaper = reaper!();
    with_markers(&reaper);
    let chorus = find(&reaper.ok("list_markers", json!({})), "Chorus")["number"].clone();
    let markers = reaper.ok(
        "set_marker",
        json!({"number": chorus, "is_region": true, "end_seconds": 32.0}),
    );
    let region = find(&markers, "Chorus");
    approx(&region["position"], 16.0);
    approx(&region["region_end"], 32.0);
}

#[test]
fn set_marker_fails_for_an_unknown_number_or_a_bad_range() {
    let reaper = reaper!();
    with_markers(&reaper);
    let error = reaper.call_err("set_marker", json!({"number": 99, "name": "x"}));
    assert!(error.ends_with("no marker with number 99"), "{error}");
    let chorus = find(&reaper.ok("list_markers", json!({})), "Chorus")["number"].clone();
    let error = reaper.call_err(
        "set_marker",
        json!({"number": chorus, "is_region": true, "end_seconds": 10.0}),
    );
    assert!(
        error.ends_with("end_seconds must be greater than the position"),
        "{error}"
    );
}

#[test]
fn delete_marker_removes_only_that_marker() {
    let reaper = reaper!();
    with_markers(&reaper);
    let verse = find(&reaper.ok("list_markers", json!({})), "Verse")["number"].clone();
    let markers = reaper.ok("delete_marker", json!({"number": verse}));
    let names: Vec<_> = markers
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Intro", "Chorus"]);
    let error = reaper.call_err("delete_marker", json!({"number": verse}));
    assert!(
        error.ends_with(&format!("no marker with number {verse}")),
        "{error}"
    );
}

#[test]
fn get_tempo_map_lists_tempo_and_time_signature_changes() {
    let reaper = reaper!();
    reaper.ok(
        "set_tempo_map",
        json!({"markers": [
            {"quarter_notes": 0, "bpm": 120, "numerator": 4, "denominator": 4},
            {"quarter_notes": 16, "bpm": 90, "numerator": 6, "denominator": 8}
        ]}),
    );
    let map = reaper.ok("get_tempo_map", json!({}));
    let markers = map["markers"].as_array().unwrap();
    assert_eq!(markers.len(), 2);
    approx(&markers[1]["time_seconds"], 8.0);
    approx(&markers[1]["bpm"], 90.0);
    assert_eq!(markers[1]["numerator"], 6);
    assert_eq!(markers[1]["denominator"], 8);
}

#[test]
fn get_grid_reports_the_time_signature_at_a_position() {
    let reaper = reaper!();
    reaper.ok(
        "set_tempo_map",
        json!({"markers": [
            {"quarter_notes": 0, "bpm": 120, "numerator": 4, "denominator": 4},
            {"quarter_notes": 16, "bpm": 90, "numerator": 6, "denominator": 8}
        ]}),
    );
    let grid = reaper.ok("get_grid", json!({"seconds": 10.0}));
    assert_eq!(
        grid["time_signature"],
        json!({"numerator": 6, "denominator": 8})
    );
    approx(&grid["tempo_bpm"], 90.0);
    let grid = reaper.ok("get_grid", json!({}));
    assert_eq!(
        grid["time_signature"],
        json!({"numerator": 4, "denominator": 4})
    );
}

#[test]
fn go_to_marker_moves_the_edit_cursor_by_name_or_number() {
    let reaper = reaper!();
    with_markers(&reaper);
    let went = reaper.ok("go_to_marker", json!({"name": "Verse"}));
    approx(&went["cursor_seconds"], 8.0);
    assert_eq!(went["marker"]["name"], "Verse");
    approx(&reaper.ok("get_transport", json!({}))["edit_cursor"], 8.0);
    let markers = reaper.ok("list_markers", json!({}));
    let chorus = find(&markers, "Chorus");
    let went = reaper.ok(
        "go_to_marker",
        json!({"number": chorus["number"], "is_region": true}),
    );
    approx(&went["cursor_seconds"], 16.0);
    assert_eq!(went["marker"]["is_region"], true);
}

#[test]
fn go_to_marker_needs_a_known_marker() {
    let reaper = reaper!();
    with_markers(&reaper);
    let error = reaper.call_err("go_to_marker", json!({"name": "Bridge"}));
    assert!(error.contains("no marker named Bridge"), "{error}");
    let error = reaper.call_err("go_to_marker", json!({}));
    assert!(error.contains("number or name"), "{error}");
}

#[test]
fn get_markers_at_names_the_last_marker_and_the_current_region() {
    let reaper = reaper!();
    with_markers(&reaper);
    let at = reaper.ok("get_markers_at", json!({"seconds": 20.0}));
    approx(&at["seconds"], 20.0);
    assert_eq!(at["last_marker"]["name"], "Verse");
    assert_eq!(at["region"]["name"], "Chorus");
    let at = reaper.ok("get_markers_at", json!({"seconds": 4.0}));
    assert_eq!(at["last_marker"]["name"], "Intro");
    assert!(at["region"].is_null(), "{at}");
    // Without seconds: at the edit cursor.
    reaper.ok("go_to_marker", json!({"name": "Chorus"}));
    let at = reaper.ok("get_markers_at", json!({}));
    approx(&at["seconds"], 16.0);
    assert_eq!(at["region"]["name"], "Chorus");
}
