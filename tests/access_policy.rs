//! The access rules (#152) through the MCP protocol: hidden tools, refused calls that never reach
//! the bridge, and a guard that every path argument of every tool is checked by the allow-list.
//! The server runs in-process over a pipe; nobody plays REAPER, so a call that got through would
//! leave a request in the IPC directory.

use std::{
    collections::BTreeSet,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use reaper_mcp_rs::{
    bridge::BridgeClient,
    policy::{Policy, NAME_ARGS, PATH_ARGS, READ_ONLY_TOOLS},
    server::ReaperMcp,
};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Arguments whose name or description speaks of a file, a path or a folder, but that do not name
/// one on disk.
const NOT_PATHS: &[(&str, &str)] = &[
    ("create_multiout_tracks", "folder"),
    ("get_ext_state", "scope"),
    ("set_ext_state", "scope"),
];

struct Session {
    dir: PathBuf,
    replies: Vec<Value>,
}

/// Starts a server with `policy`, sends `requests` (tools/list or tools/call params) and collects
/// one reply per request.
async fn session(policy: Policy, requests: Vec<(&str, Value)>) -> Session {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-access-{}", uuid::Uuid::new_v4()));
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
    Session { dir, replies }
}

impl Session {
    fn request_reached_the_bridge(&self) -> bool {
        self.dir.join("request.json").exists()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn tool_names(reply: &Value) -> BTreeSet<String> {
    reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect()
}

fn error_text(reply: &Value) -> String {
    assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

fn call(tool: &str, arguments: Value) -> (&'static str, Value) {
    ("tools/call", json!({"name": tool, "arguments": arguments}))
}

#[tokio::test]
async fn read_only_lists_only_reading_tools_and_refuses_the_rest() {
    let policy = Policy::from_vars(Some("1".into()), None, None);
    let session = session(
        policy,
        vec![
            ("tools/list", json!({})),
            call("delete_track", json!({"track": 0})),
            call(
                "batch",
                json!({"calls": [{"tool": "list_tracks"}, {"tool": "save_project"}]}),
            ),
        ],
    )
    .await;
    let names = tool_names(&session.replies[0]);
    let mut expected: BTreeSet<String> = READ_ONLY_TOOLS.iter().map(|t| t.to_string()).collect();
    expected.insert("batch".into());
    assert_eq!(names, expected);
    assert!(error_text(&session.replies[1]).contains("read-only"));
    assert!(error_text(&session.replies[2]).contains("batch call 1 (save_project)"));
    assert!(!session.request_reached_the_bridge());
}

#[tokio::test]
async fn actions_switched_off_are_not_listed_or_run() {
    let policy = Policy::from_vars(None, Some("0".into()), None);
    let session = session(
        policy,
        vec![
            ("tools/list", json!({})),
            call("run_action", json!({"action": "40044"})),
        ],
    )
    .await;
    let names = tool_names(&session.replies[0]);
    assert!(!names.contains("run_action") && !names.contains("set_action_state"));
    assert!(names.contains("get_action_state") && names.contains("delete_track"));
    assert!(error_text(&session.replies[1]).contains("REAPER_MCP_ALLOW_ACTIONS"));
    assert!(!session.request_reached_the_bridge());
}

#[tokio::test]
async fn a_path_outside_the_allow_list_never_reaches_the_bridge() {
    let allowed = std::env::temp_dir().join(format!("reaper-mcp-allowed-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&allowed).unwrap();
    let policy = Policy::from_vars(None, None, Some(allowed.clone().into_os_string()));
    let outside = std::env::temp_dir().join("elsewhere").join("song.rpp");
    let session = session(
        policy,
        vec![
            call(
                "open_project",
                json!({"path": outside.display().to_string()}),
            ),
            ("tools/call", json!({"name": "health"})),
        ],
    )
    .await;
    assert!(error_text(&session.replies[0]).contains("outside the allowed paths"));
    assert!(!session.request_reached_the_bridge());
    let health: Value = serde_json::from_str(
        session.replies[1]["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        health["access"]["allowed_paths"][0],
        json!(allowed.canonicalize().unwrap().display().to_string())
    );
    fs::remove_dir_all(allowed).unwrap();
}

/// A path-like argument: a string whose name or description speaks of a path, a directory or a
/// file name.
fn looks_like_a_path(name: &str, schema: &Value) -> bool {
    let is_string = schema["type"] == json!("string")
        || schema["type"]
            .as_array()
            .is_some_and(|types| types.contains(&json!("string")));
    if !is_string {
        return false;
    }
    if matches!(name, "path" | "directory" | "source" | "file") || name.ends_with("_path") {
        return true;
    }
    let description = schema["description"]
        .as_str()
        .unwrap_or_default()
        .to_lowercase();
    ["path", "directory", "file", "folder", "pattern"]
        .iter()
        .any(|word| {
            description
                .split(|c: char| !c.is_alphanumeric())
                .any(|part| part == *word || part == format!("{word}s"))
        })
}

fn listed(table: &[(&str, &[&str])], tool: &str, arg: &str) -> bool {
    table
        .iter()
        .any(|(name, keys)| *name == tool && keys.contains(&arg))
}

#[tokio::test]
async fn every_path_argument_is_checked_by_the_allow_list() {
    let session = session(Policy::open(), vec![("tools/list", json!({}))]).await;
    let tools = session.replies[0]["result"]["tools"].as_array().unwrap();
    let mut unchecked = Vec::new();
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let properties = tool["inputSchema"]["properties"].as_object();
        for (arg, schema) in properties.into_iter().flatten() {
            if looks_like_a_path(arg, schema)
                && !listed(PATH_ARGS, name, arg)
                && !listed(NAME_ARGS, name, arg)
                && !NOT_PATHS.contains(&(name, arg.as_str()))
            {
                unchecked.push(format!("{name}.{arg}"));
            }
        }
    }
    assert!(
        unchecked.is_empty(),
        "add these to PATH_ARGS or NAME_ARGS in src/policy.rs, or to NOT_PATHS here: {unchecked:?}"
    );
    // And every table entry names a real argument.
    for (tool, keys) in PATH_ARGS.iter().chain(NAME_ARGS) {
        let found = tools.iter().find(|t| t["name"] == json!(tool));
        let found = found.unwrap_or_else(|| panic!("no tool {tool}"));
        for key in *keys {
            assert!(
                found["inputSchema"]["properties"].get(*key).is_some(),
                "{tool} has no argument {key}"
            );
        }
    }
    for tool in READ_ONLY_TOOLS {
        assert!(
            tools.iter().any(|t| t["name"] == json!(tool)),
            "READ_ONLY_TOOLS lists unknown tool {tool}"
        );
    }
}
