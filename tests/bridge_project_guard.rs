//! The expected project (#280): a change is refused, and nothing changes, when another project
//! tab is active. Checked by the Lua bridge in the same step as the edit.
#![cfg(unix)]

mod common;

use std::fs;

use common::FakeReaper;
use reaper_mcp_rs::server::ReaperMcp;
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Tab 0 is "/fake/project.rpp"; a new active tab 1 holds "Other Song.rpp".
fn second_project(reaper: &FakeReaper) -> String {
    let path = reaper.dir.join("Other Song.rpp");
    fs::write(&path, "<REAPER_PROJECT\n>\n").unwrap();
    let path = path.to_string_lossy().into_owned();
    reaper.ok("new_project_tab", json!({}));
    reaper.ok("open_project", json!({ "path": path }));
    path
}

fn track_names(reaper: &FakeReaper) -> String {
    reaper.ok("list_tracks", json!({})).to_string()
}

#[test]
fn a_change_in_another_project_is_refused_and_changes_nothing() {
    let reaper = reaper!();
    second_project(&reaper);
    let error = reaper.call_err(
        "create_track",
        json!({ "name": "stray", "expected_project": "project.rpp" }),
    );
    assert!(error.contains("expected project"), "{error}");
    assert!(error.contains("Other Song.rpp"), "{error}");
    assert!(!track_names(&reaper).contains("stray"));
}

#[test]
fn the_expected_project_is_a_path_or_a_name() {
    let reaper = reaper!();
    let path = second_project(&reaper);
    for expected in [path.as_str(), "Other Song.rpp", "Other Song"] {
        reaper.ok(
            "create_track",
            json!({ "name": expected, "expected_project": expected }),
        );
    }
    for wrong in [json!("Song"), json!(""), json!(5)] {
        reaper.call_err(
            "create_track",
            json!({ "name": "stray", "expected_project": wrong }),
        );
    }
    assert!(!track_names(&reaper).contains("stray"));
}

#[test]
fn a_session_expectation_holds_until_cleared_and_a_call_overrides_it() {
    let reaper = reaper!();
    second_project(&reaper);
    reaper.client.expect_for_session(Some("project".into()));
    reaper.call_err("create_track", json!({ "name": "stray" }));
    // Reading still works, and so does the way back.
    assert!(!track_names(&reaper).contains("stray"));
    reaper.ok(
        "create_track",
        json!({ "name": "by call", "expected_project": "Other Song" }),
    );
    reaper.ok("switch_project", json!({ "index": 0 }));
    reaper.ok("create_track", json!({ "name": "home" }));
    reaper.client.expect_for_session(None);
    reaper.ok("switch_project", json!({ "index": 1 }));
    reaper.ok("create_track", json!({ "name": "free" }));
}

#[test]
fn a_batch_is_checked_before_each_of_its_calls() {
    let reaper = reaper!();
    second_project(&reaper);
    reaper.ok("switch_project", json!({ "index": 0 }));
    let result = reaper.ok(
        "batch",
        json!({ "expected_project": "project", "continue_on_error": true, "calls": [
            { "tool": "create_track", "args": { "name": "before" } },
            { "tool": "switch_project", "args": { "index": 1 } },
            { "tool": "create_track", "args": { "name": "stray" } },
            { "tool": "list_tracks" },
        ] }),
    );
    let ok: Vec<&Value> = result["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| &entry["ok"])
        .collect();
    assert_eq!(ok, [true, true, false, true], "{result}");
    assert!(!track_names(&reaper).contains("stray"));
    // One call of a batch may name its own project.
    let result = reaper.ok(
        "batch",
        json!({ "calls": [
            { "tool": "create_track", "args": { "name": "stray", "expected_project": "project" } },
        ] }),
    );
    assert_eq!(result["results"][0]["ok"], false, "{result}");
}

#[test]
fn copying_between_tabs_checks_the_tab_that_is_written() {
    let reaper = reaper!();
    reaper.tracks(&["source"]);
    second_project(&reaper);
    reaper.ok(
        "copy_tracks",
        json!({ "source_project": 0, "dest_project": 1, "tracks": [0], "expected_project": "Other Song" }),
    );
    reaper.call_err(
        "copy_tracks",
        json!({ "source_project": 1, "dest_project": 0, "tracks": [0], "expected_project": "Other Song" }),
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_server_offers_the_check_per_call_and_per_session() {
    let reaper = reaper!();
    second_project(&reaper);
    let (server_io, client_io) = tokio::io::duplex(1 << 22);
    let server = ReaperMcp::new(reaper.client.clone());
    tokio::spawn(async move {
        let service = server.serve(tokio::io::split(server_io)).await.unwrap();
        let _ = service.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let mut next_id = 0;
    let mut request = async |method: &str, params: Value| {
        next_id += 1;
        let request = json!({"jsonrpc": "2.0", "id": next_id, "method": method, "params": params});
        let line = format!("{request}\n");
        write.write_all(line.as_bytes()).await.unwrap();
        loop {
            let line = lines.next_line().await.unwrap().unwrap();
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == json!(next_id) {
                return reply["result"].clone();
            }
        }
    };
    request(
        "initialize",
        json!({"protocolVersion": "2025-03-26", "capabilities": {},
            "clientInfo": {"name": "test", "version": "0"}}),
    )
    .await;

    let list = request("tools/list", json!({})).await;
    let tools = list["tools"].as_array().unwrap();
    let tool = |name: &str| tools.iter().find(|tool| tool["name"] == name).unwrap();
    let takes = |name: &str| {
        tool(name)["inputSchema"]["properties"]
            .get("expected_project")
            .is_some()
    };
    assert!(takes("create_track") && takes("batch") && takes("set_fx_params"));
    assert!(!takes("list_tracks") && !takes("switch_project"));
    let description = tool("create_track")["description"].as_str().unwrap();
    assert!(description.contains("expected_project"), "{description}");

    let mut call = async |name: &str, arguments: Value| {
        let result = request("tools/call", json!({"name": name, "arguments": arguments})).await;
        (
            result["isError"] == json!(true),
            result["content"].to_string(),
        )
    };
    let (failed, text) = call(
        "create_track",
        json!({ "name": "stray", "expected_project": "project" }),
    )
    .await;
    assert!(failed && text.contains("expected project"), "{text}");
    let (failed, text) = call("expect_project", json!({ "project": "project" })).await;
    assert!(!failed, "{text}");
    let (failed, text) = call("create_track", json!({ "name": "stray" })).await;
    assert!(failed && text.contains("expected project"), "{text}");
    call("expect_project", json!({})).await;
    let (failed, text) = call("create_track", json!({ "name": "free" })).await;
    assert!(!failed, "{text}");
    assert!(!track_names(&reaper).contains("stray"));
}
