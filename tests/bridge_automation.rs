//! Take envelopes, automation items and deleting an envelope (#21).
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

/// Track 0 with a 2.5 s audio item at 1 s.
fn with_item(reaper: &FakeReaper) {
    reaper.tracks(&["Gtr"]);
    let path = reaper.dir.join("clip.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 1.0}),
    );
}

/// Track 0 with a volume envelope of two points.
fn with_volume_envelope(reaper: &FakeReaper) {
    reaper.tracks(&["Bus"]);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "points": [
            {"time": 0.0, "value_db": -6.0}, {"time": 4.0, "value_db": 0.0}
        ]}),
    );
}

#[test]
fn take_envelopes_are_created_written_and_listed() {
    let reaper = reaper!();
    with_item(&reaper);
    assert_eq!(
        reaper.ok("list_take_envelopes", json!({"track": 0, "item": 0})),
        json!([])
    );
    let result = reaper.ok(
        "set_take_envelope_points",
        json!({"track": 0, "item": 0, "envelope": "Volume", "points": [
            {"time": 0.0, "value_db": -12.0}, {"time": 1.0, "value_db": 0.0}
        ]}),
    );
    assert_eq!(result["points"], 2);
    reaper.ok(
        "set_take_envelope_points",
        json!({"track": 0, "item": 0, "envelope": "Pitch", "points": [{"time": 0.5, "value": 2.0}]}),
    );
    let envelopes = reaper.ok("list_take_envelopes", json!({"track": 0, "item": 0}));
    let names: Vec<_> = envelopes
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Volume", "Pitch"]);
    approx(&envelopes[0]["min"], -12.0);
    assert_eq!(envelopes[1]["points"], 1);
}

#[test]
fn set_take_envelope_points_rejects_an_unknown_envelope() {
    let reaper = reaper!();
    with_item(&reaper);
    let error = reaper.call_err(
        "set_take_envelope_points",
        json!({"track": 0, "item": 0, "envelope": "Width", "points": []}),
    );
    assert!(
        error.ends_with("envelope must be Volume, Pan, Mute or Pitch"),
        "{error}"
    );
}

#[test]
fn automation_items_are_inserted_changed_listed_and_deleted() {
    let reaper = reaper!();
    with_volume_envelope(&reaper);
    let items = reaper.ok(
        "insert_automation_item",
        json!({"track": 0, "envelope": "Volume", "position": 2.0, "length": 1.0}),
    );
    assert_eq!(items.as_array().unwrap().len(), 1);
    approx(&items[0]["position"], 2.0);
    approx(&items[0]["length"], 1.0);
    reaper.ok(
        "insert_automation_item",
        json!({"track": 0, "envelope": "Volume", "position": 5.0, "length": 2.0, "pool_id": items[0]["pool_id"]}),
    );
    let items = reaper.ok(
        "set_automation_item",
        json!({"track": 0, "envelope": "Volume", "index": 0, "length": 1.5, "loop": true, "amplitude": 0.5}),
    );
    approx(&items[0]["length"], 1.5);
    assert_eq!(items[0]["loop"], true);
    approx(&items[0]["amplitude"], 0.5);
    assert_eq!(items[1]["pool_id"], items[0]["pool_id"]);

    let items = reaper.ok(
        "delete_automation_item",
        json!({"track": 0, "envelope": "Volume", "index": 0}),
    );
    assert_eq!(items.as_array().unwrap().len(), 1);
    approx(&items[0]["position"], 5.0);
    let listed = reaper.ok(
        "list_automation_items",
        json!({"track": 0, "envelope": "Volume"}),
    );
    assert_eq!(listed, items);
}

#[test]
fn automation_item_tools_need_an_existing_envelope_and_index() {
    let reaper = reaper!();
    reaper.tracks(&["Bus"]);
    let error = reaper.call_err(
        "list_automation_items",
        json!({"track": 0, "envelope": "Volume"}),
    );
    assert!(
        error.ends_with("no such envelope on this track: Volume"),
        "{error}"
    );
    with_volume_envelope(&reaper);
    let error = reaper.call_err(
        "delete_automation_item",
        json!({"track": 0, "envelope": "Volume", "index": 3}),
    );
    assert!(
        error.ends_with("automation item index is out of range"),
        "{error}"
    );
}

#[test]
fn delete_envelope_removes_the_track_envelope() {
    let reaper = reaper!();
    with_volume_envelope(&reaper);
    let result = reaper.ok("delete_envelope", json!({"track": 0, "envelope": "Volume"}));
    assert_eq!(result["deleted"], "Volume");
    let envelopes = reaper.ok("list_track_envelopes", json!({"track": 0}));
    assert_eq!(envelopes["envelopes"], json!([]));
    let error = reaper.call_err("delete_envelope", json!({"track": 0, "envelope": "Volume"}));
    assert!(
        error.ends_with("no such envelope on this track: Volume"),
        "{error}"
    );
}

#[test]
fn a_new_volume_or_pan_envelope_keeps_the_fader_and_pan() {
    let reaper = reaper!();
    reaper.tracks(&["Bus"]);
    reaper.ok(
        "set_track",
        json!({"track": 0, "volume_db": -7.0, "pan": 0.3}),
    );
    for (envelope, point) in [
        ("Volume", json!({"time": 0.0, "value_db": -3.0})),
        ("Pan", json!({"time": 0.0, "value": -0.5})),
    ] {
        let result = reaper.ok(
            "set_envelope_points",
            json!({"track": 0, "envelope": envelope, "points": [point]}),
        );
        approx(&result["fader_db_before"], -7.0);
        approx(&result["fader_db_after"], -7.0);
        let track = &reaper.ok("list_tracks", json!({}))["tracks"][0];
        approx(&track["volume_db"], -7.0);
        approx(&track["pan"], 0.3);
    }
    let again = reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "points": [{"time": 1.0, "value_db": 0.0}]}),
    );
    assert_eq!(again, json!({"points": 1}));
}
