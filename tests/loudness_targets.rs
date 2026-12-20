//! The loudness targets (#163): the data file parses with sane figures, the server offers it as an
//! MCP resource, and the skill's master recipe points to it.

use std::{fs, path::Path};

use reaper_mcp_rs::{bridge::BridgeClient, server::ReaperMcp};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const URI: &str = "reaper-mcp://loudness-targets";

fn data() -> Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/reaper-mcp/loudness-targets.json");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn the_targets_file_parses_and_its_figures_are_sane() {
    let data = data();
    let platforms = data["platforms"].as_array().unwrap();
    assert!(platforms.len() >= 4);
    for platform in platforms {
        let lufs = platform["integrated_lufs"].as_f64().unwrap();
        let peak = platform["max_true_peak_dbtp"].as_f64().unwrap();
        assert!((-31.0..=-5.0).contains(&lufs), "{platform}");
        assert!((-3.0..=0.0).contains(&peak), "{platform}");
        assert!(
            platform["source"].as_str().is_some_and(|s| !s.is_empty()),
            "{platform}"
        );
    }
    let genres = data["genres"].as_array().unwrap();
    assert!(!genres.is_empty());
    for genre in genres {
        let range = genre["integrated_lufs_range"].as_array().unwrap();
        let (low, high) = (range[0].as_f64().unwrap(), range[1].as_f64().unwrap());
        assert!(
            low < high && (-31.0..=-5.0).contains(&low) && high <= -5.0,
            "{genre}"
        );
    }
    let mut ids: Vec<&str> = platforms
        .iter()
        .chain(genres)
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "ids must be unique");
}

#[test]
fn the_skill_master_recipe_uses_the_targets() {
    let skill = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/reaper-mcp/SKILL.md"),
    )
    .unwrap();
    let recipe = skill
        .split("## Render the master and check it")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    assert!(recipe.contains(URI), "{recipe}");
    assert!(recipe.contains("loudness-targets.json"), "{recipe}");
}

#[tokio::test]
async fn the_server_offers_the_targets_as_a_resource() {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-resources-{}", uuid::Uuid::new_v4()));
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
    let initialized: Value =
        serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
    assert!(
        initialized["result"]["capabilities"]["resources"].is_object(),
        "{initialized}"
    );
    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    write.write_all(send(note).as_bytes()).await.unwrap();
    let mut replies = Vec::new();
    for (id, (method, params)) in [
        ("resources/list", json!({})),
        ("resources/read", json!({"uri": URI})),
        ("resources/read", json!({"uri": "reaper-mcp://nothing"})),
    ]
    .into_iter()
    .enumerate()
    {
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
    let _ = fs::remove_dir_all(&dir);

    let listed = replies[0]["result"]["resources"].as_array().unwrap();
    let entry = listed.iter().find(|r| r["uri"] == json!(URI)).unwrap();
    assert_eq!(entry["mimeType"], json!("application/json"));
    let contents = &replies[1]["result"]["contents"][0];
    assert_eq!(contents["uri"], json!(URI));
    let served: Value = serde_json::from_str(contents["text"].as_str().unwrap()).unwrap();
    assert_eq!(served, data());
    assert!(replies[2]["error"].is_object(), "{}", replies[2]);
}
