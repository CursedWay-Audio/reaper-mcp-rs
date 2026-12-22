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
fn freeze_item_fx_renders_the_item_with_its_fx_to_a_new_active_take() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let path = reaper.dir.join("clip.wav");
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 10.0}),
    );
    reaper.ok("select_items", json!({"items": [{"track": 0, "item": 1}]}));
    let frozen = reaper.ok("freeze_item_fx", json!({"track": 0, "item": 0}));
    assert_eq!(frozen.as_array().unwrap().len(), 2);
    assert_eq!(frozen[0]["source"], path.to_str().unwrap());
    assert_eq!(frozen[0]["active"], false);
    assert!(frozen[1]["source"].as_str().unwrap().contains("fx"));
    assert_eq!(frozen[1]["active"], true);
    // Only the requested item was rendered; the selection is as it was.
    assert_eq!(
        reaper
            .ok("list_takes", json!({"track": 0, "item": 1}))
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        reaper.ok("get_selection", json!({}))["items"],
        json!([{"track": 0, "item": 1}])
    );
}

#[test]
fn glue_items_merges_the_chosen_items_into_one_and_keeps_other_selection() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let path = reaper.dir.join("clip.wav");
    for position in [4.0, 10.0] {
        reaper.ok(
            "insert_media",
            json!({"track": 0, "path": path.to_str().unwrap(), "position": position}),
        );
    }
    reaper.ok("select_items", json!({"items": [{"track": 0, "item": 2}]}));
    let glued = reaper.ok("glue_items", json!({"track": 0, "items": [1, 0]}));
    assert_eq!(glued["items_glued"], 2);
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().unwrap().len(), 2);
    let index = glued["item"].as_u64().unwrap() as usize;
    approx(&items[index]["position"], 0.0);
    approx(&items[index]["length"], 6.5);
    approx(&glued["position"], 0.0);
    approx(&glued["length"], 6.5);
    // The item that was selected before and not glued stays selected next to the glued one.
    let other = 1 - index;
    approx(&items[other]["position"], 10.0);
    let selection = reaper.ok("get_selection", json!({}))["items"].clone();
    assert!(selection
        .as_array()
        .unwrap()
        .contains(&json!({"track": 0, "item": other})));
    assert!(selection
        .as_array()
        .unwrap()
        .contains(&json!({"track": 0, "item": index})));
}

#[test]
fn glue_items_ignores_the_time_selection() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let path = reaper.dir.join("clip.wav");
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 4.0}),
    );
    reaper.ok(
        "set_time_selection",
        json!({"start_seconds": 1.0, "end_seconds": 3.0}),
    );
    let glued = reaper.ok("glue_items", json!({"track": 0, "items": [0, 1]}));
    assert_eq!(glued["items_glued"], 2);
    approx(&glued["position"], 0.0);
    approx(&glued["length"], 6.5);
}

#[test]
fn glue_items_restores_the_selection_when_the_action_fails() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let path = reaper.dir.join("clip.wav");
    for position in [4.0, 10.0] {
        reaper.ok(
            "insert_media",
            json!({"track": 0, "path": path.to_str().unwrap(), "position": position}),
        );
    }
    reaper.ok("select_items", json!({"items": [{"track": 0, "item": 2}]}));
    std::fs::write(reaper.dir.join("fail_glue"), "").unwrap();
    let error = reaper.call_err("glue_items", json!({"track": 0, "items": [0, 1]}));
    assert!(error.contains("more than one"), "{error}");
    assert_eq!(
        reaper.ok("get_selection", json!({}))["items"],
        json!([{"track": 0, "item": 2}])
    );
}

#[test]
fn glue_items_restores_the_selection_when_no_glued_item_appears() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let path = reaper.dir.join("clip.wav");
    for position in [4.0, 10.0] {
        reaper.ok(
            "insert_media",
            json!({"track": 0, "path": path.to_str().unwrap(), "position": position}),
        );
    }
    reaper.ok("select_items", json!({"items": [{"track": 0, "item": 0}]}));
    std::fs::write(reaper.dir.join("empty_glue"), "").unwrap();
    let error = reaper.call_err("glue_items", json!({"track": 0, "items": [0, 1]}));
    assert!(error.contains("did not create"), "{error}");
    assert_eq!(
        reaper.ok("get_selection", json!({}))["items"],
        json!([{"track": 0, "item": 0}])
    );
}

#[test]
fn glue_items_rejects_bad_arguments() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    for (args, message) in [
        (json!({"track": 0, "items": []}), "items"),
        (json!({"track": 0, "items": [3]}), "out of range"),
        (json!({"track": 0, "items": [-1]}), "items"),
    ] {
        let error = reaper.call_err("glue_items", args.clone());
        assert!(error.contains(message), "{args}: {error}");
    }
    assert_eq!(
        reaper
            .ok("list_items", json!({"track": 0}))
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

/// One item with two takes on track 0, plus a second item that stays selected.
fn with_two_takes(reaper: &FakeReaper) {
    with_item(reaper, 0.0);
    let other = reaper.dir.join("other.wav");
    std::fs::write(&other, b"x").unwrap();
    reaper.ok(
        "add_take",
        json!({"track": 0, "item": 0, "path": other.to_str().unwrap()}),
    );
    let path = reaper.dir.join("clip.wav");
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 10.0}),
    );
    reaper.ok("select_items", json!({"items": [{"track": 0, "item": 1}]}));
}

#[test]
fn explode_takes_in_order_makes_one_item_per_take_and_keeps_the_selection() {
    let reaper = reaper!();
    with_two_takes(&reaper);
    let result = reaper.ok(
        "explode_takes",
        json!({"track": 0, "item": 0, "mode": "in_order"}),
    );
    assert_eq!(result["mode"], "in_order");
    assert_eq!(result["takes"], 2);
    assert_eq!(result["tracks_added"], 0);
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().unwrap().len(), 3);
    // The exploded item is replaced, so the item that stayed selected moves up to index 0.
    assert_eq!(
        reaper.ok("get_selection", json!({}))["items"],
        json!([{"track": 0, "item": 0}])
    );
}

#[test]
fn explode_takes_across_tracks_adds_a_track_per_extra_take() {
    let reaper = reaper!();
    with_two_takes(&reaper);
    let result = reaper.ok(
        "explode_takes",
        json!({"track": 0, "item": 0, "mode": "tracks"}),
    );
    assert_eq!(result["tracks_added"], 1);
    assert_eq!(
        reaper
            .ok("list_tracks", json!({}))
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn explode_takes_to_lanes_restores_the_track_selection() {
    let reaper = reaper!();
    with_two_takes(&reaper);
    reaper.tracks(&["Bass"]);
    reaper.ok("select_tracks", json!({"tracks": [1]}));
    let result = reaper.ok(
        "explode_takes",
        json!({"track": 0, "item": 0, "mode": "lanes"}),
    );
    assert_eq!(result["takes"], 2);
    assert_eq!(reaper.ok("get_selection", json!({}))["tracks"], json!([1]));
}

#[test]
fn explode_takes_rejects_a_single_take_and_an_unknown_mode() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err(
        "explode_takes",
        json!({"track": 0, "item": 0, "mode": "in_order"}),
    );
    assert!(error.contains("fewer than two takes"), "{error}");
    let error = reaper.call_err(
        "explode_takes",
        json!({"track": 0, "item": 0, "mode": "sideways"}),
    );
    assert!(
        error.contains("sideways") || error.contains("mode"),
        "{error}"
    );
}

#[test]
fn crop_to_active_take_drops_the_other_takes_and_keeps_the_selection() {
    let reaper = reaper!();
    with_two_takes(&reaper);
    reaper.ok("set_active_take", json!({"track": 0, "item": 0, "take": 1}));
    let takes = reaper.ok("crop_to_active_take", json!({"track": 0, "item": 0}));
    assert_eq!(takes.as_array().unwrap().len(), 1);
    assert_eq!(takes[0]["name"], "other.wav");
    assert_eq!(takes[0]["active"], true);
    assert_eq!(
        reaper.ok("get_selection", json!({}))["items"],
        json!([{"track": 0, "item": 1}])
    );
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
fn an_empty_take_lane_is_listed_and_can_be_the_active_one() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let add = |name: &str, activate: bool| {
        let path = reaper.dir.join(name);
        std::fs::write(&path, b"x").unwrap();
        reaper.ok(
            "add_take",
            json!({"track": 0, "item": 0, "path": path.to_str().unwrap(), "activate": activate}),
        )
    };
    add("empty.lane", false);
    let takes = add("other.wav", false);
    assert_eq!(takes.as_array().unwrap().len(), 3);
    assert_eq!(takes[0]["active"], true);
    assert_eq!(
        takes[1],
        json!({"index": 1, "empty": true, "active": false})
    );
    assert_eq!(takes[2]["name"], "other.wav");

    add("empty.lane", true);
    let takes = reaper.ok("list_takes", json!({"track": 0, "item": 0}));
    let active: Vec<_> = takes
        .as_array()
        .unwrap()
        .iter()
        .map(|t| &t["active"])
        .collect();
    assert_eq!(active, [false, false, false, true]);
}

/// One item whose takes are: clip.wav, an empty lane, other.wav; the first is active.
fn with_an_empty_lane(reaper: &FakeReaper) {
    with_item(reaper, 0.0);
    for name in ["empty.lane", "other.wav"] {
        let path = reaper.dir.join(name);
        std::fs::write(&path, b"x").unwrap();
        reaper.ok(
            "add_take",
            json!({"track": 0, "item": 0, "path": path.to_str().unwrap()}),
        );
    }
}

fn active_lanes(takes: &Value) -> Vec<bool> {
    takes
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["active"].as_bool().unwrap())
        .collect()
}

#[test]
fn set_active_take_chooses_an_empty_lane_and_rejects_one_past_the_last() {
    let reaper = reaper!();
    with_an_empty_lane(&reaper);
    let takes = reaper.ok("set_active_take", json!({"track": 0, "item": 0, "take": 1}));
    assert_eq!(active_lanes(&takes), [false, true, false]);
    let takes = reaper.ok("set_active_take", json!({"track": 0, "item": 0, "take": 2}));
    assert_eq!(active_lanes(&takes), [false, false, true]);
    let error = reaper.call_err("set_active_take", json!({"track": 0, "item": 0, "take": 3}));
    assert!(error.ends_with("take index is out of range"), "{error}");
}

#[test]
fn add_take_keeps_an_active_empty_lane_unless_asked_to_activate() {
    let reaper = reaper!();
    with_an_empty_lane(&reaper);
    reaper.ok("set_active_take", json!({"track": 0, "item": 0, "take": 1}));
    let path = reaper.dir.join("third.wav");
    std::fs::write(&path, b"x").unwrap();
    let takes = reaper.ok(
        "add_take",
        json!({"track": 0, "item": 0, "path": path.to_str().unwrap(), "activate": false}),
    );
    assert_eq!(active_lanes(&takes), [false, true, false, false]);
    let takes = reaper.ok(
        "add_take",
        json!({"track": 0, "item": 0, "path": path.to_str().unwrap(), "activate": true}),
    );
    assert_eq!(active_lanes(&takes), [false, false, false, false, true]);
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
