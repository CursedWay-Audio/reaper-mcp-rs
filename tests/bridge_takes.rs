//! Splits, fades, play rate and pitch, takes, stretch markers and take markers (#17).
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

/// One track with a 2.5 s item at `position`.
fn with_item(reaper: &FakeReaper, position: f64) {
    reaper.tracks(&["Gtr"]);
    let path = reaper.dir.join("clip.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": position}),
    );
}

#[test]
fn split_items_cuts_every_item_under_the_position() {
    let reaper = reaper!();
    with_item(&reaper, 1.0);
    let result = reaper.ok("split_items", json!({"tracks": [0], "seconds": 2.0}));
    assert_eq!(result["split"], 1);
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().unwrap().len(), 2);
    approx(&items[0]["position"], 1.0);
    approx(&items[0]["length"], 1.0);
    approx(&items[1]["position"], 2.0);
    approx(&items[1]["length"], 1.5);
    // The right part plays on from where the left part stopped in the source.
    approx(&items[1]["start_offset"], 1.0);
}

#[test]
fn split_items_takes_a_bar_and_skips_items_that_do_not_cross_it() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    // 120 BPM in 4/4: bar 2 is at 2 s, inside the item; bar 3 (4 s) is after it.
    let result = reaper.ok("split_items", json!({"tracks": [0], "bar": 3}));
    assert_eq!(result["split"], 0);
    let result = reaper.ok("split_items", json!({"tracks": [0], "bar": 2}));
    assert_eq!(result["split"], 1);
    assert_eq!(result["position_bbt"], "2.1.00");
}

#[test]
fn split_items_needs_a_position_and_tracks() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err("split_items", json!({"tracks": [0]}));
    assert!(error.ends_with("give bar (and beat) or seconds"), "{error}");
    let error = reaper.call_err("split_items", json!({"seconds": 1.0}));
    assert!(
        error.ends_with("tracks must be a non-empty list"),
        "{error}"
    );
}

#[test]
fn reverse_items_adds_an_active_reversed_take_and_keeps_the_original() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let path = reaper.dir.join("clip.wav");
    reaper.ok("create_track", json!({"name": "Other"}));
    reaper.ok(
        "insert_media",
        json!({"track": 1, "path": path.to_str().unwrap(), "position": 0.0}),
    );
    reaper.ok("select_items", json!({"items": [{"track": 1, "item": 0}]}));
    let reversed = reaper.ok("reverse_items", json!({"track": 0, "item": 0}));
    assert_eq!(reversed.as_array().unwrap().len(), 2);
    assert_eq!(reversed[0]["source"], path.to_str().unwrap());
    assert_eq!(reversed[0]["active"], false);
    assert!(reversed[1]["source"].as_str().unwrap().contains("reversed"));
    assert_eq!(reversed[1]["active"], true);
    assert_eq!(
        reaper
            .ok("list_takes", json!({"track": 1, "item": 0}))
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        reaper.ok("get_selection", json!({}))["items"],
        json!([{"track": 1, "item": 0}])
    );
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().unwrap().len(), 1);
    approx(&items[0]["position"], 0.0);
    approx(&items[0]["length"], 2.5);
}

#[test]
fn set_item_sets_fades_play_rate_and_pitch() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let item = reaper.ok(
        "set_item",
        json!({
            "track": 0, "item": 0,
            "fade_in": 0.1, "fade_out": 0.5, "fade_in_shape": "fast_start", "fade_out_shape": "slow_start_end",
            "play_rate": 2.0, "preserve_pitch": true, "pitch": -3.0
        }),
    );
    approx(&item["fade_in"], 0.1);
    approx(&item["fade_out"], 0.5);
    assert_eq!(item["fade_in_shape"], "fast_start");
    assert_eq!(item["fade_out_shape"], "slow_start_end");
    approx(&item["play_rate"], 2.0);
    assert_eq!(item["preserve_pitch"], true);
    approx(&item["pitch"], -3.0);
}

#[test]
fn set_item_rejects_an_unknown_fade_shape_and_a_zero_play_rate() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err(
        "set_item",
        json!({"track": 0, "item": 0, "fade_in_shape": "wobbly"}),
    );
    assert!(error.contains("fade_in_shape must be one of"), "{error}");
    let error = reaper.call_err("set_item", json!({"track": 0, "item": 0, "play_rate": 0}));
    assert!(error.ends_with("play_rate must be a number > 0"), "{error}");
}

#[test]
fn takes_are_listed_and_the_active_one_can_be_chosen() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let other = reaper.dir.join("other.wav");
    std::fs::write(&other, b"x").unwrap();
    reaper.ok(
        "add_take",
        json!({"track": 0, "item": 0, "path": other.to_str().unwrap()}),
    );
    let takes = reaper.ok("list_takes", json!({"track": 0, "item": 0}));
    assert_eq!(takes.as_array().unwrap().len(), 2);
    assert_eq!(takes[0]["name"], "clip.wav");
    assert_eq!(takes[0]["active"], true);
    assert_eq!(takes[1]["name"], "other.wav");

    let takes = reaper.ok("set_active_take", json!({"track": 0, "item": 0, "take": 1}));
    assert_eq!(takes[0]["active"], false);
    assert_eq!(takes[1]["active"], true);
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items[0]["take_name"], "other.wav");

    let error = reaper.call_err("set_active_take", json!({"track": 0, "item": 0, "take": 5}));
    assert!(error.ends_with("take index is out of range"), "{error}");
}

#[test]
fn stretch_markers_are_set_listed_and_cleared() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let markers = reaper.ok(
        "set_stretch_markers",
        json!({"track": 0, "item": 0, "markers": [
            {"position": 0.0}, {"position": 1.0, "source_position": 1.2}, {"position": 2.5}
        ]}),
    );
    assert_eq!(markers.as_array().unwrap().len(), 3);
    approx(&markers[1]["position"], 1.0);
    approx(&markers[1]["source_position"], 1.2);
    let listed = reaper.ok("list_stretch_markers", json!({"track": 0, "item": 0}));
    assert_eq!(listed, markers);
    let cleared = reaper.ok(
        "set_stretch_markers",
        json!({"track": 0, "item": 0, "markers": []}),
    );
    assert_eq!(cleared, json!([]));
}

#[test]
fn take_markers_are_set_with_names_and_colors() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let markers = reaper.ok(
        "set_take_markers",
        json!({"track": 0, "item": 0, "markers": [
            {"source_position": 0.5, "name": "Downbeat", "color": "#00ff00"},
            {"source_position": 1.5, "name": "Fill"}
        ]}),
    );
    assert_eq!(markers.as_array().unwrap().len(), 2);
    assert_eq!(markers[0]["name"], "Downbeat");
    approx(&markers[1]["source_position"], 1.5);
    assert_ne!(markers[0]["color"], 0);
    let listed = reaper.ok("list_take_markers", json!({"track": 0, "item": 0}));
    assert_eq!(listed, markers);
}
