//! A self-test the user can run against their own REAPER: it opens a throwaway project tab, runs a
//! few project-changing tools in it (track, FX, media, render) and closes the tab again. The user's
//! own tabs are never named in a command that changes anything; the tab to close is the one
//! `new_project_tab` made, checked against `list_projects` before and after.

use std::{fs, path::Path, time::Duration};

use anyhow::{anyhow, Result};
use serde_json::{json, Value};

use crate::bridge::{BridgeClient, LONG_TIMEOUT, REQUEST_TIMEOUT};

const EMPTY_PROJECT: &str = "<REAPER_PROJECT 0.1 \"7.0\" 0\n  TEMPO 120 4 4\n>\n";

struct Run<'a> {
    bridge: &'a BridgeClient,
    checks: Vec<Value>,
}

impl Run<'_> {
    fn record(&mut self, name: &str, outcome: &Result<()>) {
        let mut check = json!({"check": name, "ok": outcome.is_ok()});
        if let Err(error) = outcome {
            check["error"] = format!("{error:#}").into();
        }
        self.checks.push(check);
    }

    /// Calls a bridge command and records it as one check.
    fn step(&mut self, name: &str, command: &str, args: Value, timeout: Duration) -> Option<Value> {
        let result = self.bridge.call(command, args, timeout);
        self.record(
            name,
            &result.as_ref().map(|_| ()).map_err(|e| anyhow!("{e:#}")),
        );
        result.ok()
    }

    /// True while the throwaway tab is still the active one; otherwise records it and stops the run,
    /// so nothing is changed in a tab the user switched to.
    fn still_ours(&mut self, tab: u64, tabs_before: usize) -> Result<bool> {
        let (tabs, active) = self.tabs()?;
        let ours = tabs == tabs_before + 1 && active == Some(tab);
        if !ours {
            self.record(
                "the throwaway tab is still the active one",
                &Err(anyhow!(
                    "the active tab changed; stopped without changing more"
                )),
            );
        }
        Ok(ours)
    }

    fn tabs(&self) -> Result<(usize, Option<u64>)> {
        let tabs = self
            .bridge
            .call("list_projects", json!({}), REQUEST_TIMEOUT)?;
        let tabs = tabs
            .as_array()
            .ok_or_else(|| anyhow!("list_projects gave no list"))?;
        let active = tabs.iter().find(|tab| tab["active"] == true);
        Ok((tabs.len(), active.and_then(|tab| tab["index"].as_u64())))
    }
}

/// Runs the checks; `passed` is true only when every check passed and no tab was left behind.
pub fn run(bridge: &BridgeClient) -> Result<Value> {
    if bridge.health()["connected"] != true {
        return Err(anyhow!("the REAPER bridge is not connected; see health"));
    }
    let mut run = Run {
        bridge,
        checks: Vec::new(),
    };
    let (tabs_before, active_before) = run.tabs()?;
    let work = std::env::temp_dir().join(format!("reaper-mcp-self-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(work.join("out"))?;
    let outcome = exercise(&mut run, &work, tabs_before, active_before);
    let cleaned = fs::remove_dir_all(&work);
    run.record("the run finished", &outcome);
    run.record("temporary files removed", &cleaned.map_err(Into::into));
    let passed = run.checks.iter().all(|check| check["ok"] == true);
    Ok(json!({"passed": passed, "checks": run.checks}))
}

fn exercise(
    run: &mut Run,
    work: &Path,
    tabs_before: usize,
    active_before: Option<u64>,
) -> Result<()> {
    let media = work.join("tone.wav");
    let empty = work.join("empty.rpp");
    write_tone(&media)?;
    fs::write(&empty, EMPTY_PROJECT)?;
    run.step(
        "open a throwaway project tab",
        "new_project_tab",
        json!({}),
        REQUEST_TIMEOUT,
    );
    let (tabs, active) = run.tabs()?;
    let Some(tab) = active.filter(|tab| tabs == tabs_before + 1 && Some(*tab) != active_before)
    else {
        // Not sure which tab is ours: change and close nothing.
        run.record(
            "the throwaway tab is the active one",
            &Err(anyhow!("no new active tab; nothing was changed")),
        );
        return Ok(());
    };
    if !run.still_ours(tab, tabs_before)? {
        return Ok(());
    }
    run.step(
        "create_track",
        "create_track",
        json!({"name": "self-test"}),
        REQUEST_TIMEOUT,
    );
    if !run.still_ours(tab, tabs_before)? {
        return Ok(());
    }
    run.step(
        "add_fx",
        "add_fx",
        json!({"track": 0, "name": "ReaEQ"}),
        REQUEST_TIMEOUT,
    );
    if !run.still_ours(tab, tabs_before)? {
        return Ok(());
    }
    let inserted = run.step(
        "insert_media",
        "insert_media",
        json!({"track": 0, "path": media, "position": 0}),
        LONG_TIMEOUT,
    );
    if inserted.is_some() {
        if !run.still_ours(tab, tabs_before)? {
            return Ok(());
        }
        run.step(
            "render_project",
            "render_project",
            json!({"directory": work.join("out"), "name": "render", "format": "pcm16", "start_seconds": 0, "end_seconds": 1}),
            LONG_TIMEOUT,
        );
        let written = work.join("out").join("render.wav");
        let rendered = fs::metadata(&written)
            .map(|m| m.len() > 44)
            .unwrap_or(false);
        run.record(
            "the render wrote a file",
            &rendered
                .then_some(())
                .ok_or_else(|| anyhow!("no render.wav")),
        );
    }
    // The tab has unsaved edits and close_project_tab refuses those: open an empty project in it first.
    if !run.still_ours(tab, tabs_before)? {
        return Ok(());
    }
    run.step(
        "discard the throwaway project",
        "open_project",
        json!({"path": empty, "discard_unsaved": true}),
        LONG_TIMEOUT,
    );
    run.step(
        "close the throwaway tab",
        "close_project_tab",
        json!({"index": tab}),
        REQUEST_TIMEOUT,
    );
    let (tabs_after, active_after) = run.tabs()?;
    let restored = tabs_after == tabs_before && active_after == active_before;
    run.record(
        "your tabs are as they were",
        &restored
            .then_some(())
            .ok_or_else(|| anyhow!("{tabs_after} tabs, active {active_after:?}")),
    );
    Ok(())
}

/// One second of 440 Hz, 16 bit mono.
fn write_tone(path: &Path) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for n in 0..48_000 {
        let sample = (n as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin();
        writer.write_sample((sample * 8_000.0) as i16)?;
    }
    writer.finalize()?;
    Ok(())
}
