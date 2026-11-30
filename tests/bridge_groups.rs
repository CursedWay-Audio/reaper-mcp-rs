//! Track automation mode, global automation override, track groups and selection (#22).
#![cfg(unix)]

mod common;

use serde_json::json;

#[test]
fn set_track_sets_the_automation_mode() {
    let reaper = reaper!();
    reaper.tracks(&["Vox"]);
    assert_eq!(
        reaper.ok("get_track", json!({"track": 0}))["automation_mode"],
        "trim_read"
    );
    let track = reaper.ok("set_track", json!({"track": 0, "automation_mode": "latch"}));
    assert_eq!(track["automation_mode"], "latch");
    let error = reaper.call_err("set_track", json!({"track": 0, "automation_mode": "auto"}));
    assert!(error.contains("automation_mode must be one of"), "{error}");
}

#[test]
fn the_global_automation_override_is_set_and_cleared() {
    let reaper = reaper!();
    let result = reaper.ok("set_global_automation_override", json!({"mode": "bypass"}));
    assert_eq!(result["global_automation_override"], "bypass");
    let result = reaper.ok("set_global_automation_override", json!({"mode": "none"}));
    assert_eq!(result["global_automation_override"], "none");
}

#[test]
fn tracks_join_and_leave_groups_as_lead_or_follower() {
    let reaper = reaper!();
    reaper.tracks(&["Kick", "Snare"]);
    reaper.ok(
        "set_track_group",
        json!({"track": 0, "group": 1, "params": ["volume", "mute"], "role": "lead"}),
    );
    reaper.ok(
        "set_track_group",
        json!({"track": 1, "group": 1, "params": ["volume", "mute"], "role": "follow"}),
    );
    reaper.ok(
        "set_track_group",
        json!({"track": 1, "group": 40, "params": ["solo"]}),
    );
    let groups = reaper.ok("get_track_groups", json!({"track": 1}));
    assert_eq!(
        groups["groups"],
        json!([
            {"group": 1, "follow": ["mute", "volume"], "lead": []},
            {"group": 40, "follow": ["solo"], "lead": ["solo"]}
        ])
    );
    reaper.ok(
        "set_track_group",
        json!({"track": 1, "group": 1, "params": ["volume", "mute"], "member": false}),
    );
    let groups = reaper.ok("get_track_groups", json!({"track": 1}));
    assert_eq!(groups["groups"].as_array().unwrap().len(), 1);
}

#[test]
fn set_track_group_validates_its_arguments() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err(
        "set_track_group",
        json!({"track": 0, "group": 65, "params": ["volume"]}),
    );
    assert!(error.ends_with("group must be from 1 to 64"), "{error}");
    let error = reaper.call_err(
        "set_track_group",
        json!({"track": 0, "group": 1, "params": ["tempo"]}),
    );
    assert!(error.contains("params must be from"), "{error}");
}

#[test]
fn tracks_and_items_are_selected_and_read_back() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B", "C"]);
    let clip = reaper.dir.join("clip.wav");
    std::fs::write(&clip, b"x").unwrap();
    for track in [0, 2] {
        reaper.ok(
            "insert_media",
            json!({"track": track, "path": clip.to_str().unwrap(), "position": 0.0}),
        );
    }
    reaper.ok("select_tracks", json!({"tracks": [0, 2]}));
    reaper.ok("select_items", json!({"items": [{"track": 2, "item": 0}]}));
    let selection = reaper.ok("get_selection", json!({}));
    assert_eq!(selection["tracks"], json!([0, 2]));
    assert_eq!(selection["items"], json!([{"track": 2, "item": 0}]));

    reaper.ok("select_tracks", json!({"tracks": [1], "add": true}));
    reaper.ok("select_items", json!({"items": [{"track": 0, "item": 0}]}));
    let selection = reaper.ok("get_selection", json!({}));
    assert_eq!(selection["tracks"], json!([0, 1, 2]));
    assert_eq!(selection["items"], json!([{"track": 0, "item": 0}]));

    reaper.ok("select_tracks", json!({"tracks": []}));
    assert_eq!(reaper.ok("get_selection", json!({}))["tracks"], json!([]));
}
