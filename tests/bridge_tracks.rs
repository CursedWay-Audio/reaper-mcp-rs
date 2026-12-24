//! Track, send, folder, chunk, multi-out and template tools through the real Lua bridge.
#![cfg(unix)]

mod common;

use serde_json::{json, Value};

fn approx(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

fn names(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect()
}

#[test]
fn set_track_hides_resizes_and_lays_out_a_track() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let fresh = reaper.ok("describe_track", json!({"track": 0}));
    assert_eq!(fresh["show_in_tcp"], true, "{fresh}");
    let set = reaper.ok(
        "set_track",
        json!({"track": 0, "show_in_tcp": false, "show_in_mixer": false, "height": 120,
               "tcp_layout": "Compact", "mcp_layout": "Wide"}),
    );
    assert_eq!(set["show_in_tcp"], false);
    assert_eq!(set["show_in_mixer"], false);
    assert_eq!(set["height"], 120.0);
    assert_eq!(set["tcp_layout"], "Compact");
    assert_eq!(set["mcp_layout"], "Wide");
    let back = reaper.ok(
        "set_track",
        json!({"track": 0, "show_in_tcp": true, "height": 0}),
    );
    assert_eq!(back["show_in_tcp"], true);
    assert_eq!(back["height"], 0.0);
}

#[test]
fn set_track_shows_the_master_in_the_track_list_and_mixer_separately() {
    let reaper = reaper!();
    let fresh = reaper.ok("describe_track", json!({"track": -1}));
    assert_eq!(fresh["show_in_tcp"], false, "{fresh}");
    assert_eq!(fresh["show_in_mixer"], true, "{fresh}");
    for (field, value, tcp, mixer) in [
        ("show_in_tcp", true, true, true),
        ("show_in_mixer", false, true, false),
        ("show_in_tcp", false, false, false),
        ("show_in_mixer", true, false, true),
    ] {
        let set = reaper.ok("set_track", json!({"track": -1, field: value}));
        assert_eq!(set["show_in_tcp"], tcp, "{field}={value}: {set}");
        assert_eq!(set["show_in_mixer"], mixer, "{field}={value}: {set}");
    }
}

#[test]
fn set_track_rejects_a_negative_height() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    assert!(reaper
        .call_err("set_track", json!({"track": 0, "height": -5}))
        .contains("height"));
}

#[test]
fn create_track_rejects_a_name_that_is_not_a_string() {
    let reaper = reaper!();
    let error = reaper.call_err("create_track", json!({"name": 5}));
    assert!(
        error.contains("name must contain 1 to 255 bytes"),
        "{error}"
    );
}

#[test]
fn create_track_rejects_a_name_longer_than_255_bytes() {
    let reaper = reaper!();
    let error = reaper.call_err("create_track", json!({"name": "x".repeat(256)}));
    assert!(
        error.contains("name must contain 1 to 255 bytes"),
        "{error}"
    );
}

#[test]
fn create_track_accepts_a_name_of_exactly_255_bytes() {
    let reaper = reaper!();
    let created = reaper.ok("create_track", json!({"name": "x".repeat(255)}));
    assert_eq!(created["name"].as_str().unwrap().len(), 255);
}

#[test]
fn rename_track_rejects_a_negative_index() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("rename_track", json!({"index": -1, "name": "B"}));
    assert!(
        error.contains("index must be a non-negative integer"),
        "{error}"
    );
}

#[test]
fn rename_track_rejects_a_fractional_index() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("rename_track", json!({"index": 0.5, "name": "B"}));
    assert!(
        error.contains("index must be a non-negative integer"),
        "{error}"
    );
}

#[test]
fn rename_track_rejects_a_blank_name_and_keeps_the_old_one() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("rename_track", json!({"index": 0, "name": "  "}));
    assert!(
        error.contains("name must contain 1 to 255 bytes"),
        "{error}"
    );
    assert_eq!(reaper.ok("get_track", json!({"track": 0}))["name"], "A");
}

#[test]
fn get_track_reports_the_defaults_of_a_new_track() {
    let reaper = reaper!();
    reaper.tracks(&["Bass"]);
    let track = reaper.ok("get_track", json!({"track": 0}));
    assert_eq!(track["index"], 0);
    approx(&track["volume_db"], 0.0);
    approx(&track["pan"], 0.0);
    assert_eq!(track["mute"], false);
    assert_eq!(track["solo"], 0);
    assert_eq!(track["channels"], 2);
    assert_eq!(track["master_send"], true);
    assert_eq!(track["fx_count"], 0);
}

#[test]
fn get_track_minus_one_addresses_the_master_track() {
    let reaper = reaper!();
    let master = reaper.ok("get_track", json!({"track": -1}));
    assert_eq!(master["index"], -1);
    assert_eq!(master["name"], "MASTER");
}

#[test]
fn get_track_rejects_an_index_past_the_last_track() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("get_track", json!({"track": 1}));
    assert!(error.contains("track index is out of range"), "{error}");
}

#[test]
fn get_track_rejects_an_index_below_minus_one() {
    let reaper = reaper!();
    let error = reaper.call_err("get_track", json!({"track": -2}));
    assert!(error.contains("track must be an integer >= -1"), "{error}");
}

#[test]
fn get_track_rejects_a_track_given_as_a_string() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("get_track", json!({"track": "0"}));
    assert!(error.contains("track must be an integer >= -1"), "{error}");
}

#[test]
fn get_track_rejects_a_missing_track_field() {
    let reaper = reaper!();
    let error = reaper.call_err("get_track", json!({}));
    assert!(error.contains("track must be an integer >= -1"), "{error}");
}

#[test]
fn list_tracks_keeps_creation_order() {
    let reaper = reaper!();
    reaper.tracks(&["One", "Two", "Three"]);
    let tracks = reaper.ok("list_tracks", json!({}))["tracks"].clone();
    assert_eq!(names(&tracks), ["One", "Two", "Three"]);
    assert_eq!(tracks[2]["index"], 2);
}

#[test]
fn set_track_converts_decibels_to_a_fader_gain() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let track = reaper.ok("set_track", json!({"track": 0, "volume_db": -6.0}));
    approx(&track["volume"], 10f64.powf(-6.0 / 20.0));
    approx(&track["volume_db"], -6.0);
}

#[test]
fn set_track_solo_true_turns_solo_on_and_false_turns_it_off() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let on = reaper.ok("set_track", json!({"track": 0, "solo": true}));
    assert_ne!(on["solo"], 0);
    let off = reaper.ok("set_track", json!({"track": 0, "solo": false}));
    assert_eq!(off["solo"], 0);
}

#[test]
fn set_track_flips_phase_master_send_and_fx_enabled() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let track = reaper.ok(
        "set_track",
        json!({"track": 0, "phase_inverted": true, "master_send": false, "fx_enabled": false}),
    );
    assert_eq!(track["phase_inverted"], true);
    assert_eq!(track["master_send"], false);
    assert_eq!(track["fx_enabled"], false);
}

#[test]
fn set_track_leaves_fields_that_were_not_given_alone() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok("set_track", json!({"track": 0, "pan": 0.3, "mute": true}));
    let track = reaper.ok("set_track", json!({"track": 0, "volume_db": -3.0}));
    approx(&track["pan"], 0.3);
    assert_eq!(track["mute"], true);
}

#[test]
fn set_track_accepts_an_even_channel_count() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let track = reaper.ok("set_track", json!({"track": 0, "channels": 34}));
    assert_eq!(track["channels"], 34);
}

#[test]
fn set_track_rejects_an_odd_channel_count() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("set_track", json!({"track": 0, "channels": 3}));
    assert!(
        error.contains("channels must be an even number from 2 to 128"),
        "{error}"
    );
}

#[test]
fn set_track_rejects_more_than_128_channels() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("set_track", json!({"track": 0, "channels": 130}));
    assert!(
        error.contains("channels must be an even number from 2 to 128"),
        "{error}"
    );
}

#[test]
fn set_track_rejects_a_blank_name() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("set_track", json!({"track": 0, "name": ""}));
    assert!(
        error.contains("name must contain 1 to 255 bytes"),
        "{error}"
    );
}

#[test]
fn set_track_rejects_a_track_out_of_range() {
    let reaper = reaper!();
    let error = reaper.call_err("set_track", json!({"track": 0, "mute": true}));
    assert!(error.contains("track index is out of range"), "{error}");
}

#[test]
fn set_track_can_change_the_master_track() {
    let reaper = reaper!();
    let master = reaper.ok("set_track", json!({"track": -1, "volume_db": -3.0}));
    approx(&master["volume_db"], -3.0);
}

#[test]
fn set_track_folder_depth_stores_the_depth() {
    let reaper = reaper!();
    reaper.tracks(&["Folder", "Child"]);
    let folder = reaper.ok("set_track_folder_depth", json!({"index": 0, "depth": 1}));
    assert_eq!(folder["depth"], 1);
    let close = reaper.ok("set_track_folder_depth", json!({"index": 1, "depth": -2}));
    assert_eq!(close["depth"], -2);
}

#[test]
fn set_track_folder_depth_rejects_depth_above_one() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("set_track_folder_depth", json!({"index": 0, "depth": 2}));
    assert!(
        error.contains("depth must be an integer from -16 to 1"),
        "{error}"
    );
}

#[test]
fn set_track_folder_depth_rejects_depth_below_minus_sixteen() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("set_track_folder_depth", json!({"index": 0, "depth": -17}));
    assert!(
        error.contains("depth must be an integer from -16 to 1"),
        "{error}"
    );
}

#[test]
fn set_track_folder_depth_rejects_an_index_out_of_range() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let error = reaper.call_err("set_track_folder_depth", json!({"index": 1, "depth": 0}));
    assert!(error.contains("index is out of range"), "{error}");
}

#[test]
fn folder_depth_shows_up_in_list_tracks() {
    let reaper = reaper!();
    reaper.tracks(&["Folder", "Child"]);
    reaper.ok("set_track_folder_depth", json!({"index": 0, "depth": 1}));
    reaper.ok("set_track_folder_depth", json!({"index": 1, "depth": -1}));
    let tracks = reaper.ok("list_tracks", json!({}))["tracks"].clone();
    assert_eq!(tracks[0]["folder_depth"], 1);
    assert_eq!(tracks[1]["folder_depth"], -1);
}

#[test]
fn move_track_to_the_end_reorders_the_others_up() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B", "C"]);
    let moved = reaper.ok("move_track", json!({"index": 0, "before_index": 3}));
    assert_eq!(moved["index"], 2);
    assert_eq!(
        names(&reaper.ok("list_tracks", json!({}))["tracks"]),
        ["B", "C", "A"]
    );
}

#[test]
fn move_track_to_the_front_puts_it_first() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B", "C"]);
    let moved = reaper.ok("move_track", json!({"index": 2, "before_index": 0}));
    assert_eq!(moved["index"], 0);
    assert_eq!(
        names(&reaper.ok("list_tracks", json!({}))["tracks"]),
        ["C", "A", "B"]
    );
}

#[test]
fn move_track_rejects_an_index_out_of_range() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B"]);
    let error = reaper.call_err("move_track", json!({"index": 2, "before_index": 0}));
    assert!(error.contains("index is out of range"), "{error}");
}

#[test]
fn move_track_rejects_before_index_past_the_track_count() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B"]);
    let error = reaper.call_err("move_track", json!({"index": 0, "before_index": 3}));
    assert!(
        error.contains("before_index must be between 0 and the track count"),
        "{error}"
    );
}

#[test]
fn delete_track_refuses_the_master_track() {
    let reaper = reaper!();
    let error = reaper.call_err("delete_track", json!({"track": -1}));
    assert!(
        error.contains("the master track cannot be deleted"),
        "{error}"
    );
}

#[test]
fn delete_track_rejects_an_index_out_of_range() {
    let reaper = reaper!();
    let error = reaper.call_err("delete_track", json!({"track": 0}));
    assert!(error.contains("track index is out of range"), "{error}");
}

#[test]
fn delete_track_without_with_children_leaves_the_folder_content() {
    let reaper = reaper!();
    reaper.tracks(&["Folder", "Child", "Other"]);
    reaper.ok("set_track_folder_depth", json!({"index": 0, "depth": 1}));
    reaper.ok("set_track_folder_depth", json!({"index": 1, "depth": -1}));
    let deleted = reaper.ok("delete_track", json!({"track": 0}));
    assert_eq!(deleted["deleted"], json!(["Folder"]));
    assert_eq!(deleted["track_count"], 2);
}

#[test]
fn delete_track_with_children_removes_the_whole_folder() {
    let reaper = reaper!();
    reaper.tracks(&["Folder", "A", "B", "Other"]);
    reaper.ok("set_track_folder_depth", json!({"index": 0, "depth": 1}));
    reaper.ok("set_track_folder_depth", json!({"index": 2, "depth": -1}));
    let deleted = reaper.ok("delete_track", json!({"track": 0, "with_children": true}));
    assert_eq!(deleted["deleted"], json!(["Folder", "A", "B"]));
    assert_eq!(deleted["track_count"], 1);
    assert_eq!(
        names(&reaper.ok("list_tracks", json!({}))["tracks"]),
        ["Other"]
    );
}

#[test]
fn delete_track_with_children_on_a_plain_track_deletes_only_that_track() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B"]);
    let deleted = reaper.ok("delete_track", json!({"track": 0, "with_children": true}));
    assert_eq!(deleted["deleted"], json!(["A"]));
}

#[test]
fn create_send_reports_the_routing_it_created() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    let send = reaper.ok(
        "create_send",
        json!({"source": 0, "destination": 1, "volume_db": -6.0, "pan": 0.25, "mode": 1,
               "source_channel": 2, "dest_channel": 4, "mono": true, "phase_inverted": true}),
    );
    assert_eq!(send["send_index"], 0);
    assert_eq!(send["other_track"], 1);
    assert_eq!(send["other_name"], "Bus");
    approx(&send["volume_db"], -6.0);
    approx(&send["pan"], 0.25);
    assert_eq!(send["mode"], 1);
    assert_eq!(send["source_channel"], 2);
    assert_eq!(send["dest_channel"], 4);
    assert_eq!(send["mono"], true);
    assert_eq!(send["phase_inverted"], true);
}

#[test]
fn create_send_defaults_to_unity_post_fader() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    let send = reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    approx(&send["volume_db"], 0.0);
    assert_eq!(send["mode"], 0);
    assert_eq!(send["mute"], false);
}

#[test]
fn create_send_rejects_an_unsupported_mode() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    let error = reaper.call_err(
        "create_send",
        json!({"source": 0, "destination": 1, "mode": 2}),
    );
    assert!(error.contains("mode must be 0 (post-fader)"), "{error}");
}

#[test]
fn create_send_rejects_a_destination_out_of_range() {
    let reaper = reaper!();
    reaper.tracks(&["Source"]);
    let error = reaper.call_err("create_send", json!({"source": 0, "destination": 4}));
    assert!(
        error.contains("destination index is out of range"),
        "{error}"
    );
}

#[test]
fn create_send_names_the_source_field_when_it_is_invalid() {
    let reaper = reaper!();
    reaper.tracks(&["Bus"]);
    let error = reaper.call_err("create_send", json!({"source": -3, "destination": 0}));
    assert!(error.contains("source must be an integer >= -1"), "{error}");
}

#[test]
fn list_sends_shows_a_send_on_the_source_and_a_receive_on_the_destination() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    let source = reaper.ok("list_sends", json!({"track": 0}));
    assert_eq!(source["sends"][0]["other_name"], "Bus");
    assert_eq!(source["receives"].as_array().map_or(0, Vec::len), 0);
    let bus = reaper.ok("list_sends", json!({"track": 1}));
    assert_eq!(bus["receives"][0]["other_name"], "Source");
    assert_eq!(bus["receives"][0]["other_track"], 0);
    assert_eq!(bus["sends"].as_array().map_or(0, Vec::len), 0);
}

#[test]
fn track_counts_include_sends_and_receives() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    assert_eq!(reaper.ok("get_track", json!({"track": 0}))["send_count"], 1);
    assert_eq!(
        reaper.ok("get_track", json!({"track": 1}))["receive_count"],
        1
    );
}

#[test]
fn set_send_changes_only_the_given_fields() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    reaper.ok(
        "create_send",
        json!({"source": 0, "destination": 1, "pan": 0.5}),
    );
    let send = reaper.ok(
        "set_send",
        json!({"source": 0, "send_index": 0, "volume_db": -12.0, "mute": true}),
    );
    approx(&send["volume_db"], -12.0);
    assert_eq!(send["mute"], true);
    approx(&send["pan"], 0.5);
}

#[test]
fn set_send_rejects_a_send_index_out_of_range() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    let error = reaper.call_err(
        "set_send",
        json!({"source": 0, "send_index": 1, "mute": true}),
    );
    assert!(error.contains("send_index is out of range"), "{error}");
}

#[test]
fn set_send_rejects_a_negative_send_index() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    let error = reaper.call_err("set_send", json!({"source": 0, "send_index": -1}));
    assert!(
        error.contains("send_index must be an integer >= 0"),
        "{error}"
    );
}

#[test]
fn remove_send_returns_the_remaining_sends() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus A", "Bus B"]);
    reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    reaper.ok("create_send", json!({"source": 0, "destination": 2}));
    let left = reaper.ok("remove_send", json!({"source": 0, "send_index": 0}));
    assert_eq!(left["sends"].as_array().unwrap().len(), 1);
    assert_eq!(left["sends"][0]["other_name"], "Bus B");
    assert_eq!(left["sends"][0]["send_index"], 0);
}

#[test]
fn remove_send_rejects_a_send_index_out_of_range() {
    let reaper = reaper!();
    reaper.tracks(&["Source"]);
    let error = reaper.call_err("remove_send", json!({"source": 0, "send_index": 0}));
    assert!(error.contains("send_index is out of range"), "{error}");
}

#[test]
fn deleting_a_destination_track_removes_the_send_to_it() {
    let reaper = reaper!();
    reaper.tracks(&["Source", "Bus"]);
    reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    reaper.ok("delete_track", json!({"track": 1}));
    assert_eq!(reaper.ok("get_track", json!({"track": 0}))["send_count"], 0);
}

#[test]
fn describe_track_of_a_plain_track_has_no_notes_and_unity_post_fx_gain() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let info = reaper.ok("describe_track", json!({"track": 0}));
    assert_eq!(info["notes"].as_array().map_or(0, Vec::len), 0);
    approx(&info["post_fx_gain_db"]["minimum"], 0.0);
    approx(&info["post_fx_gain_db"]["maximum"], 0.0);
}

#[test]
fn describe_track_warns_when_the_fader_is_above_unity() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok("set_track", json!({"track": 0, "volume_db": 3.0}));
    let info = reaper.ok("describe_track", json!({"track": 0}));
    let note = info["notes"][0].as_str().unwrap();
    assert!(
        note.contains("fader is +3.0 dB after the FX chain"),
        "{note}"
    );
}

#[test]
fn describe_track_lists_the_fx_chain_and_sends() {
    let reaper = reaper!();
    reaper.tracks(&["A", "Bus"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "ReaComp"}));
    reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    let info = reaper.ok("describe_track", json!({"track": 0}));
    assert_eq!(info["fx_chain"][0]["name"], "ReaComp");
    assert_eq!(info["fx_chain"][0]["enabled"], true);
    assert_eq!(info["sends"][0]["other_name"], "Bus");
}

#[test]
fn get_track_state_chunk_returns_a_track_chunk() {
    let reaper = reaper!();
    reaper.tracks(&["Lead"]);
    let state = reaper.ok("get_track_state_chunk", json!({"track": 0}));
    let chunk = state["chunk"].as_str().unwrap();
    assert!(chunk.starts_with("<TRACK"), "{chunk}");
    assert!(chunk.contains("Lead"), "{chunk}");
}

#[test]
fn set_track_state_chunk_applies_the_chunk() {
    let reaper = reaper!();
    reaper.tracks(&["Old"]);
    let chunk = "<TRACK\n  NAME \"Restored\"\n>\n";
    let applied = reaper.ok("set_track_state_chunk", json!({"track": 0, "chunk": chunk}));
    assert_eq!(applied["applied"], true);
    assert_eq!(
        reaper.ok("get_track", json!({"track": 0}))["name"],
        "Restored"
    );
}

#[test]
fn set_track_state_chunk_accepts_a_master_track_chunk_for_the_master() {
    let reaper = reaper!();
    let applied = reaper.ok(
        "set_track_state_chunk",
        json!({"track": -1, "chunk": "<MASTERTRACK\n>\n"}),
    );
    assert_eq!(applied["track"], -1);
}

#[test]
fn set_track_state_chunk_rejects_text_that_is_not_a_track_chunk() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    for chunk in [json!("<ITEM\n>\n"), json!("garbage"), json!(7)] {
        let error = reaper.call_err("set_track_state_chunk", json!({"track": 0, "chunk": chunk}));
        assert!(
            error.contains("chunk must contain a REAPER <TRACK> or <MASTERTRACK>"),
            "{error}"
        );
    }
}

#[test]
fn create_multiout_tracks_adds_one_track_and_send_per_output() {
    let reaper = reaper!();
    reaper.tracks(&["Kontakt", "Last"]);
    let result = reaper.ok(
        "create_multiout_tracks",
        json!({"track": 0, "outputs": [
            {"name": "Kick", "source_channel": 0}, {"name": "Snare", "source_channel": 2}]}),
    );
    assert_eq!(result["instrument"], "Kontakt");
    assert_eq!(result["channels_before"], 2);
    assert_eq!(result["channels"], 4);
    assert_eq!(
        names(&reaper.ok("list_tracks", json!({}))["tracks"]),
        ["Kontakt", "Kick", "Snare", "Last"]
    );
    let sends = reaper.ok("list_sends", json!({"track": 0}));
    assert_eq!(sends["sends"][0]["other_name"], "Kick");
    assert_eq!(sends["sends"][0]["source_channel"], 0);
    assert_eq!(sends["sends"][1]["other_name"], "Snare");
    assert_eq!(sends["sends"][1]["source_channel"], 2);
}

#[test]
fn create_multiout_tracks_with_a_folder_wraps_the_new_tracks() {
    let reaper = reaper!();
    reaper.tracks(&["Kontakt"]);
    let result = reaper.ok(
        "create_multiout_tracks",
        json!({"track": 0, "folder": "Drums", "outputs": [{"name": "Kick", "source_channel": 0}]}),
    );
    assert_eq!(result["folder"]["name"], "Drums");
    let tracks = reaper.ok("list_tracks", json!({}))["tracks"].clone();
    assert_eq!(names(&tracks), ["Kontakt", "Drums", "Kick"]);
    assert_eq!(tracks[1]["folder_depth"], 1);
    assert_eq!(tracks[2]["folder_depth"], -1);
}

#[test]
fn create_multiout_tracks_marks_a_mono_output_with_the_mono_channel_flag() {
    let reaper = reaper!();
    reaper.tracks(&["Kontakt"]);
    reaper.ok(
        "create_multiout_tracks",
        json!({"track": 0, "outputs": [{"name": "Kick", "source_channel": 4, "mono": true}]}),
    );
    let sends = reaper.ok("list_sends", json!({"track": 0}));
    assert_eq!(sends["sends"][0]["source_channel"], 1024 + 4);
}

#[test]
fn create_multiout_tracks_can_stop_the_instrument_feeding_its_parent() {
    let reaper = reaper!();
    reaper.tracks(&["Kontakt"]);
    reaper.ok(
        "create_multiout_tracks",
        json!({"track": 0, "instrument_to_parent": false,
               "outputs": [{"name": "Kick", "source_channel": 0}]}),
    );
    assert_eq!(
        reaper.ok("get_track", json!({"track": 0}))["master_send"],
        false
    );
}

#[test]
fn create_multiout_tracks_rejects_an_empty_output_list() {
    let reaper = reaper!();
    reaper.tracks(&["Kontakt"]);
    let error = reaper.call_err("create_multiout_tracks", json!({"track": 0, "outputs": []}));
    assert!(
        error.contains("outputs must be a non-empty list"),
        "{error}"
    );
}

#[test]
fn create_multiout_tracks_rejects_an_output_without_a_name() {
    let reaper = reaper!();
    reaper.tracks(&["Kontakt"]);
    let error = reaper.call_err(
        "create_multiout_tracks",
        json!({"track": 0, "outputs": [{"source_channel": 0}]}),
    );
    assert!(error.contains("outputs[1].name is missing"), "{error}");
}

#[test]
fn create_multiout_tracks_rejects_the_master_track() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "create_multiout_tracks",
        json!({"track": -1, "outputs": [{"name": "x", "source_channel": 0}]}),
    );
    assert!(
        error.contains("the master track cannot be an instrument"),
        "{error}"
    );
}

#[test]
fn export_mix_template_writes_a_group_with_its_folder_children() {
    let reaper = reaper!();
    let out = reaper.dir.join("templates");
    std::fs::create_dir_all(&out).unwrap();
    reaper.tracks(&["Drums", "Kick", "Other"]);
    reaper.ok("set_track_folder_depth", json!({"index": 0, "depth": 1}));
    reaper.ok("set_track_folder_depth", json!({"index": 1, "depth": -1}));
    let result = reaper.ok(
        "export_mix_template",
        json!({"directory": out.to_str().unwrap(), "groups": ["drums"], "include_master_chain": false}),
    );
    assert_eq!(result["exported_groups"], 1);
    assert_eq!(result["templates"][0]["group"], "DRUMS");
    assert_eq!(result["templates"][0]["track_count"], 2);
    let written = std::fs::read_to_string(out.join("fake-project-drums.RTrackTemplate")).unwrap();
    assert!(written.contains("Kick"), "{written}");
    assert!(!written.contains("Other"), "{written}");
}

#[test]
fn export_mix_template_skips_groups_without_a_matching_track() {
    let reaper = reaper!();
    let out = reaper.dir.join("templates");
    std::fs::create_dir_all(&out).unwrap();
    reaper.tracks(&["Drums"]);
    let result = reaper.ok(
        "export_mix_template",
        json!({"directory": out.to_str().unwrap(), "groups": ["Bass"], "include_master_chain": false}),
    );
    assert_eq!(result["exported_groups"], 0);
}

#[test]
fn export_mix_template_rejects_a_blank_directory() {
    let reaper = reaper!();
    let error = reaper.call_err("export_mix_template", json!({"directory": " "}));
    assert!(
        error.contains("directory must be a non-empty path"),
        "{error}"
    );
}

#[test]
fn export_mix_template_rejects_an_empty_group_list() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "export_mix_template",
        json!({"directory": "/tmp/x", "groups": []}),
    );
    assert!(
        error.contains("groups must be a non-empty array of group names"),
        "{error}"
    );
}

#[test]
fn export_mix_template_rejects_a_non_boolean_master_chain_flag() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "export_mix_template",
        json!({"directory": "/tmp/x", "include_master_chain": "yes"}),
    );
    assert!(
        error.contains("include_master_chain must be a boolean"),
        "{error}"
    );
}
