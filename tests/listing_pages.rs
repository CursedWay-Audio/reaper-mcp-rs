//! `list_tracks` and `list_fx_params` page their results (#237): the bridge's paging and filters, and
//! the server's default page size through the MCP protocol.
#![cfg(unix)]

mod common;

use common::FakeReaper;
use reaper_mcp_rs::{policy::Policy, server::ReaperMcp};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// What an MCP client accepts in one result.
const CLIENT_LIMIT: usize = 50_000;

fn names(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect()
}

#[test]
fn list_tracks_pages_with_limit_and_offset() {
    let reaper = reaper!();
    reaper.tracks(&["A", "B", "C", "D", "E"]);
    let first = reaper.ok("list_tracks", json!({"limit": 2}));
    assert_eq!(first["track_count"], 5, "{first}");
    assert_eq!(first["returned"], 2);
    assert_eq!(first["next_offset"], 2);
    assert_eq!(names(&first["tracks"]), ["A", "B"]);
    let last = reaper.ok("list_tracks", json!({"limit": 3, "offset": 2}));
    assert_eq!(names(&last["tracks"]), ["C", "D", "E"]);
    assert!(last.get("next_offset").is_none(), "{last}");
}

#[test]
fn list_tracks_filters_by_name_and_folder() {
    let reaper = reaper!();
    reaper.tracks(&["Drum Bus", "Kick", "Sub bus", "Snare", "Bass", "drum room"]);
    for (index, depth) in [(0, 1), (2, 1), (3, -2)] {
        reaper.ok(
            "set_track_folder_depth",
            json!({"index": index, "depth": depth}),
        );
    }
    let found = reaper.ok("list_tracks", json!({"name": "DRUM", "limit": 1}));
    assert_eq!(names(&found["tracks"]), ["Drum Bus"]);
    assert_eq!(found["next_offset"], 5, "{found}");
    let inside = reaper.ok("list_tracks", json!({"folder": 0}));
    assert_eq!(names(&inside["tracks"]), ["Kick", "Sub bus", "Snare"]);
    let both = reaper.ok("list_tracks", json!({"folder": 0, "name": "s"}));
    assert_eq!(names(&both["tracks"]), ["Sub bus", "Snare"]);
    assert!(reaper
        .call_err("list_tracks", json!({"folder": 99}))
        .contains("folder"));
    assert!(reaper
        .call_err("list_tracks", json!({"limit": 0}))
        .contains("limit"));
}

#[test]
fn list_tracks_compact_returns_arrays_with_columns() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let listed = reaper.ok("list_tracks", json!({"compact": true}));
    let columns = listed["columns"].as_array().unwrap();
    let row = listed["tracks"][0].as_array().unwrap();
    assert_eq!(row.len(), columns.len(), "{listed}");
    assert_eq!(columns[0], "index");
    assert_eq!(columns[1], "name");
    assert_eq!(row[1], "A");
}

#[test]
fn list_fx_params_pages_filters_and_compacts() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok("add_fx", json!({"track": 0, "name": "Big"}));
    let fx = json!({"track": 0, "fx": 0, "limit": 2, "offset": 3998});
    let last = reaper.ok("list_fx_params", fx);
    assert_eq!(last["param_count"], 4000, "{last}");
    assert_eq!(last["returned"], 2);
    assert!(last.get("next_offset").is_none(), "{last}");
    let found = reaper.ok(
        "list_fx_params",
        json!({"track": 0, "fx": 0, "name": "number 001", "limit": 3, "compact": true}),
    );
    assert_eq!(found["next_offset"], 12, "{found}");
    assert_eq!(found["columns"][1], "name");
    assert_eq!(found["params"][0][0], 9);
    assert_eq!(found["params"][0][1], "Macro control number 0010");
}

/// One tool call through a real server in front of the fake REAPER; returns the result text.
async fn call(reaper: &FakeReaper, name: &str, arguments: Value) -> String {
    let (server_io, client_io) = tokio::io::duplex(1 << 22);
    let (server_read, server_write) = tokio::io::split(server_io);
    let client = reaper.client.clone();
    let server = tokio::spawn(async move {
        let service = ReaperMcp::with_policy(client, Policy::open())
            .serve((server_read, server_write))
            .await
            .unwrap();
        let _ = service.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-03-26", "capabilities": {},
        "clientInfo": {"name": "test", "version": "0"}}});
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": name, "arguments": arguments}});
    write
        .write_all(format!("{init}\n").as_bytes())
        .await
        .unwrap();
    lines.next_line().await.unwrap().unwrap();
    write
        .write_all(format!("{initialized}\n{request}\n").as_bytes())
        .await
        .unwrap();
    let text = loop {
        let line = lines.next_line().await.unwrap().unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        if reply["id"] == 1 {
            assert_ne!(reply["result"]["isError"], json!(true), "{reply}");
            break reply["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
        }
    };
    server.abort();
    text
}

#[tokio::test]
async fn the_default_page_fits_a_client_and_reads_everything() {
    let reaper = reaper!();
    let calls: Vec<Value> = (0..500)
        .map(|i| {
            json!({"tool": "create_track",
                "args": {"name": format!("Generated track number {i:03}")}})
        })
        .collect();
    reaper.ok("batch", json!({ "calls": calls }));
    reaper.ok("add_fx", json!({"track": 0, "name": "Big"}));

    for (tool, base, key, total) in [
        ("list_tracks", json!({}), "tracks", 500),
        (
            "list_fx_params",
            json!({"track": 0, "fx": 0}),
            "params",
            4000,
        ),
    ] {
        let text = call(&reaper, tool, base.clone()).await;
        assert!(text.len() < CLIENT_LIMIT, "{tool}: {} chars", text.len());
        let first: Value = serde_json::from_str(&text).unwrap();
        let page = first["returned"].as_u64().unwrap();
        assert_eq!(first["next_offset"], page, "{tool}");
        let mut args = base;
        args["offset"] = json!(total - 1);
        let last: Value = serde_json::from_str(&call(&reaper, tool, args).await).unwrap();
        assert_eq!(last[key].as_array().unwrap().len(), 1, "{tool}");
    }

    // `batch` gets the same default page.
    let text = call(
        &reaper,
        "batch",
        json!({"calls": [{"tool": "list_tracks"}]}),
    )
    .await;
    assert!(text.len() < CLIENT_LIMIT, "batch: {} chars", text.len());
}
