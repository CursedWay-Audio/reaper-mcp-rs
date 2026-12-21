//! Tool profiles and the disable list (#151) through the MCP protocol: which tools each profile
//! lists, that `health` reports them and that a hidden tool is refused without reaching the bridge.

use std::{
    collections::BTreeSet,
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

use reaper_mcp_rs::{bridge::BridgeClient, policy::Policy, profile::Profile, server::ReaperMcp};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Starts a server with `policy`, sends `requests` and collects one reply per request; the second
/// value says whether any call reached the bridge.
async fn session(policy: Policy, requests: Vec<(&str, Value)>) -> (Vec<Value>, bool) {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-profile-{}", uuid::Uuid::new_v4()));
    let client = BridgeClient::with_dir(&dir).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(dir.join("heartbeat"), format!("{now}\n")).unwrap();
    let (server_io, client_io) = tokio::io::duplex(1 << 20);
    let (server_read, server_write) = tokio::io::split(server_io);
    let server = tokio::spawn(async move {
        let service = ReaperMcp::with_policy(client, policy)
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
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    write.write_all(send(initialized).as_bytes()).await.unwrap();
    let mut replies = Vec::new();
    for (id, (method, params)) in requests.into_iter().enumerate() {
        let id = id + 1;
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        write.write_all(send(request).as_bytes()).await.unwrap();
        while let Some(line) = lines.next_line().await.unwrap() {
            let value: Value = serde_json::from_str(&line).unwrap();
            if value["id"] == json!(id) {
                replies.push(value);
                break;
            }
        }
    }
    server.abort();
    let reached = dir.join("request.json").exists();
    let _ = fs::remove_dir_all(&dir);
    (replies, reached)
}

fn tool_names(reply: &Value) -> BTreeSet<String> {
    reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect()
}

async fn listed(profile: Profile, disabled: &[&str]) -> BTreeSet<String> {
    let disabled = disabled.iter().map(|name| name.to_string()).collect();
    let policy = Policy::open().with_tools(profile, disabled);
    let (replies, _) = session(policy, vec![("tools/list", json!({}))]).await;
    tool_names(&replies[0])
}

#[tokio::test]
async fn each_profile_lists_a_strict_subset_of_the_full_set_and_keeps_health() {
    let full = listed(Profile::Full, &[]).await;
    assert!(full.len() > 100, "full lists {} tools", full.len());
    for profile in [
        Profile::Mixing,
        Profile::Midi,
        Profile::Render,
        Profile::Analysis,
    ] {
        let names = listed(profile, &[]).await;
        assert!(
            names.is_subset(&full),
            "{profile:?}: {:?}",
            names.difference(&full)
        );
        assert!(
            names.len() < full.len(),
            "{profile:?} lists {}",
            names.len()
        );
        assert!(
            names.contains("health") && names.contains("batch"),
            "{profile:?}"
        );
        println!("{profile:?}: {} of {} tools", names.len(), full.len());
    }
    assert!(listed(Profile::Mixing, &[]).await.contains("set_send"));
    assert!(!listed(Profile::Mixing, &[])
        .await
        .contains("render_project"));
    assert!(listed(Profile::Render, &[])
        .await
        .contains("render_project"));
    assert!(listed(Profile::Midi, &[]).await.contains("add_midi_notes"));
    assert!(listed(Profile::Midi, &[]).await.contains("drum_pattern"));
    assert!(listed(Profile::Midi, &[])
        .await
        .contains("discover_drum_map"));
    assert!(listed(Profile::Midi, &[])
        .await
        .contains("create_click_track"));
    assert!(listed(Profile::Midi, &[])
        .await
        .contains("split_at_transients"));
    assert!(listed(Profile::Analysis, &[])
        .await
        .contains("analyze_track"));
}

#[tokio::test]
async fn every_profile_tool_exists_in_the_full_set() {
    let full = listed(Profile::Full, &[]).await;
    for profile in [
        Profile::Mixing,
        Profile::Midi,
        Profile::Render,
        Profile::Analysis,
    ] {
        for tool in profile.tools() {
            assert!(
                full.contains(*tool),
                "{profile:?} names unknown tool {tool}"
            );
        }
    }
}

#[tokio::test]
async fn disabled_tools_are_removed_from_any_profile() {
    let names = listed(Profile::Full, &["run_action", "render_project"]).await;
    assert!(!names.contains("run_action") && !names.contains("render_project"));
    assert!(names.contains("list_tracks"));
    let names = listed(Profile::Mixing, &["set_send"]).await;
    assert!(!names.contains("set_send") && names.contains("create_send"));
}

#[tokio::test]
async fn a_hidden_tool_is_refused_without_reaching_the_bridge_and_health_reports_the_profile() {
    let policy = Policy::open().with_tools(Profile::Mixing, vec!["set_send".into()]);
    let (replies, reached) = session(
        policy,
        vec![
            (
                "tools/call",
                json!({"name": "render_project", "arguments": {"directory": "/tmp"}}),
            ),
            ("tools/call", json!({"name": "health", "arguments": {}})),
        ],
    )
    .await;
    assert_eq!(
        replies[0]["result"]["isError"],
        json!(true),
        "{}",
        replies[0]
    );
    let refusal = replies[0]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(refusal.contains("REAPER_MCP_PROFILE"), "{refusal}");
    assert!(!reached);
    let health: Value =
        serde_json::from_str(replies[1]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(health["tools"]["profile"], json!("mixing"));
    assert_eq!(health["tools"]["disabled"], json!(["set_send"]));
    let offered = health["tools"]["offered"].as_u64().unwrap();
    assert!(offered > 10 && offered < 100, "{offered}");
}
