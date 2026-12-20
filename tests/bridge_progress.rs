//! Progress while a command waits (#128): the heartbeat tick reports what the bridge is doing, and
//! says so when REAPER is busy or a dialog is open. No Lua needed for the first test: the bridge
//! side is played by hand.

use std::{
    fs,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reaper_mcp_rs::bridge::BridgeClient;
use serde_json::json;

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("reaper-mcp-progress-{}", uuid::Uuid::new_v4()))
}

#[test]
fn a_waiting_call_reports_the_batch_step_and_that_reaper_is_busy() {
    let dir = temp_dir();
    let client = BridgeClient::with_dir(&dir)
        .unwrap()
        .with_dialog_finder(Arc::new(|_| json!({"title": "Missing media"})));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(dir.join("heartbeat"), format!("{now}\n")).unwrap();
    let writer_dir = dir.clone();
    let writer = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        // The heartbeat stops a minute back, as when a modal dialog blocks REAPER.
        fs::write(writer_dir.join("heartbeat"), format!("{}\n", now - 60)).unwrap();
        fs::write(writer_dir.join("progress.txt"), "2 of 3: render_project").unwrap();
    });
    let messages = Mutex::new(Vec::new());
    let result = client.call_progress(
        "batch",
        json!({}),
        Duration::from_millis(2500),
        Some(&mut |message| messages.lock().unwrap().push(message)),
    );
    writer.join().unwrap();
    assert!(result.is_err(), "nobody answers: the call must time out");
    let messages = messages.into_inner().unwrap();
    assert!(!messages.is_empty(), "no progress was reported");
    let last = messages.last().unwrap();
    assert!(last.contains("2 of 3: render_project"), "{last}");
    assert!(last.contains("busy"), "{last}");
    assert!(last.contains("Missing media"), "{last}");
    let _ = fs::remove_dir_all(&dir);
}
