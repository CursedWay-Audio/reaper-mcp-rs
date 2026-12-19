//! Media item tools through the real Lua bridge.
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

fn approx(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

/// A track "A" with one item at `position` whose source is a file in the fake's temp directory.
fn with_item(reaper: &FakeReaper, position: f64) -> String {
    let path = reaper.dir.join("clip.wav");
    std::fs::write(&path, b"not really audio").unwrap();
    let path = path.to_str().unwrap().to_string();
    reaper.tracks(&["A"]);
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path, "position": position}),
    );
    path
}

#[test]
fn insert_media_uses_the_length_of_the_source() {
    let reaper = reaper!();
    let path = with_item(&reaper, 1.5);
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().unwrap().len(), 1);
    approx(&items[0]["position"], 1.5);
    approx(&items[0]["length"], 2.5);
    assert_eq!(items[0]["source"], path);
    assert_eq!(items[0]["source_channels"], 2);
}

#[test]
fn insert_media_reports_midi_length_in_seconds() {
    let reaper = reaper!();
    let path = reaper.dir.join("song.mid");
    std::fs::write(&path, b"x").unwrap();
    reaper.tracks(&["A"]);
    // 498 quarter notes at the fake's 120 BPM last 249 s.
    let inserted = reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap(), "position": 10.0}),
    );
    approx(&inserted["length"], 249.0);
    approx(&inserted["length_qn"], 498.0);
    let items = reaper.ok("list_items", json!({"track": 0}));
    approx(&items[0]["length"], 249.0);
}

#[test]
fn insert_media_defaults_to_position_zero() {
    let reaper = reaper!();
    let path = reaper.dir.join("clip.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.tracks(&["A"]);
    let inserted = reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path.to_str().unwrap()}),
    );
    approx(&inserted["position"], 0.0);
}

#[test]
fn insert_media_rejects_a_file_that_does_not_exist() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err(
        "insert_media",
        json!({"track": 0, "path": "/no/such/file.wav"}),
    );
    assert!(
        error.contains("media file does not exist: /no/such/file.wav"),
        "{error}"
    );
}

#[test]
fn insert_media_rejects_an_empty_path() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("insert_media", json!({"track": 0, "path": ""}));
    assert!(error.contains("path must be a non-empty string"), "{error}");
}

#[test]
fn insert_media_rejects_a_track_out_of_range() {
    let reaper = reaper!();
    let error = reaper.call_err("insert_media", json!({"track": 0, "path": "/x.wav"}));
    assert!(error.contains("track index is out of range"), "{error}");
}

#[test]
fn list_items_is_empty_for_a_track_without_items() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().map_or(usize::MAX, Vec::len), 0);
}

#[test]
fn list_items_reports_the_position_as_bar_and_beat() {
    let reaper = reaper!();
    with_item(&reaper, 1.5);
    // 120 BPM in 4/4: 1.5 s is 3 beats, the fourth beat of the first bar.
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items[0]["position_bbt"], "1.4.00");
}

#[test]
fn list_items_reports_defaults_of_a_fresh_take() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let item = &reaper.ok("list_items", json!({"track": 0}))[0];
    approx(&item["volume_db"], 0.0);
    assert_eq!(item["mute"], false);
    assert_eq!(item["channel_mode"], "normal");
    assert_eq!(item["take_name"], "clip.wav");
}

#[test]
fn item_count_of_a_track_follows_inserted_items() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    with_item(&reaper, 5.0);
    assert_eq!(reaper.ok("get_track", json!({"track": 0}))["item_count"], 2);
}

#[test]
fn set_item_applies_volume_mute_position_and_length() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let item = reaper.ok(
        "set_item",
        json!({"track": 0, "item": 0, "volume_db": -6.0, "mute": true, "position": 4.0, "length": 1.25}),
    );
    approx(&item["volume_db"], -6.0);
    assert_eq!(item["mute"], true);
    approx(&item["position"], 4.0);
    approx(&item["length"], 1.25);
}

#[test]
fn list_items_reports_no_color_for_a_fresh_item() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let item = &reaper.ok("list_items", json!({"track": 0}))[0];
    assert!(item.get("color").is_none_or(Value::is_null), "{item}");
    assert!(item.get("take_color").is_none_or(Value::is_null), "{item}");
}

#[test]
fn set_item_colors_the_item_and_its_active_take() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let item = reaper.ok(
        "set_item",
        json!({"track": 0, "item": 0, "color": "#ff0000", "take_color": "00ff80"}),
    );
    assert_eq!(item["color"], "#ff0000");
    assert_eq!(item["take_color"], "#00ff80");
    let listed = &reaper.ok("list_items", json!({"track": 0}))[0];
    assert_eq!(listed["color"], "#ff0000");
}

#[test]
fn set_item_color_none_removes_the_custom_color() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    reaper.ok(
        "set_item",
        json!({"track": 0, "item": 0, "color": "#ff0000", "take_color": "#ff0000"}),
    );
    let item = reaper.ok(
        "set_item",
        json!({"track": 0, "item": 0, "color": "none", "take_color": "none"}),
    );
    assert!(item.get("color").is_none_or(Value::is_null), "{item}");
    assert!(item.get("take_color").is_none_or(Value::is_null), "{item}");
}

#[test]
fn set_item_rejects_a_malformed_color() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err("set_item", json!({"track": 0, "item": 0, "color": "red"}));
    assert!(
        error.contains("color must be a hex string like #ff0000, or none"),
        "{error}"
    );
}

#[test]
fn set_item_clamps_take_pan_to_the_valid_range() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let item = reaper.ok("set_item", json!({"track": 0, "item": 0, "take_pan": 5.0}));
    approx(&item["take_pan"], 1.0);
}

#[test]
fn set_item_sets_a_named_channel_mode() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let item = reaper.ok(
        "set_item",
        json!({"track": 0, "item": 0, "channel_mode": "mono_mix"}),
    );
    assert_eq!(item["channel_mode"], "mono_mix");
}

#[test]
fn set_item_rejects_an_unknown_channel_mode() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err(
        "set_item",
        json!({"track": 0, "item": 0, "channel_mode": "quad"}),
    );
    assert!(
        error.contains("channel_mode must be one of normal"),
        "{error}"
    );
}

#[test]
fn set_item_sets_the_start_offset_of_the_take() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let item = reaper.ok(
        "set_item",
        json!({"track": 0, "item": 0, "start_offset": 0.25}),
    );
    approx(&item["start_offset"], 0.25);
}

#[test]
fn set_item_rejects_a_negative_start_offset() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err(
        "set_item",
        json!({"track": 0, "item": 0, "start_offset": -1}),
    );
    assert!(
        error.contains("start_offset must be a number of seconds >= 0"),
        "{error}"
    );
}

#[test]
fn set_item_rejects_a_negative_position() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err("set_item", json!({"track": 0, "item": 0, "position": -0.5}));
    assert!(
        error.contains("position must be a number of seconds >= 0"),
        "{error}"
    );
}

#[test]
fn set_item_rejects_a_zero_length() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err("set_item", json!({"track": 0, "item": 0, "length": 0}));
    assert!(
        error.contains("length must be a number of seconds > 0"),
        "{error}"
    );
}

#[test]
fn set_item_rejects_an_item_index_out_of_range() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err("set_item", json!({"track": 0, "item": 1, "mute": true}));
    assert!(error.contains("no such item on this track: 1"), "{error}");
}

#[test]
fn set_item_rejects_a_source_file_that_does_not_exist() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err(
        "set_item",
        json!({"track": 0, "item": 0, "source": "/no/file.wav"}),
    );
    assert!(
        error.contains("source must be the path of an existing audio file"),
        "{error}"
    );
}

#[test]
fn set_item_swaps_the_source_and_takes_its_length() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let other = reaper.dir.join("other.wav");
    std::fs::write(&other, b"x").unwrap();
    reaper.ok("set_item", json!({"track": 0, "item": 0, "length": 0.5}));
    let item = reaper.ok(
        "set_item",
        json!({"track": 0, "item": 0, "source": other.to_str().unwrap()}),
    );
    assert_eq!(item["source"], other.to_str().unwrap());
    approx(&item["length"], 2.5);
}

#[test]
fn set_item_keeps_the_length_when_set_length_is_false() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let other = reaper.dir.join("other.wav");
    std::fs::write(&other, b"x").unwrap();
    reaper.ok("set_item", json!({"track": 0, "item": 0, "length": 0.5}));
    let item = reaper.ok(
        "set_item",
        json!({"track": 0, "item": 0, "source": other.to_str().unwrap(), "set_length": false}),
    );
    approx(&item["length"], 0.5);
}

#[test]
fn delete_item_removes_it_and_returns_what_was_deleted() {
    let reaper = reaper!();
    let path = with_item(&reaper, 3.0);
    let deleted = reaper.ok("delete_item", json!({"track": 0, "item": 0}));
    assert_eq!(deleted["item_count"], 0);
    assert_eq!(deleted["deleted"]["source"], path);
    approx(&deleted["deleted"]["position"], 3.0);
}

#[test]
fn delete_item_rejects_an_item_index_out_of_range() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err("delete_item", json!({"track": 0, "item": 1}));
    assert!(error.contains("item index is out of range"), "{error}");
}

#[test]
fn delete_item_rejects_a_fractional_item_index() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let error = reaper.call_err("delete_item", json!({"track": 0, "item": 0.5}));
    assert!(error.contains("item must be an integer >= 0"), "{error}");
}

#[test]
fn set_items_time_base_counts_only_items_that_actually_changed() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let first = reaper.ok("set_items_time_base", json!({"time_base": "beats"}));
    assert_eq!(first["items"], 1);
    assert_eq!(first["changed"], 1);
    let again = reaper.ok("set_items_time_base", json!({"time_base": "beats"}));
    assert_eq!(again["changed"], 0);
}

#[test]
fn set_items_time_base_defaults_to_time_which_is_the_fresh_state() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let result = reaper.ok("set_items_time_base", json!({}));
    assert_eq!(result["time_base"], "time");
    assert_eq!(result["changed"], 0);
}

#[test]
fn set_items_time_base_only_touches_the_listed_tracks() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    reaper.tracks(&["B"]);
    reaper.ok(
        "insert_media",
        json!({"track": 1, "path": reaper.dir.join("clip.wav").to_str().unwrap()}),
    );
    let result = reaper.ok(
        "set_items_time_base",
        json!({"time_base": "beats", "tracks": [1]}),
    );
    assert_eq!(result["items"], 1);
    assert_eq!(result["changed"], 1);
}

#[test]
fn set_items_time_base_rejects_an_unknown_base() {
    let reaper = reaper!();
    let error = reaper.call_err("set_items_time_base", json!({"time_base": "bars"}));
    assert!(
        error.contains("time_base must be one of time, beats, beats_position, default"),
        "{error}"
    );
}

#[test]
fn normalize_items_dry_run_reports_without_changing_the_gain() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    let report = reaper.ok(
        "normalize_items",
        json!({"target_db": 0.0, "dry_run": true}),
    );
    assert_eq!(report["dry_run"], true);
    assert_eq!(report["count"], 1);
    // The fake source peaks at 0.5, so reaching 0 dB needs +6.02 dB.
    approx(&report["items"][0]["after_db"], 20.0 * 2f64.log10());
    let item = &reaper.ok("list_items", json!({"track": 0}))[0];
    approx(&item["volume_db"], 0.0);
}

#[test]
fn normalize_items_sets_the_item_gain() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    reaper.ok("normalize_items", json!({"target_db": 0.0}));
    let item = &reaper.ok("list_items", json!({"track": 0}))[0];
    approx(&item["volume_db"], 20.0 * 2f64.log10());
}

#[test]
fn normalize_items_skips_excluded_tracks() {
    let reaper = reaper!();
    with_item(&reaper, 0.0);
    reaper.tracks(&["B"]);
    reaper.ok(
        "insert_media",
        json!({"track": 1, "path": reaper.dir.join("clip.wav").to_str().unwrap()}),
    );
    let report = reaper.ok(
        "normalize_items",
        json!({"target_db": -3.0, "exclude_tracks": [0]}),
    );
    assert_eq!(report["count"], 1);
    assert_eq!(report["items"][0]["track"], 1);
}

#[test]
fn normalize_items_rejects_a_positive_target() {
    let reaper = reaper!();
    let error = reaper.call_err("normalize_items", json!({"target_db": 3.0}));
    assert!(error.contains("target_db must be a number <= 0"), "{error}");
}

#[test]
fn normalize_items_rejects_an_unknown_mode() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "normalize_items",
        json!({"target_db": -1.0, "mode": "vibes"}),
    );
    assert!(
        error.contains("mode must be one of peak, true_peak, lufs_i"),
        "{error}"
    );
}
