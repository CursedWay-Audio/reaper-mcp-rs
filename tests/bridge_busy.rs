//! A caller that cannot get its turn learns what REAPER is busy with, and `health` never waits
//! for the turn (#119). No Lua needed: the lock and the marker file are made by hand.

use std::{
    fs,
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reaper_mcp_rs::bridge::BridgeClient;
use serde_json::json;

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("reaper-mcp-busy-{}", uuid::Uuid::new_v4()))
}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

/// Another server process holds the turn for `command`, started `ago` seconds ago.
fn hold_turn(dir: &Path, command: &str, ago: f64, limit: f64) -> fs::File {
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("client.lock"))
        .unwrap();
    lock.lock().unwrap();
    fs::write(
        dir.join("busy.json"),
        json!({"command": command, "started": now() - ago, "limit_seconds": limit}).to_string(),
    )
    .unwrap();
    lock
}

fn write_heartbeat(dir: &Path, age: u64) {
    let stamp = now() as u64 - age;
    fs::write(dir.join("heartbeat"), stamp.to_string()).unwrap();
}

#[test]
fn a_call_that_waits_for_its_turn_names_the_busy_command() {
    let dir = temp_dir();
    let client = BridgeClient::with_dir(&dir).unwrap();
    let _lock = hold_turn(&dir, "render_project", 90.0, 1800.0);
    let error = client
        .call("list_projects", json!({}), Duration::from_millis(300))
        .unwrap_err()
        .to_string();
    assert!(
        error.starts_with("REAPER is busy with render_project (started 90 s ago, limit 1800 s)")
            && error.ends_with("try again when it finishes"),
        "{error}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_call_behind_the_same_clients_own_command_does_not_hang_and_names_it() {
    let dir = temp_dir();
    fs::create_dir_all(&dir).unwrap();
    write_heartbeat(&dir, 0);
    let client = BridgeClient::with_dir(&dir).unwrap();
    let long = client.clone();
    let (started, wait) = mpsc::channel();
    let worker = thread::spawn(move || {
        // No bridge answers, so this command keeps the turn until its 3 s timeout.
        started.send(()).unwrap();
        let _ = long.call("render_project", json!({}), Duration::from_secs(3));
    });
    wait.recv().unwrap();
    thread::sleep(Duration::from_millis(300));
    let begun = std::time::Instant::now();
    let error = client
        .call("list_projects", json!({}), Duration::from_millis(500))
        .unwrap_err()
        .to_string();
    assert!(
        begun.elapsed() < Duration::from_secs(2),
        "waited {:?}",
        begun.elapsed()
    );
    assert!(
        error.starts_with("REAPER is busy with render_project (started ")
            && error.contains("s ago, limit 3 s)"),
        "{error}"
    );
    worker.join().unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn health_reports_busy_without_waiting_when_the_heartbeat_has_stopped() {
    let dir = temp_dir();
    let client = BridgeClient::with_dir(&dir).unwrap();
    write_heartbeat(&dir, 60);
    let _lock = hold_turn(&dir, "render_stems", 42.0, 3600.0);
    let health = client.health();
    assert_eq!(health["connected"], true, "{health}");
    assert_eq!(health["busy"]["command"], "render_stems");
    assert_eq!(health["busy"]["seconds"], 42);
    assert_eq!(health["busy"]["over_limit"], false);
    assert!(health["heartbeat_age_seconds"].as_u64().unwrap() >= 60);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn health_says_over_limit_when_the_command_outlives_its_limit() {
    let dir = temp_dir();
    let client = BridgeClient::with_dir(&dir).unwrap();
    write_heartbeat(&dir, 60);
    let _lock = hold_turn(&dir, "render_project", 400.0, 300.0);
    assert_eq!(client.health()["busy"]["over_limit"], true);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_marker_without_a_held_turn_is_not_busy() {
    let dir = temp_dir();
    let client = BridgeClient::with_dir(&dir).unwrap();
    write_heartbeat(&dir, 60);
    fs::write(
        dir.join("busy.json"),
        json!({"command": "render_project", "started": now() - 10.0, "limit_seconds": 5.0})
            .to_string(),
    )
    .unwrap();
    let health = client.health();
    assert_eq!(health["connected"], false, "{health}");
    assert!(health.get("busy").is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn health_names_the_dialog_that_blocks_a_stale_reaper() {
    let dir = temp_dir();
    let client = BridgeClient::with_dir(&dir)
        .unwrap()
        .with_dialog_finder(std::sync::Arc::new(|_| {
            json!({"title": "REAPER", "text": "File already exists", "buttons": ["Yes", "No"], "process_id": 7})
        }));
    write_heartbeat(&dir, 60);
    let health = client.health();
    assert_eq!(health["connected"], false, "{health}");
    assert_eq!(health["dialog"]["title"], "REAPER");
    assert_eq!(health["dialog"]["buttons"][1], "No");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn health_does_not_look_for_a_dialog_while_reaper_is_busy_or_alive() {
    let dir = temp_dir();
    let client = BridgeClient::with_dir(&dir)
        .unwrap()
        .with_dialog_finder(std::sync::Arc::new(|_| panic!("the finder must not run")));
    write_heartbeat(&dir, 0);
    assert!(client.health().get("dialog").is_none());
    write_heartbeat(&dir, 60);
    let _lock = hold_turn(&dir, "render_stems", 42.0, 3600.0);
    assert!(client.health().get("dialog").is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_timeout_with_a_stale_heartbeat_names_the_open_dialog() {
    let dir = temp_dir();
    let client = BridgeClient::with_dir(&dir)
        .unwrap()
        .with_dialog_finder(std::sync::Arc::new(
            |_| json!({"title": "Project Load Warning"}),
        ));
    write_heartbeat(&dir, 60);
    let error = client
        .call("get_project_info", json!({}), Duration::from_millis(300))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("A dialog is open: Project Load Warning"),
        "{error}"
    );
    let _ = fs::remove_dir_all(&dir);
}
