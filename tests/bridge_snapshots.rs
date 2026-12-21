//! Mixer snapshots (#159): save, restore and compare the mixer state through the real Lua bridge.
#![cfg(unix)]

mod common;

use serde_json::json;

#[test]
fn restore_brings_back_fader_pan_mute_solo_phase_and_fx_enable() {
    let reaper = reaper!();
    reaper.tracks(&["Kick", "Snare"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok(
        "set_track",
        json!({"track": 0, "volume_db": -6.0, "pan": 0.25}),
    );
    let saved = reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    assert_eq!(saved["name"], "A");
    // Two tracks and the master.
    assert_eq!(saved["tracks"], 3);

    reaper.ok(
        "set_track",
        json!({"track": 0, "volume_db": 3.0, "pan": -1.0, "mute": true, "phase_inverted": true}),
    );
    reaper.ok(
        "set_track",
        json!({"track": 1, "solo": true, "fx_enabled": false}),
    );
    reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "fx": 0, "enabled": false}),
    );

    let restored = reaper.ok("restore_mixer_snapshot", json!({"name": "A"}));
    assert_eq!(restored["restored_tracks"], 3);
    assert_eq!(restored["missing_tracks"], json!([]));
    let kick = reaper.ok("get_track", json!({"track": 0}));
    assert!(
        (kick["volume_db"].as_f64().unwrap() + 6.0).abs() < 1e-6,
        "{kick}"
    );
    assert_eq!(kick["pan"], 0.25);
    assert_eq!(kick["mute"], false);
    assert_eq!(kick["phase_inverted"], false);
    let snare = reaper.ok("get_track", json!({"track": 1}));
    assert_eq!(snare["solo"], 0);
    assert_eq!(snare["fx_enabled"], true);
    assert_eq!(
        reaper.ok("list_fx", json!({"track": 0}))[0]["enabled"],
        true
    );
}

#[test]
fn restore_is_one_undo_step() {
    let reaper = reaper!();
    reaper.tracks(&["Kick"]);
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    reaper.ok("set_track", json!({"track": 0, "pan": 0.5}));
    reaper.ok("restore_mixer_snapshot", json!({"name": "A"}));
    // The fake keeps undo labels, not state: one step named after the snapshot.
    let history = reaper.ok("undo", json!({}));
    assert_eq!(history["undone"], json!(["MCP: restore mixer snapshot A"]));
}

#[test]
fn restore_follows_a_track_that_moved_and_reports_one_that_is_gone() {
    let reaper = reaper!();
    reaper.tracks(&["Kick", "Snare", "Hat"]);
    reaper.ok("set_track", json!({"track": 1, "pan": 0.5}));
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    reaper.ok("set_track", json!({"track": 1, "pan": -0.5}));
    reaper.ok("move_track", json!({"index": 1, "before_index": 0}));
    reaper.ok("delete_track", json!({"track": 2}));
    let restored = reaper.ok("restore_mixer_snapshot", json!({"name": "A"}));
    assert_eq!(restored["restored_tracks"], 3);
    assert_eq!(restored["missing_tracks"].as_array().unwrap().len(), 1);
    assert_eq!(restored["missing_tracks"][0]["name"], "Hat");
    let snare = reaper.ok("get_track", json!({"track": 0}));
    assert_eq!(snare["name"], "Snare");
    assert_eq!(snare["pan"], 0.5);
}

#[test]
fn restore_skips_an_fx_that_is_not_the_same_plugin_at_that_place() {
    let reaper = reaper!();
    reaper.tracks(&["Kick"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "fx": 0, "enabled": false}),
    );
    reaper.ok("remove_fx", json!({"track": 0, "fx": 0}));
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaEQ"}));
    let restored = reaper.ok("restore_mixer_snapshot", json!({"name": "A"}));
    assert_eq!(restored["skipped_fx"].as_array().unwrap().len(), 1);
    assert_eq!(restored["skipped_fx"][0]["track"], "Kick");
}

#[test]
fn diff_lists_what_changed_against_the_current_mixer_or_another_snapshot() {
    let reaper = reaper!();
    reaper.tracks(&["Kick", "Snare"]);
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    let same = reaper.ok("diff_mixer_snapshots", json!({"a": "A"}));
    assert_eq!(same["changes"], json!([]));

    reaper.ok(
        "set_track",
        json!({"track": 0, "volume_db": -3.0, "mute": true}),
    );
    reaper.ok("save_mixer_snapshot", json!({"name": "B"}));
    reaper.ok("set_track", json!({"track": 1, "pan": 1.0}));

    let now = reaper.ok("diff_mixer_snapshots", json!({"a": "A"}));
    let changes = now["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 3, "{now}");
    let fields: Vec<_> = changes
        .iter()
        .map(|c| c["field"].as_str().unwrap())
        .collect();
    assert!(fields.contains(&"volume_db") && fields.contains(&"mute") && fields.contains(&"pan"));

    let ab = reaper.ok("diff_mixer_snapshots", json!({"a": "A", "b": "B"}));
    assert_eq!(ab["changes"].as_array().unwrap().len(), 2, "{ab}");
    let mute = ab["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["field"] == "mute")
        .unwrap();
    assert_eq!(mute["track"], "Kick");
    assert_eq!(mute["from"], false);
    assert_eq!(mute["to"], true);
}

#[test]
fn diff_reports_an_fx_bypassed_and_tracks_added_or_removed() {
    let reaper = reaper!();
    reaper.tracks(&["Kick"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    reaper.ok(
        "set_fx_enabled",
        json!({"track": 0, "fx": 0, "enabled": false}),
    );
    reaper.ok("create_track", json!({"name": "New"}));
    let diff = reaper.ok("diff_mixer_snapshots", json!({"a": "A"}));
    let changes = diff["changes"].as_array().unwrap();
    assert!(
        changes
            .iter()
            .any(|c| c["field"] == "fx_enabled:ReaComp" && c["to"] == false),
        "{diff}"
    );
    assert_eq!(diff["added_tracks"].as_array().unwrap().len(), 1);
    assert_eq!(diff["removed_tracks"], json!([]));
}

#[test]
fn a_snapshot_is_saved_in_the_project_and_overwritten_by_name() {
    let reaper = reaper!();
    reaper.tracks(&["Kick"]);
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    reaper.ok("set_track", json!({"track": 0, "pan": 0.5}));
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    reaper.ok("set_track", json!({"track": 0, "pan": 0.0}));
    reaper.ok("restore_mixer_snapshot", json!({"name": "A"}));
    assert_eq!(reaper.ok("get_track", json!({"track": 0}))["pan"], 0.5);
    let ext = reaper.ok(
        "get_ext_state",
        json!({"section": "reaper-mcp-mixer-snapshots"}),
    );
    assert_eq!(ext["values"].as_object().unwrap().len(), 1);
}

#[test]
fn snapshots_are_listed_by_name_and_can_be_deleted() {
    let reaper = reaper!();
    reaper.tracks(&["Kick"]);
    reaper.ok("save_mixer_snapshot", json!({"name": "Zebra"}));
    reaper.ok("save_mixer_snapshot", json!({"name": "Alpha"}));
    let listed = reaper.ok("list_mixer_snapshots", json!({}));
    assert_eq!(listed["snapshots"], json!(["ALPHA", "ZEBRA"]));

    reaper.ok("save_project", json!({}));
    let deleted = reaper.ok("delete_mixer_snapshot", json!({"name": "Alpha"}));
    assert_eq!(deleted["name"], "Alpha");
    assert_eq!(reaper.ok("get_project_info", json!({}))["dirty"], true);
    assert_eq!(
        reaper.ok("list_mixer_snapshots", json!({}))["snapshots"],
        json!(["ZEBRA"])
    );
}

#[test]
fn deleting_an_unknown_or_invalid_snapshot_is_refused() {
    let reaper = reaper!();
    let error = reaper.call_err("delete_mixer_snapshot", json!({"name": "nope"}));
    assert!(error.contains("no mixer snapshot named nope"), "{error}");
    let error = reaper.call_err("delete_mixer_snapshot", json!({"name": " "}));
    assert!(error.contains("name must be"), "{error}");
}

#[test]
fn an_unknown_or_empty_name_is_refused() {
    let reaper = reaper!();
    reaper.tracks(&["Kick"]);
    let error = reaper.call_err("restore_mixer_snapshot", json!({"name": "nope"}));
    assert!(error.contains("no mixer snapshot named nope"), "{error}");
    let error = reaper.call_err("diff_mixer_snapshots", json!({"a": "nope"}));
    assert!(error.contains("no mixer snapshot named nope"), "{error}");
    let error = reaper.call_err("save_mixer_snapshot", json!({"name": " "}));
    assert!(error.contains("name must be"), "{error}");
}

fn routed(reaper: &common::FakeReaper) {
    reaper.tracks(&["Kick", "Verb", "Delay"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok(
        "create_send",
        json!({"source": 0, "destination": 1, "volume_db": -6.0, "pan": 0.5}),
    );
    reaper.ok(
        "create_hardware_output",
        json!({"track": 0, "output_channel": 1, "volume_db": -3.0}),
    );
    reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": 0, "value": 0.25}),
    );
}

fn change_routing(reaper: &common::FakeReaper) {
    reaper.ok(
        "set_fx_param",
        json!({"track": 0, "fx": 0, "param": 0, "value": 0.75}),
    );
    reaper.ok(
        "set_send",
        json!({"source": 0, "send_index": 0, "volume_db": 2.0, "mute": true}),
    );
    reaper.ok("create_send", json!({"source": 0, "destination": 2}));
    reaper.ok("remove_hardware_output", json!({"track": 0, "index": 0}));
    reaper.ok("set_track", json!({"track": 0, "master_send": false}));
}

#[test]
fn restore_brings_back_sends_hardware_outputs_main_send_and_fx_parameters() {
    let reaper = reaper!();
    routed(&reaper);
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    change_routing(&reaper);
    let restored = reaper.ok("restore_mixer_snapshot", json!({"name": "A"}));
    assert_eq!(restored["skipped_sends"], json!([]), "{restored}");
    let sends = reaper.ok("list_sends", json!({"track": 0}));
    assert_eq!(sends["sends"].as_array().unwrap().len(), 1, "{sends}");
    assert!((sends["sends"][0]["volume_db"].as_f64().unwrap() + 6.0).abs() < 1e-6);
    assert_eq!(sends["sends"][0]["pan"], 0.5);
    assert_eq!(sends["sends"][0]["mute"], false);
    let outputs = reaper.ok("list_hardware_outputs", json!({"track": 0}));
    assert_eq!(outputs.as_array().unwrap().len(), 1, "{outputs}");
    assert!((outputs[0]["volume_db"].as_f64().unwrap() + 3.0).abs() < 1e-6);
    assert_eq!(
        reaper.ok("list_fx_params", json!({"track": 0, "fx": 0}))["params"][0]["normalized"],
        0.25
    );
    let diff = reaper.ok("diff_mixer_snapshots", json!({"a": "A"}));
    assert_eq!(diff["changes"], json!([]), "{diff}");
}

#[test]
fn diff_names_the_changed_sends_outputs_and_parameters() {
    let reaper = reaper!();
    routed(&reaper);
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    change_routing(&reaper);
    let diff = reaper.ok("diff_mixer_snapshots", json!({"a": "A"}));
    let fields: Vec<_> = diff["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["field"].as_str().unwrap())
        .collect();
    for wanted in [
        "fx_param:ReaComp:Threshold",
        "send:Verb.volume_db",
        "send:Verb.mute",
        "send:Delay",
        "hardware_output:1",
        "main_send",
    ] {
        assert!(fields.contains(&wanted), "{wanted} missing from {fields:?}");
    }
}

#[test]
fn restore_reports_a_send_whose_destination_is_gone() {
    let reaper = reaper!();
    routed(&reaper);
    reaper.ok("save_mixer_snapshot", json!({"name": "A"}));
    reaper.ok("delete_track", json!({"track": 1}));
    let restored = reaper.ok("restore_mixer_snapshot", json!({"name": "A"}));
    assert_eq!(restored["skipped_sends"][0]["track"], "Kick", "{restored}");
    assert_eq!(restored["skipped_sends"][0]["to"], "Verb");
}
