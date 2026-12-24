//! Shared harness for the bridge tests: starts the real Lua bridge against the fake REAPER.
#![allow(dead_code)]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use reaper_mcp_rs::bridge::BridgeClient;
use serde_json::{json, Value};

const TIMEOUT: Duration = Duration::from_secs(5);

pub struct FakeReaper {
    child: Child,
    pub dir: PathBuf,
    pub client: BridgeClient,
}

impl FakeReaper {
    /// Starts the bridge, or returns None when no Lua interpreter is installed. CI sets
    /// `REAPER_MCP_REQUIRE_LUA` so that a missing interpreter fails instead of skipping.
    pub fn start() -> Option<Self> {
        let Some(lua) = find_lua() else {
            assert!(
                std::env::var_os("REAPER_MCP_REQUIRE_LUA").is_none(),
                "REAPER_MCP_REQUIRE_LUA is set but no Lua 5.4 interpreter was found"
            );
            eprintln!("skipping: no Lua 5.4 interpreter found");
            return None;
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = std::env::temp_dir().join(format!("reaper-mcp-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let child = Command::new(lua)
            .arg(root.join("tests/lua/fake_reaper.lua"))
            .arg(root.join("lua/reaper_mcp_bridge.lua"))
            .arg("60")
            .env("REAPER_MCP_DIR", &dir)
            .stdin(Stdio::null())
            .spawn()
            .expect("cannot start the Lua interpreter");
        let client = BridgeClient::with_dir(&dir).unwrap();
        let fake = Self { child, dir, client };
        fake.wait_until_connected();
        Some(fake)
    }

    fn wait_until_connected(&self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if self.client.health()["connected"] == json!(true) {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("the fake bridge did not start: {}", self.client.health());
    }

    pub fn call(&self, command: &str, args: Value) -> anyhow::Result<Value> {
        self.client.call(command, args, TIMEOUT)
    }
}

impl Drop for FakeReaper {
    fn drop(&mut self) {
        let _ = fs::write(self.dir.join("stop"), "");
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn find_lua() -> Option<&'static str> {
    ["lua5.4", "lua"].into_iter().find(|candidate| {
        Command::new(candidate)
            .arg("-v")
            .output()
            .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains("Lua 5.4"))
    })
}

impl FakeReaper {
    /// Calls a command that must fail and returns the error message.
    pub fn call_err(&self, command: &str, args: Value) -> String {
        self.call(command, args)
            .expect_err("the call should have failed")
            .to_string()
    }

    /// Calls a command that must succeed.
    pub fn ok(&self, command: &str, args: Value) -> Value {
        self.call(command, args)
            .unwrap_or_else(|error| panic!("{command} failed: {error}"))
    }

    /// The items of one `list_items` call.
    pub fn items(&self, args: Value) -> Value {
        self.ok("list_items", args)["items"].clone()
    }

    /// Creates tracks with the given names.
    pub fn tracks(&self, names: &[&str]) {
        for name in names {
            self.ok("create_track", json!({ "name": name }));
        }
    }
}

/// Starts the fake REAPER, or returns from the test when no Lua interpreter is installed.
#[macro_export]
macro_rules! reaper {
    () => {
        match $crate::common::FakeReaper::start() {
            Some(reaper) => reaper,
            None => return,
        }
    };
}
