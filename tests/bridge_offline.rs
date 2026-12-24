//! Offline media is brought back online before a render or an analysis (#238).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

/// Tracks "A" and "B", each with an item on a real file of its own, both taken offline.
fn offline_items(reaper: &FakeReaper) -> [String; 2] {
    reaper.tracks(&["A", "B"]);
    let paths = ["a.wav", "b.wav"].map(|name| {
        let path = reaper.dir.join(name);
        std::fs::write(&path, b"not really audio").unwrap();
        path.to_str().unwrap().to_string()
    });
    for (track, path) in paths.iter().enumerate() {
        reaper.ok(
            "insert_media",
            json!({"track": track, "path": path, "position": 0}),
        );
        reaper.ok("set_media_offline", json!({"path": path, "offline": true}));
    }
    paths
}

fn out_dir(reaper: &FakeReaper) -> String {
    reaper.dir.to_str().unwrap().to_string()
}

fn silent(result: &Value) -> bool {
    result["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w.as_str().unwrap().contains("renders as silence"))
}

#[test]
fn a_render_brings_the_offline_media_it_needs_online() {
    let reaper = reaper!();
    let [a, b] = offline_items(&reaper);
    let stems = reaper.ok(
        "render_stems",
        json!({"directory": out_dir(&reaper), "tracks": [0], "refuse_offline": true}),
    );
    assert_eq!(stems["brought_online"], json!([a]), "{stems}");
    assert!(!silent(&stems), "{stems}");
    let mix = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "mix"}),
    );
    assert_eq!(mix["brought_online"], json!([b]), "{mix}");
    assert!(!silent(&mix), "{mix}");
}

#[test]
fn a_region_render_brings_offline_media_online() {
    let reaper = reaper!();
    let paths = offline_items(&reaper);
    reaper.ok(
        "add_markers",
        json!({"markers": [{"name": "all", "position_seconds": 0, "end_seconds": 1}]}),
    );
    let result = reaper.ok("render_regions", json!({"directory": out_dir(&reaper)}));
    assert_eq!(result["brought_online"], json!(paths), "{result}");
}

#[test]
fn a_missing_file_still_warns_and_is_not_listed() {
    let reaper = reaper!();
    let [a, b] = offline_items(&reaper);
    std::fs::remove_file(&a).unwrap();
    let mix = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "mix"}),
    );
    assert_eq!(mix["brought_online"], json!([b]), "{mix}");
    assert!(silent(&mix), "{mix}");
}

#[test]
fn set_media_offline_without_a_path_acts_on_all_media() {
    let reaper = reaper!();
    offline_items(&reaper);
    let online = reaper.ok("set_media_offline", json!({"offline": false}));
    assert_eq!(online["items"], 2, "{online}");
    let mix = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "mix"}),
    );
    assert_eq!(mix["brought_online"], json!([]), "{mix}");
}

#[test]
fn reading_audio_brings_the_offline_media_online() {
    let reaper = reaper!();
    let [a, b] = offline_items(&reaper);
    let file = reaper.dir.join("read.f32");
    let file = file.to_str().unwrap();
    let item = reaper.ok("read_audio", json!({"track": 0, "item": 0, "file": file}));
    assert_eq!(item["brought_online"], json!([a]), "{item}");
    let track = reaper.ok("read_audio", json!({"track": 1, "file": file}));
    assert_eq!(track["brought_online"], json!([b]), "{track}");
}
