//! copy_tracks between project tabs (#240).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

/// Tab 0: a folder DRUMS with KICK and SNARE, then VERB and BASS. KICK has an FX, a volume envelope
/// and an item, and sends to SNARE and to VERB; BASS sends to DRUMS. Tab 1 is new and empty.
fn two_tabs(reaper: &FakeReaper) {
    reaper.tracks(&["DRUMS", "KICK", "SNARE", "VERB", "BASS"]);
    reaper.ok("set_track_folder_depth", json!({"index": 0, "depth": 1}));
    reaper.ok("set_track_folder_depth", json!({"index": 2, "depth": -1}));
    reaper.ok(
        "set_track",
        json!({"track": 1, "volume_db": -6.0, "pan": -0.25}),
    );
    reaper.ok("add_fx", json!({"track": 1, "name": "ReaEQ"}));
    reaper.ok(
        "set_envelope_points",
        json!({"track": 1, "envelope": "Volume", "points": [{"time": 1.0, "value_db": -3.0}]}),
    );
    let path = reaper.dir.join("kick.wav");
    std::fs::write(&path, b"x").unwrap();
    reaper.ok(
        "insert_media",
        json!({"track": 1, "path": path.to_str().unwrap(), "position": 2.0}),
    );
    reaper.ok(
        "create_send",
        json!({"source": 1, "destination": 2, "volume_db": -12.0}),
    );
    reaper.ok("create_send", json!({"source": 1, "destination": 3}));
    reaper.ok("create_send", json!({"source": 4, "destination": 0}));
    reaper.ok("new_project_tab", json!({}));
    reaper.ok("create_track", json!({"name": "Existing"}));
    reaper.ok("switch_project", json!({"index": 0}));
}

fn snapshot(reaper: &FakeReaper, tab: i32) -> Vec<Value> {
    reaper.ok("switch_project", json!({ "index": tab }));
    let tracks = reaper.ok("project_snapshot", json!({}))["tracks"]
        .as_array()
        .unwrap()
        .clone();
    reaper.ok("switch_project", json!({"index": 0}));
    tracks
}

/// A snapshot entry without the fields that depend on where the track is.
fn portable(mut track: Value) -> Value {
    let map = track.as_object_mut().unwrap();
    map.remove("index");
    map.remove("parent");
    track
}

fn copy(reaper: &FakeReaper, tracks: Value) -> Value {
    reaper.ok(
        "copy_tracks",
        json!({"source_project": 0, "dest_project": 1, "tracks": tracks}),
    )
}

#[test]
fn a_folder_is_copied_with_its_children_and_the_sends_between_them() {
    let reaper = reaper!();
    two_tabs(&reaper);
    let before = snapshot(&reaper, 0);
    let result = copy(&reaper, json!([0]));
    assert_eq!(result["copied"].as_array().unwrap().len(), 3);
    assert_eq!(result["copied"][1]["dest_track"], 2);
    assert_eq!(snapshot(&reaper, 0), before, "the source tab changed");

    let after = snapshot(&reaper, 1);
    assert_eq!(after.len(), 4);
    let names: Vec<_> = after.iter().map(|t| t["name"].clone()).collect();
    assert_eq!(names, ["Existing", "DRUMS", "KICK", "SNARE"]);
    for (source, copied) in [(0, 1), (2, 3)] {
        assert_eq!(
            portable(after[copied].clone()),
            portable(before[source].clone())
        );
    }
    // KICK keeps everything but the send to VERB, which was not copied.
    let mut kick = portable(before[1].clone());
    kick["sends"].as_array_mut().unwrap().truncate(1);
    assert_eq!(portable(after[2].clone()), kick);
    assert_eq!(after[2]["sends"][0]["to"], "SNARE");
    assert_eq!(after[3]["sends"], json!([]));
    assert_eq!(
        result["skipped_sends"],
        json!([{"from": "KICK", "to": "VERB"}, {"from": "BASS", "to": "DRUMS"}])
    );

    reaper.ok("switch_project", json!({"index": 1}));
    let listed = reaper.ok("list_track_envelopes", json!({"track": 2}));
    assert_eq!(listed["envelopes"][0]["points"], 1);
    let items = reaper.items(json!({"track": 2}));
    assert_eq!(items.as_array().unwrap().len(), 1);
    assert_eq!(items[0]["position"], 2.0);
}

#[test]
fn a_child_copied_alone_does_not_close_a_folder() {
    let reaper = reaper!();
    two_tabs(&reaper);
    copy(&reaper, json!([2, 3]));
    let after = snapshot(&reaper, 1);
    assert_eq!(after[1]["name"], "SNARE");
    assert_eq!(after[1]["folder_depth"], 0);
    assert_eq!(after[2]["folder_depth"], 0);
}

#[test]
fn a_track_is_not_put_into_an_open_folder_of_the_destination() {
    let reaper = reaper!();
    two_tabs(&reaper);
    reaper.ok("switch_project", json!({"index": 1}));
    reaper.ok("set_track_folder_depth", json!({"index": 0, "depth": 1}));
    reaper.ok("switch_project", json!({"index": 0}));
    copy(&reaper, json!([4]));
    assert_eq!(snapshot(&reaper, 1)[0]["folder_depth"], 0);
}

#[test]
fn bad_arguments_change_nothing() {
    let reaper = reaper!();
    two_tabs(&reaper);
    for (args, message) in [
        (
            json!({"source_project": 0, "dest_project": 1, "tracks": []}),
            "non-empty",
        ),
        (
            json!({"source_project": 0, "dest_project": 1, "tracks": [9]}),
            "out of range",
        ),
        (
            json!({"source_project": 0, "dest_project": 5, "tracks": [0]}),
            "out of range",
        ),
    ] {
        let error = reaper.call_err("copy_tracks", args);
        assert!(error.contains(message), "{error}");
    }
    assert_eq!(snapshot(&reaper, 1).len(), 1);
}

#[test]
fn the_tempo_map_is_copied_when_asked() {
    let reaper = reaper!();
    two_tabs(&reaper);
    reaper.ok(
        "set_tempo_map",
        json!({"markers": [{"quarter_notes": 0.0, "bpm": 90.0}]}),
    );
    reaper.ok(
        "copy_tracks",
        json!({"source_project": 0, "dest_project": 1, "tracks": [4], "copy_tempo_map": true}),
    );
    reaper.ok("switch_project", json!({"index": 1}));
    let map = reaper.ok("get_tempo_map", json!({}));
    assert!(map.to_string().contains("90"), "{map}");
}

#[test]
fn what_cannot_be_copied_is_named_in_the_warnings() {
    let reaper = reaper!();
    two_tabs(&reaper);
    reaper.ok(
        "insert_automation_item",
        json!({"track": 1, "envelope": "Volume", "position": 0.0, "length": 1.0}),
    );
    let result = copy(&reaper, json!([1]));
    assert_eq!(
        result["warnings"],
        json!(["KICK has automation items, which are not copied"])
    );
}

#[test]
fn track_groups_are_left_behind_and_named() {
    let reaper = reaper!();
    two_tabs(&reaper);
    for group in [1, 40] {
        reaper.ok(
            "set_track_group",
            json!({"track": 4, "group": group, "params": ["volume"], "role": "follow"}),
        );
    }
    reaper.ok("switch_project", json!({"index": 1}));
    reaper.ok(
        "set_track_group",
        json!({"track": 0, "group": 1, "params": ["volume"], "role": "lead"}),
    );
    let destination = reaper.ok("get_track_groups", json!({"track": 0}));
    reaper.ok("switch_project", json!({"index": 0}));

    let result = copy(&reaper, json!([4]));
    assert_eq!(
        result["warnings"],
        json!(["BASS was in track groups, which are not copied"])
    );
    reaper.ok("switch_project", json!({"index": 1}));
    let copied = reaper.ok("get_track_groups", json!({"track": 1}));
    assert_eq!(copied["groups"], json!([]));
    assert_eq!(
        reaper.ok("get_track_groups", json!({"track": 0})),
        destination
    );
}

#[test]
fn freeze_data_and_receive_envelopes_are_left_behind_and_named() {
    let reaper = reaper!();
    two_tabs(&reaper);
    reaper.ok("create_track", json!({"name": "Frozen"}));
    reaper.ok("create_send", json!({"source": 4, "destination": 5}));
    let result = copy(&reaper, json!([4, 5]));
    assert_eq!(result["sends"], 1);
    assert_eq!(
        result["warnings"],
        json!([
            "Frozen is frozen: the copy has no freeze data and cannot be unfrozen",
            "Frozen has automation on a receive, which is not copied"
        ])
    );
}
