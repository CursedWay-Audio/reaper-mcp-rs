//! File-based IPC with the Lua bridge running inside REAPER.
//!
//! The server writes `request.json` atomically, the bridge answers in `response.json`, and a
//! `heartbeat` file tells whether the bridge is alive.

use std::{
    env,
    fs::{self, File},
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, Context, Result};
use directories::BaseDirs;
use rmcp::{
    model::{CallToolResult, ProgressNotificationParam},
    service::RequestContext,
    RoleServer,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::server::tool_result;

pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
pub(crate) const HEARTBEAT_GRACE: Duration = Duration::from_secs(5);
pub(crate) const LONG_TIMEOUT: Duration = Duration::from_secs(300);
pub(crate) const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(5);
/// The bridge writes the step a `batch` has reached ("2 of 3: render_project") here.
const PROGRESS_FILE: &str = "progress.txt";

#[derive(Clone)]
pub struct BridgeClient {
    dir: PathBuf,
    serial: Arc<Mutex<()>>,
    closer: Option<DialogCloser>,
    finder: Option<DialogFinder>,
    /// The expected project of this call (`expected_project`), over the session's.
    expected: Option<Value>,
    /// The expected project of the session (`expect_project`), shared by the clones.
    session: Arc<Mutex<Option<String>>>,
}

/// What the bridge says about its REAPER in the heartbeat; a field is None when it did not write it.
#[derive(Debug, Default, PartialEq)]
pub struct Instance {
    /// The process id.
    pub pid: Option<u32>,
    /// REAPER's resource directory.
    pub resource: Option<String>,
    /// The command id that runs the bridge script again, to post to the main window.
    pub restart_action: Option<u32>,
}

/// The turn: held while one command runs. `busy.json` next to the lock file names the command, so
/// that a caller who has to wait (and `health`) can say what REAPER is busy with.
struct Turn<'a> {
    _process: MutexGuard<'a, ()>,
    _file: File,
    busy_path: PathBuf,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.busy_path);
    }
}

/// What the holder of the turn is doing.
struct Busy {
    command: String,
    seconds: f64,
    limit_seconds: f64,
}

/// Closes the modal windows that block REAPER and returns their titles.
/// It gets the id of the REAPER process behind this IPC directory when the heartbeat names it, and then
/// must leave the windows of other REAPER processes alone.
pub type DialogCloser = Arc<dyn Fn(Option<u32>) -> Vec<String> + Send + Sync>;

/// Looks for a modal dialog that blocks REAPER, without touching it: a `{title, text, buttons,
/// process_id}` object, null when none is open, or the string "unknown" where this cannot be told.
/// With the REAPER process id from the heartbeat it looks at that process only.
pub type DialogFinder = Arc<dyn Fn(Option<u32>) -> Value + Send + Sync>;

/// `REAPER_MCP_CLOSE_DIALOGS=1` (or `true`, `yes`) lets the server close REAPER's blocking windows.
fn close_dialogs_enabled(value: Option<std::ffi::OsString>) -> bool {
    value.is_some_and(|v| {
        matches!(
            v.to_string_lossy().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        )
    })
}

#[derive(Serialize)]
struct Request<'a> {
    id: &'a str,
    command: &'a str,
    args: Value,
}

#[derive(Deserialize)]
struct Response {
    id: String,
    ok: bool,
    #[serde(default)]
    result: Value,
    #[serde(default)]
    error: Option<String>,
}

impl BridgeClient {
    /// Uses `REAPER_MCP_DIR`, or the platform REAPER resource directory plus `reaper-mcp-bridge`.
    pub fn new() -> Result<Self> {
        let dir = match env::var_os("REAPER_MCP_DIR") {
            Some(path) => PathBuf::from(path),
            None => {
                let base = BaseDirs::new().context("cannot locate user configuration directory")?;
                base.config_dir().join("REAPER").join("reaper-mcp-bridge")
            }
        };
        let client = Self::with_dir(dir)?
            .with_dialog_finder(Arc::new(crate::reaper_host::find_modal_dialog));
        if close_dialogs_enabled(env::var_os("REAPER_MCP_CLOSE_DIALOGS")) {
            return Ok(
                client.with_dialog_closer(Arc::new(crate::reaper_host::close_blocking_dialogs))
            );
        }
        Ok(client)
    }

    /// Closes the given windows when a command finds REAPER blocked (see `call`).
    pub fn with_dialog_closer(mut self, closer: DialogCloser) -> Self {
        self.closer = Some(closer);
        self
    }

    /// Reports a blocking dialog in `health` and in timeout errors (see `DialogFinder`).
    pub fn with_dialog_finder(mut self, finder: DialogFinder) -> Self {
        self.finder = Some(finder);
        self
    }

    pub fn expect_for_session(&self, project: Option<String>) {
        *self.session.lock().unwrap_or_else(PoisonError::into_inner) = project;
    }

    /// A client for one call that expects this project, over the session's.
    pub(crate) fn expecting(&self, project: Value) -> Self {
        Self {
            expected: Some(project),
            ..self.clone()
        }
    }

    /// With an expected project (the argument itself, then this call's, then the session's) the
    /// command travels inside `guarded`, so that the bridge checks the active project in the same
    /// step as the edit. A bridge too old to know `guarded` refuses it and changes nothing.
    fn guard<'a>(&self, command: &'a str, mut args: Value) -> (&'a str, Value) {
        let expected = args
            .as_object_mut()
            .and_then(|args| args.remove("expected_project"))
            .or_else(|| self.expected.clone())
            .or_else(|| {
                let session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
                session.clone().map(Value::String)
            });
        match expected {
            Some(expected) if command != "reload" => (
                "guarded",
                json!({"command": command, "args": args, "expected_project": expected}),
            ),
            _ => (command, args),
        }
    }

    /// The IPC directory, shared with the bridge.
    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    /// Uses the given IPC directory, creating it when missing.
    pub fn with_dir(dir: impl Into<PathBuf>) -> Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)
            .with_context(|| format!("cannot create IPC directory {}", dir.display()))?;
        Ok(Self {
            dir,
            serial: Arc::new(Mutex::new(())),
            closer: None,
            finder: None,
            expected: None,
            session: Arc::default(),
        })
    }

    fn heartbeat_age(&self) -> Result<Duration> {
        let path = self.dir.join("heartbeat");
        let value = fs::read_to_string(&path)
            .with_context(|| format!("bridge heartbeat missing at {}", path.display()))?;
        let timestamp: u64 = value
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .parse()
            .context("bridge heartbeat has invalid timestamp")?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        Ok(Duration::from_secs(now.saturating_sub(timestamp)))
    }

    /// The REAPER behind this IPC directory as its bridge last reported it in the heartbeat.
    pub fn reaper_instance(&self) -> Instance {
        let text = fs::read_to_string(self.dir.join("heartbeat")).unwrap_or_default();
        let mut lines = text.lines().skip(1).map(str::trim);
        let pid = lines.next().and_then(|line| line.parse().ok());
        let resource = lines.next().filter(|line| !line.is_empty());
        let restart_action = lines.next().and_then(|line| line.parse().ok());
        Instance {
            pid,
            resource: resource.map(str::to_string),
            restart_action,
        }
    }

    /// Takes the turn: first this process's lock, then the IPC directory's lock file, so that
    /// requests from several server processes do not overwrite each other. The operating system
    /// releases the file lock when the file is closed, also when a process dies. A caller waits
    /// for its turn at most `REQUEST_TIMEOUT`, then fails saying what REAPER is busy with.
    fn wait_for_turn(&self, command: &str, timeout: Duration) -> Result<Turn<'_>> {
        let path = self.dir.join("client.lock");
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .with_context(|| format!("cannot open {}", path.display()))?;
        let deadline = std::time::Instant::now() + timeout.min(REQUEST_TIMEOUT);
        let process = loop {
            match self.serial.try_lock() {
                Ok(guard) => break guard,
                Err(TryLockError::Poisoned(_)) => {
                    return Err(anyhow!("IPC request lock was poisoned"))
                }
                Err(TryLockError::WouldBlock) => {}
            }
            if std::time::Instant::now() >= deadline {
                return Err(self.busy_error(command));
            }
            thread::sleep(Duration::from_millis(20));
        };
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(fs::TryLockError::WouldBlock) => {}
                Err(fs::TryLockError::Error(error)) => {
                    return Err(error).with_context(|| format!("cannot lock {}", path.display()))
                }
            }
            if std::time::Instant::now() >= deadline {
                return Err(self.busy_error(command));
            }
            thread::sleep(Duration::from_millis(20));
        }
        let busy_path = self.dir.join("busy.json");
        let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64();
        let _ = fs::write(
            &busy_path,
            json!({"command": command, "started": started, "limit_seconds": timeout.as_secs_f64()})
                .to_string(),
        );
        Ok(Turn {
            _process: process,
            _file: file,
            busy_path,
        })
    }

    /// The command that holds the turn, or `None` when nobody does. The marker file counts only
    /// while the lock is really held (a process that died leaves it behind).
    fn busy(&self) -> Option<Busy> {
        let file = fs::OpenOptions::new()
            .write(true)
            .open(self.dir.join("client.lock"))
            .ok()?;
        if file.try_lock().is_ok() {
            return None;
        }
        let marker: Value =
            serde_json::from_slice(&fs::read(self.dir.join("busy.json")).ok()?).ok()?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_secs_f64();
        Some(Busy {
            command: marker["command"].as_str()?.to_owned(),
            seconds: (now - marker["started"].as_f64()?).max(0.0),
            limit_seconds: marker["limit_seconds"].as_f64().unwrap_or(0.0),
        })
    }

    fn busy_error(&self, command: &str) -> anyhow::Error {
        match self.busy() {
            Some(busy) => anyhow!(
                "REAPER is busy with {} (started {:.0} s ago, limit {:.0} s); try again when it finishes",
                busy.command,
                busy.seconds,
                busy.limit_seconds
            ),
            None => anyhow!("REAPER is busy: {command} could not get its turn; try again"),
        }
    }

    /// Sends one command and waits up to `timeout` for its response.
    pub fn call(&self, command: &str, args: Value, timeout: Duration) -> Result<Value> {
        self.call_progress(command, args, timeout, None)
    }

    /// Like `call`, and tells `progress` (when given) what the wait looks like at the start and then every
    /// second: the step a `batch` has reached, and that REAPER is busy or a dialog is open.
    pub fn call_progress(
        &self,
        command: &str,
        args: Value,
        timeout: Duration,
        mut progress: Option<&mut dyn FnMut(String)>,
    ) -> Result<Value> {
        // Other server processes (other agents) may use the same REAPER: one request at a time.
        let _turn = self.wait_for_turn(command, timeout)?;
        // A long REAPER operation (project load, render) stalls the heartbeat;
        // give the bridge a moment to resume before declaring it stopped.
        let grace_deadline = std::time::Instant::now() + HEARTBEAT_GRACE;
        loop {
            // The bridge replaces the heartbeat file (remove, then rename), so a
            // read can briefly miss it; treat any failure as stale until the grace ends.
            let state = self.heartbeat_age();
            if matches!(&state, Ok(age) if *age <= HEARTBEAT_TIMEOUT) {
                break;
            }
            if std::time::Instant::now() >= grace_deadline {
                return match state {
                    Ok(age) => Err(anyhow!(
                        "REAPER bridge heartbeat is stale ({age:?}).{}",
                        self.open_dialog_note()
                    )),
                    Err(error) => Err(error),
                };
            }
            thread::sleep(Duration::from_millis(100));
        }

        let id = uuid::Uuid::new_v4().to_string();
        let (sent_command, args) = self.guard(command, args);
        let request = Request {
            id: &id,
            command: sent_command,
            args,
        };
        let request_path = self.dir.join("request.json");
        let request_tmp = self.dir.join(format!("request.{id}.tmp"));
        let response_path = self.dir.join("response.json");

        let _ = fs::remove_file(&response_path);
        let _ = fs::remove_file(self.dir.join(PROGRESS_FILE));
        let bytes = serde_json::to_vec(&request)?;
        let mut file = File::create(&request_tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&request_tmp, &request_path).context("cannot publish IPC request atomically")?;

        let deadline = std::time::Instant::now() + timeout;
        let mut closed: Vec<String> = Vec::new();
        let mut next_dialog_check = std::time::Instant::now() + HEARTBEAT_TIMEOUT;
        let started = std::time::Instant::now();
        let mut next_progress = started;
        while std::time::Instant::now() < deadline {
            if let (Some(progress), true) = (
                progress.as_mut(),
                std::time::Instant::now() >= next_progress,
            ) {
                next_progress += Duration::from_secs(1);
                progress(self.progress_message(command, started.elapsed()));
            }
            // A modal window stops REAPER and its heartbeat; with dialog closing on, close the
            // known blocking windows (once a second while the heartbeat is stale).
            if let Some(closer) = &self.closer {
                if std::time::Instant::now() >= next_dialog_check {
                    next_dialog_check = std::time::Instant::now() + Duration::from_secs(1);
                    if matches!(self.heartbeat_age(), Ok(age) if age > HEARTBEAT_TIMEOUT) {
                        for title in closer(self.reaper_instance().pid) {
                            if !closed.contains(&title) {
                                closed.push(title);
                            }
                        }
                    }
                }
            }
            match fs::read(&response_path) {
                Ok(bytes) => {
                    let response: Response = serde_json::from_slice(&bytes)
                        .context("REAPER bridge returned invalid JSON")?;
                    if response.id == id {
                        let _ = fs::remove_file(&response_path);
                        if response.ok {
                            let mut result = response.result;
                            if let (Value::Object(map), false) = (&mut result, closed.is_empty()) {
                                map.insert("closed_dialogs".into(), json!(closed));
                            }
                            return Ok(result);
                        }
                        return Err(anyhow!(
                            "REAPER command {command} failed: {}",
                            response
                                .error
                                .map(|error| match error.as_str() {
                                    "unknown command: guarded" => "refused, nothing was changed: the bridge in REAPER is older than this server and cannot check expected_project; run reload_bridge".to_string(),
                                    _ => error,
                                })
                                .unwrap_or_else(|| "unknown bridge error".into())
                        ));
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error).context("cannot read bridge response"),
            }
            thread::sleep(Duration::from_millis(20));
        }

        let _ = fs::remove_file(&request_path);
        // A modal dialog (a project load warning, a missing-media prompt …) blocks REAPER's main
        // thread, so the heartbeat stops too; say so instead of only reporting the time.
        if matches!(self.heartbeat_age(), Ok(age) if age > HEARTBEAT_TIMEOUT) {
            let open_dialog = self.open_dialog_note();
            return Err(anyhow!(
                "REAPER stopped responding during {command} and the command timed out after {timeout:?}:{open_dialog} \
                 a modal dialog in REAPER (for example a project load warning) may be waiting for a click. \
                 Set REAPER_MCP_CLOSE_DIALOGS=1 for the server to close REAPER's known blocking windows; \
                 on Windows, inspect_reaper_windows shows the window and close_reaper_fx_windows with its title closes it"
            ));
        }
        Err(anyhow!(
            "REAPER command {command} timed out after {timeout:?}"
        ))
    }

    /// What a waiting call can say: the step the bridge wrote, how long it has waited, and that
    /// REAPER is busy (no heartbeat) with the dialog that may be the reason.
    fn progress_message(&self, command: &str, waited: Duration) -> String {
        let step = fs::read_to_string(self.dir.join(PROGRESS_FILE)).unwrap_or_default();
        let mut message = match step.trim() {
            "" => format!("waiting for {command} ({} s)", waited.as_secs()),
            step => format!("{step} ({} s)", waited.as_secs()),
        };
        if let Ok(age) = self.heartbeat_age() {
            if age > HEARTBEAT_TIMEOUT {
                message.push_str(&format!(
                    "; REAPER is busy, no heartbeat for {} s.{}",
                    age.as_secs(),
                    self.open_dialog_note()
                ));
            }
        }
        message
    }

    /// " A dialog is open: <title>." when the finder sees one, otherwise nothing.
    fn open_dialog_note(&self) -> String {
        match self.find_dialog() {
            Value::Object(dialog) => format!(
                " A dialog is open: {}.",
                dialog
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("untitled")
            ),
            _ => String::new(),
        }
    }

    /// The blocking dialog the finder sees, null without a finder or without a dialog.
    fn find_dialog(&self) -> Value {
        let pid = self.reaper_instance().pid;
        self.finder.as_ref().map_or(Value::Null, |find| find(pid))
    }

    /// Reports whether the bridge is alive, without waiting for the turn. While a command runs
    /// REAPER may block its UI thread (a render) and the heartbeat stops: `busy` then names the
    /// command and how long it has run, so "busy" and "frozen" can be told apart (`over_limit`).
    pub fn health(&self) -> Value {
        let busy = self.busy().map(|busy| {
            json!({
                "command": busy.command,
                "seconds": busy.seconds.round() as u64,
                "limit_seconds": busy.limit_seconds.round() as u64,
                "over_limit": busy.seconds > busy.limit_seconds,
            })
        });
        let working = busy.is_some();
        let age = self.heartbeat_age();
        // A stale heartbeat with nothing running is a dialog, a frozen REAPER or a closed one: look
        // for the dialog (never press anything) so the three can be told apart.
        let stale = !working && matches!(&age, Ok(age) if *age > HEARTBEAT_TIMEOUT);
        let mut state = match age {
            Ok(age) => json!({
                "connected": age <= HEARTBEAT_TIMEOUT || working,
                "heartbeat_age_seconds": age.as_secs(),
                "ipc_directory": self.dir,
            }),
            Err(error) => json!({
                "connected": false,
                "error": error.to_string(),
                "ipc_directory": self.dir,
            }),
        };
        if let Value::Object(map) = &mut state {
            let Instance { pid, resource, .. } = self.reaper_instance();
            if let Some(pid) = pid {
                map.insert("reaper_pid".into(), pid.into());
            }
            if let Some(resource) = resource {
                map.insert("resource_path".into(), resource.into());
            }
        }
        if let (Some(busy), Value::Object(map)) = (busy, &mut state) {
            map.insert("busy".into(), busy);
        }
        if let (true, Value::Object(map)) = (stale, &mut state) {
            map.insert("dialog".into(), self.find_dialog());
        }
        state
    }
}

pub(crate) async fn bridge_tool(
    bridge: &BridgeClient,
    command: &'static str,
    args: Value,
) -> CallToolResult {
    bridge_tool_timeout(bridge, command, args, REQUEST_TIMEOUT).await
}

pub(crate) async fn bridge_tool_timeout(
    bridge: &BridgeClient,
    command: &'static str,
    args: Value,
    timeout: Duration,
) -> CallToolResult {
    bridge_tool_checked(bridge, command, args, timeout, |_| {}, None).await
}

/// Like `bridge_tool_timeout`, then lets `check` look at (and add to) a successful result, on the
/// worker thread because it may read files. With the request context of a client that sent a
/// progress token, it sends `notifications/progress` every second while the call waits (see
/// `BridgeClient::call_progress`).
pub(crate) async fn bridge_tool_checked(
    bridge: &BridgeClient,
    command: &'static str,
    args: Value,
    timeout: Duration,
    check: fn(&mut Value),
    context: Option<&RequestContext<RoleServer>>,
) -> CallToolResult {
    let bridge = bridge.clone();
    let command = command.to_owned();
    let token = context.and_then(|context| context.meta.get_progress_token());
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<String>();
    let forward = context.zip(token).map(|(context, token)| {
        let peer = context.peer.clone();
        tokio::spawn(async move {
            let mut step = 0.0;
            while let Some(message) = receiver.recv().await {
                step += 1.0;
                let param =
                    ProgressNotificationParam::new(token.clone(), step).with_message(message);
                let _ = peer.notify_progress(param).await;
            }
        })
    });
    let wants_progress = forward.is_some();
    let result = tokio::task::spawn_blocking(move || {
        let mut send = |message| {
            let _ = sender.send(message);
        };
        let progress: Option<&mut dyn FnMut(String)> = if wants_progress {
            Some(&mut send)
        } else {
            None
        };
        bridge
            .call_progress(&command, args, timeout, progress)
            .map(|mut value| {
                check(&mut value);
                value
            })
    })
    .await
    .context("REAPER IPC worker stopped unexpectedly")
    .and_then(|result| result);
    if let Some(mut forward) = forward {
        // The sender is gone, so the forwarder ends once it has sent what is queued; a client that
        // stopped reading must not hold the result back.
        if tokio::time::timeout(Duration::from_secs(1), &mut forward)
            .await
            .is_err()
        {
            forward.abort();
        }
    }
    tool_result(result)
}

#[cfg(test)]
mod tests {
    use super::close_dialogs_enabled;

    #[test]
    fn dialog_closing_is_on_only_when_the_variable_says_so() {
        for on in ["1", "true", "YES"] {
            assert!(close_dialogs_enabled(Some(on.into())), "{on}");
        }
        for off in ["0", "false", "", "no"] {
            assert!(!close_dialogs_enabled(Some(off.into())), "{off}");
        }
        assert!(!close_dialogs_enabled(None));
    }
}
