//! Transport, edit cursor, time selection, loop and undo through the real Lua bridge (#16).
#![cfg(unix)]

mod common;

use serde_json::{json, Value};

fn approx(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"));
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

#[test]
fn get_transport_reports_a_stopped_project() {
    let reaper = reaper!();
    let state = reaper.ok("get_transport", json!({}));
    assert_eq!(state["state"], "stopped");
    approx(&state["edit_cursor"], 0.0);
    assert_eq!(state["edit_cursor_bbt"], "1.1.00");
    assert_eq!(state["time_selection"], Value::Null);
    assert_eq!(state["loop"], Value::Null);
    assert_eq!(state["repeat"], false);
}

#[test]
fn transport_plays_pauses_records_and_stops() {
    let reaper = reaper!();
    for (action, expected) in [
        ("play", "playing"),
        ("pause", "paused"),
        ("record", "recording"),
        ("stop", "stopped"),
    ] {
        let state = reaper.ok("transport", json!({ "action": action }));
        assert_eq!(state["state"], expected, "after {action}");
    }
}

#[test]
fn transport_sets_repeat_without_an_action() {
    let reaper = reaper!();
    let state = reaper.ok("transport", json!({ "repeat": true }));
    assert_eq!(state["repeat"], true);
    assert_eq!(state["state"], "stopped");
}

#[test]
fn transport_rejects_an_unknown_action_and_an_empty_call() {
    let reaper = reaper!();
    let error = reaper.call_err("transport", json!({ "action": "rewind" }));
    assert!(
        error.ends_with("action must be play, stop, pause or record"),
        "{error}"
    );
    let error = reaper.call_err("transport", json!({}));
    assert!(error.ends_with("give an action or repeat"), "{error}");
}

#[test]
fn set_edit_cursor_takes_seconds_or_a_bar_and_beat() {
    let reaper = reaper!();
    let state = reaper.ok("set_edit_cursor", json!({ "seconds": 3.0 }));
    approx(&state["edit_cursor"], 3.0);
    // 120 BPM in 4/4: bar 3, beat 2 starts at 4 s + 0.5 s.
    let state = reaper.ok("set_edit_cursor", json!({ "bar": 3, "beat": 2 }));
    approx(&state["edit_cursor"], 4.5);
    assert_eq!(state["edit_cursor_bbt"], "3.2.00");
    let error = reaper.call_err("set_edit_cursor", json!({}));
    assert!(error.ends_with("give bar (and beat) or seconds"), "{error}");
}

#[test]
fn time_selection_and_loop_move_together_as_reaper_links_them_by_default() {
    let reaper = reaper!();
    let state = reaper.ok(
        "set_time_selection",
        json!({ "start_seconds": 2.0, "end_seconds": 6.0 }),
    );
    approx(&state["time_selection"]["start"], 2.0);
    approx(&state["time_selection"]["end"], 6.0);
    approx(&state["loop"]["end"], 6.0);

    let state = reaper.ok(
        "set_time_selection",
        json!({ "loop": true, "start_bar": 2, "end_bar": 4 }),
    );
    approx(&state["loop"]["start"], 2.0);
    approx(&state["loop"]["end"], 6.0);
    assert_eq!(state["loop"]["start_bbt"], "2.1.00");
    assert_eq!(state["loop"]["end_bbt"], "4.1.00");
    approx(&state["time_selection"]["start"], 2.0);

    let state = reaper.ok("set_time_selection", json!({ "clear": true }));
    assert_eq!(state["time_selection"], Value::Null);
    assert_eq!(state["loop"], Value::Null);
}

#[test]
fn set_time_selection_rejects_an_empty_or_reversed_range() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "set_time_selection",
        json!({ "start_seconds": 4.0, "end_seconds": 4.0 }),
    );
    assert!(
        error.ends_with("the end must be after the start"),
        "{error}"
    );
    let error = reaper.call_err("set_time_selection", json!({ "start_seconds": 1.0 }));
    assert!(
        error.ends_with("give start and end in seconds or bars, or clear"),
        "{error}"
    );
}

#[test]
fn undo_and_redo_report_the_steps_by_name() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok("rename_track", json!({ "index": 0, "name": "B" }));

    let undone = reaper.ok("undo", json!({}));
    assert_eq!(undone["undone"], json!(["MCP: rename track"]));
    assert_eq!(undone["next_undo"], "MCP: create track");
    assert_eq!(undone["next_redo"], "MCP: rename track");

    let redone = reaper.ok("redo", json!({}));
    assert_eq!(redone["redone"], json!(["MCP: rename track"]));

    let undone = reaper.ok("undo", json!({ "steps": 5 }));
    assert_eq!(
        undone["undone"],
        json!(["MCP: rename track", "MCP: create track"])
    );
    assert_eq!(undone["next_undo"], Value::Null);
}
