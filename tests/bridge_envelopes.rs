//! Reading envelope points and writing them back (#239).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

fn near(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

fn times(result: &Value) -> Vec<f64> {
    result["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["time"].as_f64().unwrap())
        .collect()
}

/// Track 0 with a volume envelope of five points at 0..4 s; the second is a bezier with tension.
fn with_volume(reaper: &FakeReaper) {
    reaper.tracks(&["Bus"]);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "points": [
            {"time": 0.0, "value_db": -6.0},
            {"time": 1.0, "value_db": -3.0, "shape": 5, "tension": -0.4},
            {"time": 2.0, "value_db": 0.0, "shape": 1},
            {"time": 3.0, "value_db": -150.0},
            {"time": 4.0, "value_db": 2.0}
        ]}),
    );
}

fn read(reaper: &FakeReaper, extra: Value) -> Value {
    let mut args = json!({"track": 0, "envelope": "Volume"});
    for (key, value) in extra.as_object().unwrap() {
        args[key] = value.clone();
    }
    reaper.ok("get_envelope_points", args)
}

#[test]
fn volume_points_are_read_in_db_with_shape_and_tension() {
    let reaper = reaper!();
    with_volume(&reaper);
    let result = read(&reaper, json!({}));
    assert_eq!(result["total"], 5);
    assert_eq!(result["unit"], "dB");
    assert_eq!(times(&result), [0.0, 1.0, 2.0, 3.0, 4.0]);
    let bezier = &result["points"][1];
    near(&bezier["value_db"], -3.0);
    assert_eq!(bezier["shape"], 5);
    near(&bezier["tension"], -0.4);
    near(&result["points"][3]["value_db"], -150.0);
    assert!(result.get("next_offset").is_none());
}

#[test]
fn the_result_written_back_leaves_the_envelope_the_same() {
    let reaper = reaper!();
    with_volume(&reaper);
    let before = read(&reaper, json!({}));
    reaper.ok("set_envelope_points", before.clone());
    assert_eq!(read(&reaper, json!({})), before);
}

#[test]
fn a_time_range_reads_and_replaces_only_that_part() {
    let reaper = reaper!();
    with_volume(&reaper);
    let part = read(&reaper, json!({"start": 1.0, "end": 3.0}));
    assert_eq!(times(&part), [1.0, 2.0, 3.0]);
    assert_eq!(part["total"], 3);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "start": 1.0, "end": 3.0,
            "points": [{"time": 2.5, "value_db": -9.0}]}),
    );
    assert_eq!(times(&read(&reaper, json!({}))), [0.0, 2.5, 4.0]);
}

#[test]
fn a_point_outside_the_replaced_range_is_refused_and_nothing_changes() {
    let reaper = reaper!();
    with_volume(&reaper);
    let error = reaper.call_err(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Volume", "start": 1.0, "end": 3.0,
            "points": [{"time": 3.5, "value_db": -9.0}]}),
    );
    assert!(error.contains("outside start..end"), "{error}");
    assert_eq!(read(&reaper, json!({}))["total"], 5);
}

#[test]
fn a_page_written_back_replaces_only_its_own_points() {
    let reaper = reaper!();
    with_volume(&reaper);
    let page = read(&reaper, json!({"limit": 2, "offset": 1}));
    assert_eq!(times(&page), [1.0, 2.0]);
    assert_eq!(page["total"], 5);
    assert_eq!(page["next_offset"], 3);
    let before = read(&reaper, json!({}));
    reaper.ok("set_envelope_points", page);
    assert_eq!(read(&reaper, json!({})), before);
    let error = reaper.call_err(
        "get_envelope_points",
        json!({"track": 0, "envelope": "Volume", "offset": 5}),
    );
    assert!(error.contains("offset is past"), "{error}");
}

#[test]
fn a_page_does_not_split_points_that_share_a_time() {
    let reaper = reaper!();
    reaper.tracks(&["Bus"]);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Pan", "points": [
            {"time": 0.0, "value": 0.0}, {"time": 1.0, "value": 0.5},
            {"time": 1.0, "value": -0.5}, {"time": 2.0, "value": 0.0}
        ]}),
    );
    let page = reaper.ok(
        "get_envelope_points",
        json!({"track": 0, "envelope": "Pan", "limit": 2}),
    );
    assert_eq!(times(&page), [0.0, 1.0, 1.0]);
    assert_eq!(page["next_offset"], 3);
}

#[test]
fn fx_parameter_envelopes_on_a_track_and_a_take_are_read_and_written_back() {
    let reaper = reaper!();
    reaper.tracks(&["Gtr"]);
    let path = reaper.dir.join("clip.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 0.0}),
    );
    for target in [json!({"track": 0}), json!({"track": 0, "item": 0})] {
        let mut fx = target.clone();
        fx["name"] = json!("ReaComp");
        reaper.ok("add_fx", fx);
        let mut write = target.clone();
        write["fx"] = json!(0);
        write["param"] = json!("Threshold");
        write["points"] = json!([{"time": 0.0, "value": 0.25, "shape": 5, "tension": 0.5},
            {"time": 2.0, "value": 0.75}]);
        reaper.ok("set_fx_envelope", write);
        let mut ask = target.clone();
        ask["fx"] = json!(0);
        ask["envelope"] = json!("Threshold");
        let read = reaper.ok("get_envelope_points", ask.clone());
        near(&read["points"][0]["value"], 0.25);
        near(&read["points"][0]["tension"], 0.5);
        reaper.ok("set_envelope_points", read.clone());
        assert_eq!(reaper.ok("get_envelope_points", ask), read);
    }
}

#[test]
fn a_take_envelope_is_read_and_written_back() {
    let reaper = reaper!();
    reaper.tracks(&["Gtr"]);
    let path = reaper.dir.join("clip.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 0.0}),
    );
    reaper.ok(
        "set_take_envelope_points",
        json!({"track": 0, "item": 0, "envelope": "Volume", "points": [
            {"time": 0.0, "value_db": -12.0, "shape": 5, "tension": 0.2}, {"time": 1.0, "value_db": 0.0}
        ]}),
    );
    let ask = json!({"track": 0, "item": 0, "envelope": "Volume"});
    let read = reaper.ok("get_envelope_points", ask.clone());
    near(&read["points"][0]["value_db"], -12.0);
    near(&read["points"][0]["tension"], 0.2);
    reaper.ok("set_envelope_points", read.clone());
    assert_eq!(reaper.ok("get_envelope_points", ask), read);
}

#[test]
fn reading_a_missing_envelope_fails_and_creates_nothing() {
    let reaper = reaper!();
    reaper.tracks(&["Bus"]);
    let error = reaper.call_err(
        "get_envelope_points",
        json!({"track": 0, "envelope": "Volume"}),
    );
    assert!(error.contains("no such envelope"), "{error}");
    let listed = reaper.ok("list_track_envelopes", json!({"track": 0}));
    assert!(!listed.to_string().contains("Volume"), "{listed}");
}

/// Times whose 14 digits on the wire round up, above the stored value.
fn long_time(n: u32) -> f64 {
    f64::from(n) * 15.0 / 174.0
}

fn with_long_times(reaper: &FakeReaper) {
    reaper.tracks(&["Bus"]);
    let points: Vec<Value> = [2, 4, 7, 9, 11]
        .iter()
        .map(|&n| json!({"time": long_time(n), "value": 0.5}))
        .collect();
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Pan", "points": points}),
    );
}

fn read_pan(reaper: &FakeReaper, extra: Value) -> Value {
    let mut args = json!({"track": 0, "envelope": "Pan"});
    for (key, value) in extra.as_object().unwrap() {
        args[key] = value.clone();
    }
    reaper.ok("get_envelope_points", args)
}

#[test]
fn a_later_page_with_long_times_written_back_duplicates_nothing() {
    let reaper = reaper!();
    with_long_times(&reaper);
    let page = read_pan(&reaper, json!({"limit": 2, "offset": 2}));
    reaper.ok("set_envelope_points", page);
    assert_eq!(read_pan(&reaper, json!({}))["total"], 5);
}

#[test]
fn a_range_starting_at_a_time_as_read_includes_and_replaces_that_point() {
    let reaper = reaper!();
    with_long_times(&reaper);
    let first = read_pan(&reaper, json!({}))["points"][1]["time"].clone();
    let part = read_pan(&reaper, json!({ "start": first }));
    assert_eq!(part["total"], 4);
    reaper.ok("set_envelope_points", part);
    assert_eq!(read_pan(&reaper, json!({}))["total"], 5);
}

#[test]
fn an_offset_inside_points_that_share_a_time_moves_back_to_the_first_of_them() {
    let reaper = reaper!();
    reaper.tracks(&["Bus"]);
    reaper.ok(
        "set_envelope_points",
        json!({"track": 0, "envelope": "Pan", "points": [
            {"time": 0.0, "value": 0.0}, {"time": 1.0, "value": 0.5},
            {"time": 1.0, "value": -0.5}, {"time": 2.0, "value": 0.0}
        ]}),
    );
    let page = read_pan(&reaper, json!({"offset": 2}));
    assert_eq!(page["offset"], 1);
    assert_eq!(times(&page), [1.0, 1.0, 2.0]);
    reaper.ok("set_envelope_points", page);
    assert_eq!(read_pan(&reaper, json!({}))["total"], 4);
}
