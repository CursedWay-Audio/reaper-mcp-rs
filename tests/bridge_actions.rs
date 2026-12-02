//! Action discovery: search REAPER's action list, read and set toggle states (#57).
#![cfg(unix)]

mod common;

use serde_json::{json, Value};

fn ids(found: &Value) -> Vec<i64> {
    found["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["command_id"].as_i64().unwrap())
        .collect()
}

#[test]
fn search_actions_matches_every_word_in_any_case() {
    let reaper = reaper!();
    let found = reaper.ok("search_actions", json!({"query": "METRONOME toggle"}));
    assert_eq!(ids(&found), [40364]);
    let action = &found["actions"][0];
    assert_eq!(action["name"], "Options: Toggle metronome");
    assert_eq!(action["state"], "off");
    let found = reaper.ok("search_actions", json!({"query": "insert track"}));
    assert_eq!(ids(&found), [40001]);
    assert!(found["actions"][0]["state"].is_null());
}

#[test]
fn search_actions_reports_named_commands_and_stops_at_the_limit() {
    let reaper = reaper!();
    let found = reaper.ok("search_actions", json!({"query": "script"}));
    let action = &found["actions"][0];
    assert_eq!(action["named_command"], "_RS1234abcd");
    let found = reaper.ok("search_actions", json!({"query": "transport", "limit": 1}));
    assert_eq!(found["actions"].as_array().unwrap().len(), 1);
    assert_eq!(found["truncated"], true);
    let error = reaper.call_err("search_actions", json!({"query": " "}));
    assert!(error.contains("query"), "{error}");
}

#[test]
fn an_action_toggle_state_is_read_and_set() {
    let reaper = reaper!();
    let state = reaper.ok("get_action_state", json!({"command_id": 40364}));
    assert_eq!(state["state"], "off");
    assert_eq!(state["name"], "Options: Toggle metronome");
    let set = reaper.ok("set_action_state", json!({"command_id": 40364, "on": true}));
    assert_eq!(set["state"], "on");
    assert_eq!(set["changed"], true);
    // Already on: the action does not run again.
    let set = reaper.ok("set_action_state", json!({"command_id": 40364, "on": true}));
    assert_eq!(set["changed"], false);
    assert_eq!(set["state"], "on");
    // A named command works too.
    let state = reaper.ok("get_action_state", json!({"command_id": "_RS1234abcd"}));
    assert_eq!(state["command_id"], 55001);
    assert!(state["state"].is_null());
}

#[test]
fn set_action_state_refuses_an_action_without_a_toggle_state() {
    let reaper = reaper!();
    let error = reaper.call_err("set_action_state", json!({"command_id": 40001, "on": true}));
    assert!(error.contains("no on/off state"), "{error}");
    let error = reaper.call_err("get_action_state", json!({"command_id": "_NOPE"}));
    assert!(error.contains("unknown action"), "{error}");
}
