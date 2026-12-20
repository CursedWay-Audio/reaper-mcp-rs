//! `read_project_file` (#161) through MCP: reads a project file with no REAPER behind the server.

use std::fs;

use reaper_mcp_rs::{bridge::BridgeClient, server::ReaperMcp};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

async fn call(arguments: Value) -> (Value, bool) {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-rpp-{}", uuid::Uuid::new_v4()));
    let client = BridgeClient::with_dir(&dir).unwrap();
    let (server_io, client_io) = tokio::io::duplex(1 << 20);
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
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-03-26", "capabilities": {},
        "clientInfo": {"name": "test", "version": "0"}}});
    write.write_all(send(init).as_bytes()).await.unwrap();
    lines.next_line().await.unwrap().unwrap();
    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    write.write_all(send(note).as_bytes()).await.unwrap();
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "read_project_file", "arguments": arguments}});
    write.write_all(send(request).as_bytes()).await.unwrap();
    let mut reply = Value::Null;
    while let Some(line) = lines.next_line().await.unwrap() {
        let value: Value = serde_json::from_str(&line).unwrap();
        if value["id"] == json!(1) {
            reply = value;
            break;
        }
    }
    server.abort();
    let reached_bridge = dir.join("request.json").exists();
    let _ = fs::remove_dir_all(&dir);
    (reply["result"].clone(), reached_bridge)
}

#[tokio::test]
async fn reads_the_fixture_project_without_reaper() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/small-project.rpp"
    );
    let (result, reached_bridge) = call(json!({"path": path})).await;
    assert_eq!(result["isError"], json!(false), "{result}");
    assert!(!reached_bridge, "read_project_file must not use the bridge");
    let project: Value =
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(project["path"], json!(path));
    assert_eq!(project["track_count"], json!(4));
    assert_eq!(project["tracks"][1]["name"], json!("Kick In"));
    assert_eq!(
        project["tracks"][1]["sends"][0]["to"],
        json!(r#"Reverb "Hall" Bus"#)
    );
    assert_eq!(
        project["master_fx"][0]["name"],
        json!("VST: ReaLimit (Cockos)")
    );
}

#[tokio::test]
async fn a_missing_file_is_an_error() {
    let missing = std::env::temp_dir().join("reaper-mcp-no-such-project.rpp");
    let (result, _) = call(json!({"path": missing.display().to_string()})).await;
    assert_eq!(result["isError"], json!(true), "{result}");
    assert!(result["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("cannot read"));
}
