//! A long tool sends `notifications/progress` while it waits when the client gives a progress
//! token (#128). The MCP server runs in-process over a pipe; REAPER's side is played by hand: a
//! heartbeat that is fresh at first and then stops, and nobody answers.

use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reaper_mcp_rs::{bridge::BridgeClient, server::ReaperMcp};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// The heartbeat stops a minute back, as when a modal dialog blocks REAPER, but only once the
/// request is published: earlier, the server would refuse to start the call at all.
async fn stop_heartbeat_once_requested(dir: &Path, now: u64) {
    let published = async {
        while !dir.join("request.json").exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), published)
        .await
        .expect("the server published no request");
    fs::write(dir.join("heartbeat"), format!("{}\n", now - 60)).unwrap();
}

async fn progress_messages(tool: &str, arguments: Value) -> Vec<String> {
    let dir =
        std::env::temp_dir().join(format!("reaper-mcp-progress-tool-{}", uuid::Uuid::new_v4()));
    let client = BridgeClient::with_dir(&dir).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(dir.join("heartbeat"), format!("{now}\n")).unwrap();
    let (server_io, client_io) = tokio::io::duplex(1 << 16);
    let (server_read, server_write) = tokio::io::split(server_io);
    let server = tokio::spawn(async move {
        let service = ReaperMcp::new(client)
            .serve((server_read, server_write))
            .await
            .unwrap();
        let _ = service.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let send = |value: Value| format!("{value}\n");
    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-03-26", "capabilities": {},
        "clientInfo": {"name": "test", "version": "0"}}});
    write.write_all(send(init).as_bytes()).await.unwrap();
    lines.next_line().await.unwrap().unwrap();
    write
        .write_all(
            send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).as_bytes(),
        )
        .await
        .unwrap();
    let call = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
        "name": tool, "arguments": arguments, "_meta": {"progressToken": "t1"}}});
    write.write_all(send(call).as_bytes()).await.unwrap();
    stop_heartbeat_once_requested(&dir, now).await;
    let mut messages = Vec::new();
    while let Some(line) = lines.next_line().await.unwrap() {
        let value: Value = serde_json::from_str(&line).unwrap();
        if value["method"] == "notifications/progress" {
            messages.push(value["params"]["message"].as_str().unwrap().to_string());
        } else if value["id"] == 2 {
            break;
        }
    }
    server.abort();
    let _ = fs::remove_dir_all(&dir);
    messages
}

#[tokio::test]
async fn render_project_reports_progress_and_that_reaper_is_busy() {
    let messages = progress_messages(
        "render_project",
        json!({"directory": "x", "name": "y", "timeout_seconds": 4}),
    )
    .await;
    assert!(!messages.is_empty(), "no progress notification");
    assert!(messages.iter().any(|m| m.contains("busy")), "{messages:?}");
}

#[tokio::test]
async fn render_stems_reports_progress() {
    let messages = progress_messages(
        "render_stems",
        json!({"directory": "x", "tracks": [0], "timeout_seconds": 4}),
    )
    .await;
    assert!(!messages.is_empty());
}

#[tokio::test]
async fn render_regions_and_variants_report_progress() {
    let regions = progress_messages(
        "render_regions",
        json!({"directory": "x", "timeout_seconds": 4}),
    )
    .await;
    assert!(!regions.is_empty());
    let variants = progress_messages(
        "render_variants",
        json!({"directory": "x", "tracks": [0], "variants": [{"name": "a"}], "timeout_seconds": 4}),
    )
    .await;
    assert!(!variants.is_empty());
}
