//! `self_test` against a scripted bridge: a thread answers the requests in the IPC directory the way
//! REAPER would, so the steps and the clean-up are checked without REAPER.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reaper_mcp_rs::{bridge::BridgeClient, self_test};
use serde_json::{json, Value};

/// Answers requests until dropped. `tabs` is the list of open tabs; the closure may fail a command.
struct Scripted {
    dir: PathBuf,
    stop: Arc<AtomicBool>,
    commands: Arc<Mutex<Vec<String>>>,
}

impl Scripted {
    fn start(fail: &'static str) -> Self {
        let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        fs::write(dir.join("heartbeat"), now.to_string()).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let commands = Arc::new(Mutex::new(Vec::new()));
        let (thread_dir, thread_stop, thread_commands) =
            (dir.clone(), stop.clone(), commands.clone());
        thread::spawn(move || {
            let mut tabs = vec![json!({"index": 0, "active": true})];
            let mut active = 0;
            let mut beat = std::time::Instant::now();
            while !thread_stop.load(Ordering::SeqCst) {
                // Rewriting the file truncates it, and a client reading in between sees no
                // heartbeat; a test lasts well under the timeout, so refresh only rarely.
                if beat.elapsed() > Duration::from_secs(2) {
                    beat = std::time::Instant::now();
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_secs();
                    let _ = fs::write(thread_dir.join("heartbeat"), now.to_string());
                }
                let Ok(bytes) = fs::read(thread_dir.join("request.json")) else {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let Ok(request) = serde_json::from_slice::<Value>(&bytes) else {
                    continue;
                };
                let _ = fs::remove_file(thread_dir.join("request.json"));
                let command = request["command"].as_str().unwrap().to_string();
                thread_commands.lock().unwrap().push(command.clone());
                let ok = command != fail;
                let mut result = json!({});
                match command.as_str() {
                    "new_project_tab" => {
                        tabs.push(json!({"index": tabs.len()}));
                        active = tabs.len() - 1;
                    }
                    // The user clicks another tab while the test runs.
                    "create_track" if fail == "switch_tab" => active = 0,
                    "close_project_tab" => {
                        tabs.pop();
                        active = 0;
                    }
                    "list_projects" => {
                        result = Value::Array(
                            tabs.iter()
                                .enumerate()
                                .map(|(i, _)| json!({"index": i, "active": i == active}))
                                .collect(),
                        );
                    }
                    "render_project" if ok => {
                        let directory = request["args"]["directory"].as_str().unwrap();
                        fs::write(Path::new(directory).join("render.wav"), vec![0u8; 100]).unwrap();
                    }
                    _ => {}
                }
                if !ok {
                    result = json!(null);
                }
                let response = json!({"id": request["id"], "ok": ok, "result": result, "error": "scripted failure"});
                // Rename keeps the client from reading a half-written response.
                let temporary = thread_dir.join("response.tmp");
                fs::write(&temporary, response.to_string()).unwrap();
                fs::rename(&temporary, thread_dir.join("response.json")).unwrap();
            }
        });
        Self {
            dir,
            stop,
            commands,
        }
    }

    fn client(&self) -> BridgeClient {
        BridgeClient::with_dir(&self.dir).unwrap()
    }
}

impl Drop for Scripted {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_passing_self_test_closes_its_tab_and_reports_every_check() {
    let bridge = Scripted::start("none");
    let report = self_test::run(&bridge.client()).unwrap();
    assert_eq!(report["passed"], true, "{report}");
    let commands = bridge.commands.lock().unwrap().clone();
    let position = |name: &str| commands.iter().position(|c| c == name).unwrap();
    assert!(position("new_project_tab") < position("create_track"));
    assert!(position("render_project") < position("open_project"));
    assert!(position("open_project") < position("close_project_tab"));
}

#[test]
fn a_failing_step_is_reported_and_the_tab_is_still_closed() {
    let bridge = Scripted::start("add_fx");
    let report = self_test::run(&bridge.client()).unwrap();
    assert_eq!(report["passed"], false, "{report}");
    let failed: Vec<_> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["ok"] == false)
        .map(|check| check["check"].as_str().unwrap())
        .collect();
    assert_eq!(failed, ["add_fx"]);
    assert!(bridge
        .commands
        .lock()
        .unwrap()
        .contains(&"close_project_tab".to_string()));
}

#[test]
fn a_tab_switch_stops_the_run_before_anything_is_discarded() {
    let bridge = Scripted::start("switch_tab");
    let report = self_test::run(&bridge.client()).unwrap();
    assert_eq!(report["passed"], false, "{report}");
    let commands = bridge.commands.lock().unwrap().clone();
    assert!(
        !commands.contains(&"open_project".to_string()),
        "{commands:?}"
    );
    assert!(!commands.contains(&"add_fx".to_string()), "{commands:?}");
}

#[test]
fn nothing_runs_without_a_bridge() {
    let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
    let error = self_test::run(&BridgeClient::with_dir(&dir).unwrap()).unwrap_err();
    assert!(error.to_string().contains("not connected"), "{error}");
    let _ = fs::remove_dir_all(&dir);
}
