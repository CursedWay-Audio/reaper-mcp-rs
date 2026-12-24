//! Bounded results of list_items and project_snapshot (#252).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::json;

fn three_items(reaper: &FakeReaper) {
    reaper.tracks(&["A", "B", "C"]);
    for start in [0.0, 2.0, 4.0] {
        reaper.ok(
            "create_midi_item",
            json!({"track": 0, "start_seconds": start, "end_seconds": start + 1.0}),
        );
    }
}

#[test]
fn list_items_is_paged_like_list_tracks() {
    let reaper = reaper!();
    three_items(&reaper);
    let page = reaper.ok("list_items", json!({"track": 0, "limit": 2}));
    assert_eq!(page["item_count"], 3);
    assert_eq!(page["returned"], 2);
    assert_eq!(page["next_offset"], 2);
    assert_eq!(page["items"][1]["index"], 1);
    let rest = reaper.ok("list_items", json!({"track": 0, "limit": 2, "offset": 2}));
    assert_eq!(rest["returned"], 1);
    assert_eq!(rest["items"][0]["index"], 2);
    assert!(rest.get("next_offset").is_none());
}

#[test]
fn project_snapshot_is_paged_like_list_tracks() {
    let reaper = reaper!();
    three_items(&reaper);
    let page = reaper.ok("project_snapshot", json!({"limit": 2}));
    assert_eq!(page["track_count"], 3);
    assert_eq!(page["returned"], 2);
    assert_eq!(page["next_offset"], 2);
    let rest = reaper.ok("project_snapshot", json!({"limit": 2, "offset": 2}));
    assert_eq!(rest["tracks"][0]["name"], "C");
    assert_eq!(rest["tracks"].as_array().unwrap().len(), 1);
    assert!(rest.get("next_offset").is_none());
}
