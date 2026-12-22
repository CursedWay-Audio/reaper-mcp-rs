//! The call log and the pause switch of the bridge (#167): what `calls.log` holds, what it must
//! not hold, and what a paused bridge refuses.

mod common;

use std::fs;

use common::FakeReaper;
use reaper_mcp_rs::policy::READ_ONLY_TOOLS;
use serde_json::json;

/// The lines of `calls.log` as (epoch, status, milliseconds, command).
fn log(reaper: &FakeReaper) -> Vec<(u64, String, u64, String)> {
    let path = reaper.dir.join("calls.log");
    // The bridge writes the log after the response, so give it a moment.
    std::thread::sleep(std::time::Duration::from_millis(200));
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 4, "{line}");
            (
                fields[0].parse().unwrap(),
                fields[1].to_owned(),
                fields[2].parse().unwrap(),
                fields[3].to_owned(),
            )
        })
        .collect()
}

fn outcomes(reaper: &FakeReaper) -> Vec<(String, String)> {
    log(reaper)
        .into_iter()
        .map(|(_, status, _, command)| (command, status))
        .collect()
}

fn pair(command: &str, status: &str) -> (String, String) {
    (command.into(), status.into())
}

#[test]
fn each_call_is_logged_with_its_command_and_status() {
    let reaper = reaper!();
    reaper.ok("create_track", json!({ "name": "one" }));
    reaper.call_err("delete_track", json!({ "track": 99 }));
    reaper.call_err("no_such_command", json!({}));
    assert_eq!(
        outcomes(&reaper),
        [
            pair("create_track", "ok"),
            pair("delete_track", "error"),
            pair("unknown", "error"),
        ]
    );
    assert!(log(&reaper)[0].0 > 1_700_000_000);
}

#[test]
fn a_batch_with_a_failed_call_is_logged_as_an_error() {
    let reaper = reaper!();
    reaper.ok(
        "batch",
        json!({ "calls": [{ "tool": "delete_track", "args": { "track": 99 } }] }),
    );
    assert_eq!(outcomes(&reaper), [pair("batch", "error")]);
}

#[test]
fn arguments_errors_and_unknown_names_are_not_logged() {
    let reaper = reaper!();
    reaper.ok("create_track", json!({ "name": "s3cret-token" }));
    reaper.call_err("delete_track", json!({ "track": "/home/s3cret/path" }));
    reaper.call_err("s3cret\tcommand\n", json!({}));
    std::thread::sleep(std::time::Duration::from_millis(200));
    let text = fs::read_to_string(reaper.dir.join("calls.log")).unwrap();
    assert!(!text.contains("s3cret"), "{text}");
}

#[test]
fn the_log_keeps_the_last_200_calls() {
    let reaper = reaper!();
    reaper.ok("create_track", json!({ "name": "one" }));
    for _ in 0..200 {
        reaper.ok("list_tracks", json!({}));
    }
    let entries = log(&reaper);
    assert_eq!(entries.len(), 200);
    assert!(entries.iter().all(|entry| entry.3 == "list_tracks"));
}

#[test]
fn a_log_that_cannot_be_written_does_not_fail_the_call() {
    let reaper = reaper!();
    let _ = fs::remove_file(reaper.dir.join("calls.log"));
    fs::create_dir(reaper.dir.join("calls.log")).unwrap();
    reaper.ok("create_track", json!({ "name": "one" }));
    reaper.ok("list_tracks", json!({}));
}

#[test]
fn a_paused_bridge_refuses_changes_and_still_reads() {
    let reaper = reaper!();
    fs::write(reaper.dir.join("paused"), "").unwrap();
    let error = reaper.call_err("create_track", json!({ "name": "one" }));
    assert!(error.contains("paused"), "{error}");
    let tracks = reaper.ok("list_tracks", json!({}));
    assert!(!tracks.to_string().contains("one"), "{tracks}");
    reaper.ok("reload", json!({}));
    assert_eq!(outcomes(&reaper)[0], pair("create_track", "refused"));

    fs::remove_file(reaper.dir.join("paused")).unwrap();
    reaper.ok("create_track", json!({ "name": "one" }));
}

#[test]
fn a_paused_bridge_refuses_a_whole_batch_with_a_change_in_it() {
    let reaper = reaper!();
    fs::write(reaper.dir.join("paused"), "").unwrap();
    reaper.ok(
        "batch",
        json!({ "calls": [{ "tool": "list_tracks" }, { "tool": "list_markers" }] }),
    );
    let error = reaper.call_err(
        "batch",
        json!({ "calls": [{ "tool": "list_tracks" }, { "tool": "create_track", "args": { "name": "one" } }] }),
    );
    assert!(error.contains("paused"), "{error}");
    let tracks = reaper.ok("list_tracks", json!({}));
    assert!(!tracks.to_string().contains("one"), "{tracks}");
}

#[test]
fn a_paused_bridge_allows_what_a_read_only_server_allows() {
    let source = include_str!("../lua/call_log.lua");
    let list = source
        .split_once("local READS = [[")
        .and_then(|(_, rest)| rest.split_once("]]"))
        .expect("the list of commands that only read")
        .0;
    let mut reads: Vec<&str> = list.split_whitespace().collect();
    // Commands the server sends on behalf of reading tools.
    for internal in [
        "get_track_state_chunk",
        "list_mixer_snapshots",
        "read_audio",
        "reload",
    ] {
        let index = reads
            .iter()
            .position(|name| *name == internal)
            .unwrap_or_else(|| panic!("{internal} is missing"));
        reads.remove(index);
    }
    reads.sort_unstable();
    let mut expected = READ_ONLY_TOOLS.to_vec();
    expected.sort_unstable();
    assert_eq!(reads, expected);
}

#[test]
fn a_paused_bridge_survives_a_batch_with_malformed_arguments() {
    let reaper = reaper!();
    fs::write(reaper.dir.join("paused"), "").unwrap();
    reaper.call_err("batch", json!(5));
    reaper.ok("list_tracks", json!({}));
}
