//! Region render matrix and rendering by regions (#24).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

/// Tracks A and B and the regions Verse (0-4 s) and Chorus (4-8 s); returns their numbers.
fn with_regions(reaper: &FakeReaper) -> (Value, Value) {
    reaper.tracks(&["A", "B"]);
    let markers = reaper.ok(
        "add_markers",
        json!({"markers": [
            {"name": "Verse", "position_seconds": 0.0, "end_seconds": 4.0},
            {"name": "Chorus", "position_seconds": 4.0, "end_seconds": 8.0}
        ]}),
    );
    let number = |name: &str| {
        markers["markers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == name)
            .unwrap()["number"]
            .clone()
    };
    (number("Verse"), number("Chorus"))
}

#[test]
fn the_region_render_matrix_is_set_read_and_cleared() {
    let reaper = reaper!();
    let (verse, chorus) = with_regions(&reaper);
    let matrix = reaper.ok(
        "set_region_render_matrix",
        json!({"region": verse, "tracks": [0, 1]}),
    );
    let regions = matrix["regions"].as_array().unwrap();
    assert_eq!(regions.len(), 2);
    let verse_row = regions.iter().find(|r| r["number"] == verse).unwrap();
    assert_eq!(
        verse_row["tracks"],
        json!([{"track": 0, "name": "A"}, {"track": 1, "name": "B"}])
    );
    let chorus_row = regions.iter().find(|r| r["number"] == chorus).unwrap();
    assert_eq!(chorus_row["tracks"], json!([]));

    reaper.ok(
        "set_region_render_matrix",
        json!({"region": verse, "tracks": [1], "remove": true}),
    );
    reaper.ok(
        "set_region_render_matrix",
        json!({"region": chorus, "tracks": [-1]}),
    );
    let matrix = reaper.ok("get_region_render_matrix", json!({}));
    let rows = matrix["regions"].as_array().unwrap();
    let find = |n: &Value| rows.iter().find(|r| &r["number"] == n).unwrap()["tracks"].clone();
    assert_eq!(find(&verse), json!([{"track": 0, "name": "A"}]));
    assert_eq!(find(&chorus), json!([{"track": -1, "name": "MASTER"}]));

    let matrix = reaper.ok(
        "set_region_render_matrix",
        json!({"region": verse, "tracks": [], "clear": true}),
    );
    let rows = matrix["regions"].as_array().unwrap();
    assert_eq!(
        rows.iter().find(|r| r["number"] == verse).unwrap()["tracks"],
        json!([])
    );
}

#[test]
fn set_region_render_matrix_needs_an_existing_region() {
    let reaper = reaper!();
    with_regions(&reaper);
    let error = reaper.call_err(
        "set_region_render_matrix",
        json!({"region": 99, "tracks": [0]}),
    );
    assert!(error.ends_with("no region with number 99"), "{error}");
}

#[test]
fn render_regions_writes_one_file_per_region_and_replaces_old_ones() {
    let reaper = reaper!();
    with_regions(&reaper);
    let out = reaper.dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let out = out.to_str().unwrap().to_string();
    let result = reaper.ok("render_regions", json!({"directory": out}));
    let files: Vec<_> = result["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        files,
        [format!("{out}/Verse.wav"), format!("{out}/Chorus.wav")]
    );
    assert_eq!(result["warnings"], json!([]));
    assert!(result["files"][0]["bytes"].as_u64().unwrap() > 0);

    let again = reaper.ok("render_regions", json!({"directory": out}));
    assert_eq!(again["removed_old_files"].as_array().unwrap().len(), 2);
    assert!(!std::path::Path::new(&format!("{out}/Verse-001.wav")).exists());
}

#[test]
fn render_regions_through_the_matrix_needs_an_entry() {
    let reaper = reaper!();
    with_regions(&reaper);
    let out = reaper.dir.to_str().unwrap().to_string();
    let error = reaper.call_err(
        "render_regions",
        json!({"directory": out, "use_matrix": true}),
    );
    assert!(
        error.ends_with("the region render matrix is empty"),
        "{error}"
    );
}
