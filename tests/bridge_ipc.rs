//! Runs the real Lua bridge and handlers against an in-memory fake of REAPER's API
//! (`tests/lua/fake_reaper.lua`) and talks to it through `BridgeClient`, the same IPC the MCP
//! server uses. Needs a Lua 5.4 interpreter (`lua5.4` or `lua`); REAPER embeds Lua 5.4.
#![cfg(unix)]

mod common;

use std::fs;

use common::FakeReaper;
use reaper_mcp_rs::bridge::BridgeClient;
use serde_json::json;

#[test]
fn tracks_round_trip_through_the_bridge() {
    let Some(reaper) = FakeReaper::start() else {
        return;
    };

    let created = reaper
        .call("create_track", json!({"name": "Bass"}))
        .unwrap();
    assert_eq!(created["index"], 0);
    assert_eq!(created["name"], "Bass");
    reaper
        .call("create_track", json!({"name": "Drums"}))
        .unwrap();

    let renamed = reaper
        .call("rename_track", json!({"index": 1, "name": "Kit"}))
        .unwrap();
    assert_eq!(renamed["old_name"], "Drums");
    assert_eq!(renamed["name"], "Kit");

    let set = reaper
        .call(
            "set_track",
            json!({"track": 0, "volume_db": -6.0, "pan": -0.5, "mute": true}),
        )
        .unwrap();
    assert!((set["volume_db"].as_f64().unwrap() + 6.0).abs() < 1e-9);
    assert_eq!(set["pan"], -0.5);
    assert_eq!(set["mute"], true);

    let tracks = reaper.call("list_tracks", json!({})).unwrap();
    let names: Vec<_> = tracks["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Bass", "Kit"]);

    let deleted = reaper.call("delete_track", json!({"track": 0})).unwrap();
    assert_eq!(deleted["deleted"], json!(["Bass"]));
    assert_eq!(deleted["track_count"], 1);
}

#[test]
fn markers_keep_positions_and_colors() {
    let Some(reaper) = FakeReaper::start() else {
        return;
    };

    let added = reaper
        .call(
            "add_markers",
            json!({"markers": [
                {"name": "Chorus", "position_seconds": 30.0, "end_seconds": 45.0, "color": "#ff8800"},
                {"name": "Intro", "position_seconds": 0.0},
            ]}),
        )
        .unwrap();
    assert_eq!(added["added"], 2);

    let markers = reaper.call("list_markers", json!({})).unwrap();
    assert_eq!(markers[0]["name"], "Intro");
    assert_eq!(markers[1]["name"], "Chorus");
    assert_eq!(markers[1]["is_region"], true);
    assert_eq!(markers[1]["region_end"], 45.0);
    // ColorToNative(0xff, 0x88, 0x00) plus REAPER's "custom color" flag.
    assert_eq!(markers[1]["color"], 0xff | (0x88 << 8) | 0x0100_0000);

    let cleared = reaper
        .call(
            "add_markers",
            json!({"clear": true, "markers": [{"name": "Outro", "position_seconds": 90.0}]}),
        )
        .unwrap();
    assert_eq!(cleared["total"], 1);
}

#[test]
fn errors_come_back_as_messages() {
    let Some(reaper) = FakeReaper::start() else {
        return;
    };

    let error = reaper
        .call("create_track", json!({"name": "   "}))
        .unwrap_err();
    assert!(error
        .to_string()
        .contains("name must contain 1 to 255 bytes"));

    let error = reaper
        .call("rename_track", json!({"index": 3, "name": "x"}))
        .unwrap_err();
    assert!(error.to_string().contains("track index is out of range"));

    let error = reaper.call("no_such_command", json!({})).unwrap_err();
    assert!(error
        .to_string()
        .contains("unknown command: no_such_command"));

    let error = reaper
        .call(
            "add_markers",
            json!({"markers": [{"name": "x", "position_seconds": 1.0, "color": "orange"}]}),
        )
        .unwrap_err();
    assert!(error.to_string().contains("color must be a hex string"));
}

#[test]
fn reload_rereads_the_handlers() {
    let Some(reaper) = FakeReaper::start() else {
        return;
    };
    let reloaded = reaper.call("reload", json!({})).unwrap();
    assert_eq!(reloaded["reloaded"], true);
    reaper
        .call("create_track", json!({"name": "After reload"}))
        .unwrap();
}

#[test]
fn a_stopped_bridge_is_reported() {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
    let client = BridgeClient::with_dir(&dir).unwrap();
    let health = client.health();
    assert_eq!(health["connected"], false);
    assert!(health["error"]
        .as_str()
        .unwrap()
        .contains("heartbeat missing"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn errors_carry_the_message_without_the_lua_file_location() {
    let reaper = reaper!();
    let error = reaper.call_err("rename_track", json!({"index": 3, "name": "x"}));
    assert_eq!(
        error,
        "REAPER command rename_track failed: track index is out of range"
    );
}

fn write_heartbeat(dir: &std::path::Path, age_seconds: u64) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(dir.join("heartbeat"), (now - age_seconds).to_string()).unwrap();
}

/// A modal dialog (for example REAPER's project load warning) stops the bridge mid-command; the
/// timeout must say so instead of only reporting the time.
#[test]
fn a_timeout_while_the_heartbeat_stopped_points_at_a_dialog() {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
    let client = BridgeClient::with_dir(&dir).unwrap();
    write_heartbeat(&dir, 4);
    let error = client
        .call("open_project", json!({}), std::time::Duration::from_secs(2))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("REAPER stopped responding during open_project"),
        "{error}"
    );
    assert!(error.contains("dialog"), "{error}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_timeout_with_a_live_heartbeat_reports_only_the_time() {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
    let client = BridgeClient::with_dir(&dir).unwrap();
    let beat_dir = dir.clone();
    let beating = std::thread::spawn(move || {
        for _ in 0..15 {
            write_heartbeat(&beat_dir, 0);
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    });
    let error = client
        .call(
            "render_project",
            json!({}),
            std::time::Duration::from_secs(2),
        )
        .unwrap_err()
        .to_string();
    beating.join().unwrap();
    assert!(error.contains("timed out after"), "{error}");
    assert!(!error.contains("dialog"), "{error}");
    let _ = fs::remove_dir_all(&dir);
}

/// Two server processes on one REAPER (two agents): each gets the answer to its own request (#51).
/// Two BridgeClient values behave like two processes: each has its own in-process queue.
#[test]
fn two_clients_in_parallel_each_get_their_own_answers() {
    let reaper = reaper!();
    let workers: Vec<_> = (0..2)
        .map(|client_number| {
            let dir = reaper.dir.clone();
            std::thread::spawn(move || {
                let client = BridgeClient::with_dir(&dir).unwrap();
                for i in 0..15 {
                    let name = format!("client {client_number} track {i}");
                    let created = client
                        .call(
                            "create_track",
                            json!({ "name": name }),
                            std::time::Duration::from_secs(20),
                        )
                        .unwrap_or_else(|error| panic!("{name}: {error}"));
                    assert_eq!(created["name"], name);
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    let tracks = reaper.ok("list_tracks", json!({}));
    assert_eq!(tracks["tracks"].as_array().unwrap().len(), 30);
}

#[test]
fn a_client_that_never_gets_its_turn_says_why() {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
    let client = BridgeClient::with_dir(&dir).unwrap();
    // Another server process holds the turn (for example during a long render).
    let other = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("client.lock"))
        .unwrap();
    other.lock().unwrap();
    let error = client
        .call(
            "list_tracks",
            json!({}),
            std::time::Duration::from_millis(500),
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("REAPER is busy"), "{error}");
    drop(other);
    let _ = fs::remove_dir_all(&dir);
}

/// With dialog closing on, a command whose heartbeat stops (a modal window in REAPER) calls the
/// closer, which here stands in for REAPER: it "closes the window" and the bridge answers (#37).
#[test]
fn a_blocked_command_closes_the_dialog_when_closing_is_on() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    write_heartbeat(&dir, 0);
    let calls = Arc::new(AtomicUsize::new(0));
    let (counter, answer_dir) = (calls.clone(), dir.clone());
    let client = BridgeClient::with_dir(&dir)
        .unwrap()
        .with_dialog_closer(Arc::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            let request: serde_json::Value =
                serde_json::from_slice(&fs::read(answer_dir.join("request.json")).unwrap())
                    .unwrap();
            let response =
                json!({"id": request["id"], "ok": true, "result": {"path": "/song.rpp"}});
            fs::write(answer_dir.join("response.json"), response.to_string()).unwrap();
            vec!["Project Load Warning".to_string()]
        }));
    let result = client
        .call(
            "open_project",
            json!({"path": "/song.rpp"}),
            std::time::Duration::from_secs(20),
        )
        .unwrap();
    assert_eq!(result["path"], "/song.rpp");
    assert_eq!(result["closed_dialogs"], json!(["Project Load Warning"]));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_heartbeat_names_the_resource_path() {
    let reaper = reaper!();
    let health = reaper.client.health();
    assert_eq!(health["connected"], true, "{health}");
    assert_eq!(
        health["resource_path"],
        reaper.dir.to_string_lossy().as_ref()
    );
    // The fake has no Windows process lookup, so no id is reported.
    assert!(health.get("reaper_pid").is_none(), "{health}");
}

#[test]
fn the_heartbeat_process_id_reaches_health_and_the_dialog_helpers() {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let finder_seen = seen.clone();
    let client = BridgeClient::with_dir(&dir)
        .unwrap()
        .with_dialog_finder(std::sync::Arc::new(move |pid| {
            finder_seen.lock().unwrap().push(pid);
            serde_json::Value::Null
        }));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(
        dir.join("heartbeat"),
        format!("{}\n4242\nC:\\Portable\\REAPER", now - 60),
    )
    .unwrap();
    let health = client.health();
    assert_eq!(health["reaper_pid"], 4242, "{health}");
    assert_eq!(health["resource_path"], "C:\\Portable\\REAPER");
    assert_eq!(*seen.lock().unwrap(), [Some(4242)]);
    let _ = fs::remove_dir_all(&dir);
}
