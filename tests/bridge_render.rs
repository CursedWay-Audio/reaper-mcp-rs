//! Safety checks around renders (#117, #118): offline sources are found before the render and the
//! project tab is left as clean as it was.
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

/// Tracks "A" and "B"; "A" has an item on a real file that stays offline once taken offline.
/// Returns the file's path.
fn with_audio_on_a(reaper: &FakeReaper) -> String {
    let path = reaper.dir.join("stuck-clip.wav");
    std::fs::write(&path, b"not really audio").unwrap();
    let path = path.to_str().unwrap().to_string();
    reaper.tracks(&["A", "B"]);
    reaper.ok(
        "insert_media",
        json!({"track": 0, "path": path, "position": 0}),
    );
    path
}

fn out_dir(reaper: &FakeReaper) -> String {
    reaper.dir.to_str().unwrap().to_string()
}

fn warnings(result: &Value) -> Vec<String> {
    result["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_render_with_an_offline_source_warns_naming_item_track_and_file() {
    let reaper = reaper!();
    let path = with_audio_on_a(&reaper);
    reaper.ok("set_media_offline", json!({"path": path, "offline": true}));
    let stems = reaper.ok(
        "render_stems",
        json!({"directory": out_dir(&reaper), "tracks": [0]}),
    );
    let project = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "mix"}),
    );
    for result in [stems, project] {
        let found = warnings(&result)
            .into_iter()
            .find(|w| w.contains("offline"))
            .unwrap_or_else(|| panic!("no offline warning: {result}"));
        assert!(
            found.contains("item 0 on track 0 'A'") && found.contains("clip.wav"),
            "{found}"
        );
    }
}

#[test]
fn a_render_with_a_missing_source_file_warns() {
    let reaper = reaper!();
    let path = with_audio_on_a(&reaper);
    std::fs::remove_file(&path).unwrap();
    let result = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "mix"}),
    );
    assert!(
        warnings(&result)
            .iter()
            .any(|w| w.contains("file is missing")),
        "{result}"
    );
}

#[test]
fn refuse_offline_stops_the_render_before_it_starts() {
    let reaper = reaper!();
    let path = with_audio_on_a(&reaper);
    reaper.ok("set_media_offline", json!({"path": path, "offline": true}));
    let error = reaper.call_err(
        "render_stems",
        json!({"directory": out_dir(&reaper), "tracks": [0], "refuse_offline": true}),
    );
    assert!(
        error.contains("render refused") && error.contains("offline"),
        "{error}"
    );
    assert!(!reaper.dir.join("A.wav").exists());
}

#[test]
fn a_stem_checks_the_tracks_that_feed_it_and_not_the_others() {
    let reaper = reaper!();
    let path = with_audio_on_a(&reaper);
    reaper.tracks(&["C"]);
    reaper.ok("set_media_offline", json!({"path": path, "offline": true}));
    // C has no sends and no audio: its stem is clean. B receives A: its stem is not.
    reaper.ok("create_send", json!({"source": 0, "destination": 1}));
    let clean = reaper.ok(
        "render_stems",
        json!({"directory": out_dir(&reaper), "tracks": [2]}),
    );
    assert!(
        !warnings(&clean).iter().any(|w| w.contains("silence")),
        "{clean}"
    );
    let fed = reaper.ok(
        "render_stems",
        json!({"directory": out_dir(&reaper), "tracks": [1]}),
    );
    assert!(
        warnings(&fed)
            .iter()
            .any(|w| w.contains("renders as silence") && w.contains("track 0 'A'")),
        "{fed}"
    );
}

#[test]
fn a_render_leaves_a_clean_project_clean() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let result = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "mix", "sample_rate": 48000}),
    );
    assert_eq!(result["project_dirty_before"], false);
    assert_eq!(result["project_dirty_after"], false);
    assert_eq!(reaper.ok("get_project_info", json!({}))["dirty"], false);
    let stems = reaper.ok(
        "render_stems",
        json!({"directory": out_dir(&reaper), "tracks": [0]}),
    );
    assert_eq!(stems["project_dirty_after"], false);
}

#[test]
fn a_render_does_not_save_a_project_with_changes_of_its_own() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    reaper.ok("set_track", json!({"track": 0, "mute": true}));
    let result = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "mix"}),
    );
    assert_eq!(result["project_dirty_before"], true);
    assert_eq!(result["project_dirty_after"], true);
    assert_eq!(reaper.ok("get_project_info", json!({}))["dirty"], true);
}
