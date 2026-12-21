//! ASCII tab and chord charts written through the real Lua bridge (#156).
#![cfg(unix)]

mod common;

use reaper_mcp_rs::{reaper_tab, tab::Options};
use serde_json::{json, Value};

fn import(reaper: &common::FakeReaper, text: &str) -> anyhow::Result<Value> {
    reaper_tab::import_tab(
        &reaper.client,
        &reaper_tab::Request {
            track: 0,
            text: text.into(),
            bpm: None,
            start_seconds: 2.0,
            velocity: 90,
            options: Options::default(),
        },
    )
}

#[test]
fn a_tab_becomes_an_item_with_notes_string_fret_text_and_bends() {
    let reaper = reaper!();
    reaper.tracks(&["Guitar"]);
    let result = import(
        &reaper,
        "e|-----5b7-|\nB|---------|\nG|---------|\nD|---------|\nA|---------|\nE|-0-------|",
    )
    .unwrap();
    assert_eq!(result["notes"], 2, "{result}");
    // The project tempo, 120 BPM: one bar of 4/4 from 2 s.
    assert_eq!(result["start_seconds"], 2.0);
    assert_eq!(result["end_seconds"], 4.0);
    let notes = reaper.ok("list_midi_notes", json!({"track": 0, "item": 0}));
    let text = notes.to_string();
    assert!(
        text.contains("\"pitch\":40") && text.contains("\"pitch\":69"),
        "{text}"
    );
    let events = reaper
        .ok("list_midi_events", json!({"track": 0, "item": 0}))
        .to_string();
    assert!(
        events.contains("s6 f0") && events.contains("s1 f5"),
        "{events}"
    );
    assert!(events.contains("pitch_bend"), "{events}");
}

#[test]
fn a_bad_tab_creates_no_item() {
    let reaper = reaper!();
    reaper.tracks(&["Guitar"]);
    assert!(import(&reaper, "| C | Hx |").is_err());
    let items = reaper.ok("list_items", json!({"track": 0}));
    assert_eq!(items.as_array().unwrap().len(), 0, "{items}");
}
